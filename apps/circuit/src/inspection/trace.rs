//! Written Rust control flow. Branch results are external choices. We never
//! infer equality of values or callee effects from matching event labels.
use crate::flow::{self, Function};
use anyhow::{Context, Result, ensure};
use circuit_model::{FileMap, Implementation, Mode, Node, Schema};
use circuit_prove::Status;
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    time::Instant,
};
use syn::{Expr, Stmt, spanned::Spanned, visit::Visit};

pub const SCOPE: &str = "Порядок явных действий в исходнике при одинаковых исходах веток. Значения, достижимость, тела вызовов, паники, отмена и Drop не проверены.";

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Action,
    Write,
    Bind,
    Test,
    Match,
    Try,
    Await,
    Return,
    Loop,
    Iterate,
    Open,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub kind: Event,
    pub text: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub next: BTreeMap<String, usize>,
    #[serde(skip)]
    pub line: usize,
    #[serde(skip)]
    calls: Vec<Call>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Call {
    pub text: String,
    pub line: usize,
    #[serde(skip)]
    column: usize,
}

#[derive(Debug, Serialize)]
pub struct Reordering {
    pub before: [Call; 2],
    pub after: [Call; 2],
}

#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Machine {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<String>,
    pub states: Vec<State>,
}

#[derive(Debug, Serialize)]
pub struct Point {
    pub kind: Event,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub outcomes: Vec<String>,
}

impl From<&State> for Point {
    fn from(s: &State) -> Self {
        Self {
            kind: s.kind,
            text: s.text.clone(),
            line: (s.line != 0).then_some(s.line),
            outcomes: s.next.keys().cloned().collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Step {
    pub state: usize,
    pub kind: Event,
    pub text: String,
    pub outcome: String,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub status: Status,
    pub reason: String,
    pub explored: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Point>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reordered: Vec<Reordering>,
}

impl Report {
    pub fn open(reason: impl Into<String>) -> Self {
        Self {
            status: Status::Open,
            reason: reason.into(),
            explored: 0,
            path: vec![],
            before: None,
            after: None,
            reordered: vec![],
        }
    }
}

// An atom may include ordinary argument expressions, but never swallow
// a branch, early exit, suspension, deferred body or macro expansion.
#[derive(Default)]
struct Atom<'ast>(Option<&'static str>, Vec<&'ast Expr>);
impl Atom<'_> {
    fn calls(&self) -> Vec<Call> {
        self.1
            .iter()
            .map(|&e| {
                let pos = e.span().start();
                Call {
                    text: label(e),
                    line: pos.line,
                    column: pos.column,
                }
            })
            .collect()
    }
}
impl<'ast> Visit<'ast> for Atom<'ast> {
    fn visit_attribute(&mut self, _: &'ast syn::Attribute) {
        self.0 = Some("атрибут на выражении");
    }
    fn visit_macro(&mut self, _: &'ast syn::Macro) {
        self.0 = Some("макрос");
    }
    fn visit_expr(&mut self, e: &'ast Expr) {
        if self.0.is_some() {
            return;
        }
        self.0 = match e {
            Expr::Await(_) | Expr::Try(_) => Some("вложенный await или ?"),
            Expr::Closure(_) | Expr::Async(_) => Some("вложенное замыкание или async"),
            Expr::Unsafe(_) => Some("unsafe"),
            Expr::Macro(_) => Some("макрос"),
            Expr::Binary(b) if matches!(b.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) => {
                Some("вложенное условное вычисление")
            }
            Expr::Array(_)
            | Expr::Binary(_)
            | Expr::Call(_)
            | Expr::Cast(_)
            | Expr::Field(_)
            | Expr::Group(_)
            | Expr::Index(_)
            | Expr::Lit(_)
            | Expr::MethodCall(_)
            | Expr::Paren(_)
            | Expr::Path(_)
            | Expr::Range(_)
            | Expr::Reference(_)
            | Expr::Repeat(_)
            | Expr::Struct(_)
            | Expr::Tuple(_)
            | Expr::Unary(_) => None,
            _ => Some("вложенное управление потоком"),
        };
        if self.0.is_none() {
            let before = self.1.len();
            syn::visit::visit_expr(self, e);
            if self.1.len() == before && matches!(e, Expr::Call(_) | Expr::MethodCall(_)) {
                self.1.push(e)
            }
        }
    }
}

fn label<T: ToTokens>(value: &T) -> String {
    let raw = value.to_token_stream().to_string();
    let compact = flow::show(value);
    if compact
        .parse::<proc_macro2::TokenStream>()
        .is_ok_and(|t| t.to_string() == raw)
    {
        compact
    } else {
        raw
    }
}

#[derive(Clone, Copy, Default)]
struct Contexts {
    cycle: Option<(usize, usize)>,
    tail: bool,
}

impl Machine {
    fn add<const N: usize>(
        &mut self,
        kind: Event,
        text: impl Into<String>,
        line: usize,
        next: [(&str, usize); N],
    ) -> usize {
        let id = self.states.len();
        self.states.push(State {
            kind,
            text: text.into(),
            line,
            next: next.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
            calls: vec![],
        });
        id
    }
    fn unknown(&mut self, line: usize, reason: &str) -> usize {
        self.add(Event::Open, reason, line, [])
    }

    fn block(&mut self, b: &syn::Block, mut next: usize, ctx: Contexts) -> usize {
        for (i, s) in b.stmts.iter().enumerate().rev() {
            let line = s.span().start().line;
            next = match s {
                Stmt::Local(l) if l.attrs.is_empty() => {
                    let mut atom = Atom::default();
                    atom.visit_pat(&l.pat);
                    match &l.init {
                        Some(init) if init.diverge.is_none() && atom.0.is_none() => self.value(
                            &init.expr,
                            Event::Bind,
                            &format!("let {} = ", label(&l.pat)),
                            line,
                            next,
                        ),
                        Some(init) if atom.0.is_none() => {
                            let (_, otherwise) = init.diverge.as_ref().unwrap();
                            let diverge =
                                self.expr(otherwise, next, Contexts { tail: false, ..ctx });
                            self.test(
                                &init.expr,
                                &format!("let {} = ", label(&l.pat)),
                                next,
                                diverge,
                            )
                        }
                        _ => self.unknown(line, "объявление без модели"),
                    }
                }
                Stmt::Expr(e, semi) => self.expr(
                    e,
                    next,
                    Contexts {
                        tail: ctx.tail && i + 1 == b.stmts.len() && semi.is_none(),
                        ..ctx
                    },
                ),
                Stmt::Macro(_) => self.unknown(line, "макрос"),
                _ => self.unknown(line, "атрибут или локальное определение"),
            };
        }
        next
    }

    fn expr(&mut self, e: &Expr, next: usize, ctx: Contexts) -> usize {
        let line = e.span().start().line;
        match e {
            Expr::Paren(p) if p.attrs.is_empty() => self.expr(&p.expr, next, ctx),
            Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => {
                self.block(&b.block, next, ctx)
            }
            Expr::If(i) if i.attrs.is_empty() => {
                let yes = self.block(&i.then_branch, next, ctx);
                let no = i
                    .else_branch
                    .as_ref()
                    .map_or(next, |(_, e)| self.expr(e, next, ctx));
                self.test(&i.cond, "", yes, no)
            }
            Expr::Match(m) if m.attrs.is_empty() && !m.arms.is_empty() => {
                let mut arms = BTreeMap::new();
                for (i, a) in m.arms.iter().enumerate() {
                    let mut atom = Atom::default();
                    atom.visit_pat(&a.pat);
                    if a.guard.is_some() || !a.attrs.is_empty() || atom.0.is_some() {
                        return self.unknown(line, "условие или атрибут ветки match");
                    }
                    arms.insert(
                        format!("{} {}", i + 1, label(&a.pat)),
                        self.expr(&a.body, next, ctx),
                    );
                }
                let state = self.add(Event::Match, "$", line, []);
                self.states[state].next = arms;
                self.input(&m.expr, state)
            }
            Expr::Return(r) if r.attrs.is_empty() => {
                if let Some(v) = r.expr.as_deref() {
                    let unit = self.add(Event::Return, "()", line, []);
                    self.expr(v, unit, Contexts { tail: true, ..ctx })
                } else {
                    self.add(Event::Return, "()", line, [])
                }
            }
            Expr::ForLoop(f) if f.attrs.is_empty() && f.label.is_none() => {
                let mut atom = Atom::default();
                atom.visit_pat(&f.pat);
                if let Some(reason) = atom.0 {
                    return self.unknown(line, reason);
                }
                let head = self.add(
                    Event::Iterate,
                    format!("for {}", label(&f.pat)),
                    line,
                    [("end", next)],
                );
                let body = self.block(
                    &f.body,
                    head,
                    Contexts {
                        cycle: Some((head, next)),
                        tail: false,
                    },
                );
                self.states[head].next.insert("item".into(), body);
                self.evaluation(&f.expr, head)
            }
            Expr::Binary(b)
                if b.attrs.is_empty() && matches!(b.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) =>
            {
                let and = matches!(b.op, syn::BinOp::And(_));
                let skipped = if ctx.tail {
                    self.add(Event::Return, (!and).to_string(), line, [])
                } else {
                    self.add(Event::Action, (!and).to_string(), line, [("next", next)])
                };
                let right = self.expr(&b.right, next, ctx);
                if and {
                    self.test(&b.left, "", right, skipped)
                } else {
                    self.test(&b.left, "", skipped, right)
                }
            }
            Expr::While(w) if w.attrs.is_empty() && w.label.is_none() => {
                let head = self.add(Event::Loop, "while", line, []);
                let body = self.block(
                    &w.body,
                    head,
                    Contexts {
                        cycle: Some((head, next)),
                        tail: false,
                    },
                );
                let cond = self.test(&w.cond, "", body, next);
                self.states[head].next.insert("next".into(), cond);
                head
            }
            Expr::Loop(l) if l.attrs.is_empty() && l.label.is_none() => {
                let head = self.add(Event::Loop, "loop", line, []);
                let body = self.block(
                    &l.body,
                    head,
                    Contexts {
                        cycle: Some((head, next)),
                        tail: false,
                    },
                );
                self.states[head].next.insert("next".into(), body);
                head
            }
            Expr::Continue(c) if c.attrs.is_empty() && c.label.is_none() && ctx.cycle.is_some() => {
                ctx.cycle.unwrap().0
            }
            Expr::Break(b)
                if b.attrs.is_empty()
                    && b.label.is_none()
                    && b.expr.is_none()
                    && ctx.cycle.is_some() =>
            {
                ctx.cycle.unwrap().1
            }
            Expr::Assign(a) if a.attrs.is_empty() => {
                let mut atom = Atom::default();
                atom.visit_expr(&a.left);
                if let Some(reason) = atom.0 {
                    return self.unknown(line, reason);
                }
                self.value(
                    &a.right,
                    Event::Write,
                    &format!("{} = ", label(&a.left)),
                    line,
                    next,
                )
            }
            _ => self.value(
                e,
                if ctx.tail {
                    Event::Return
                } else {
                    Event::Action
                },
                "",
                line,
                next,
            ),
        }
    }

    fn test(&mut self, e: &Expr, prefix: &str, yes: usize, no: usize) -> usize {
        if prefix.is_empty() {
            match e {
                Expr::Paren(p) if p.attrs.is_empty() => return self.test(&p.expr, "", yes, no),
                Expr::Let(l) if l.attrs.is_empty() => {
                    let mut atom = Atom::default();
                    atom.visit_pat(&l.pat);
                    if let Some(reason) = atom.0 {
                        return self.unknown(l.span().start().line, reason);
                    }
                    return self.test(&l.expr, &format!("let {} = ", label(&l.pat)), yes, no);
                }
                Expr::Binary(b) if b.attrs.is_empty() => match b.op {
                    syn::BinOp::And(_) => {
                        let right = self.test(&b.right, "", yes, no);
                        return self.test(&b.left, "", right, no);
                    }
                    syn::BinOp::Or(_) => {
                        let right = self.test(&b.right, "", yes, no);
                        return self.test(&b.left, "", yes, right);
                    }
                    _ => {}
                },
                Expr::Unary(u) if u.attrs.is_empty() && matches!(u.op, syn::UnOp::Not(_)) => {
                    return self.test(&u.expr, "!", yes, no);
                }
                _ => {}
            }
        }
        let state = self.add(
            Event::Test,
            format!("{prefix}$"),
            e.span().start().line,
            [("yes", yes), ("no", no)],
        );
        self.input(e, state)
    }

    fn value(&mut self, e: &Expr, kind: Event, prefix: &str, line: usize, next: usize) -> usize {
        if kind == Event::Action {
            return self.evaluation(e, next);
        }
        let state = if kind == Event::Return {
            self.add(kind, "$", line, [])
        } else {
            self.add(kind, format!("{prefix}$"), line, [("next", next)])
        };
        self.input(e, state)
    }

    fn input(&mut self, e: &Expr, state: usize) -> usize {
        let mut atom = Atom::default();
        atom.visit_expr(e);
        if atom.0.is_none() {
            let text = &mut self.states[state].text;
            text.pop();
            text.push_str(&label(e));
            self.states[state].calls = atom.calls();
            state
        } else {
            self.evaluation(e, state)
        }
    }

    // Arguments are evaluated left to right, before application. Build the
    // continuation backwards so a residual exits before the remaining arguments.
    fn call(&mut self, e: &Expr, next: usize, reason: &str) -> usize {
        let line = e.span().start().line;
        let mut atom = Atom::default();
        let (receiver, callee, args, at) = match e {
            Expr::Call(c) if c.attrs.is_empty() && matches!(&*c.func, Expr::Path(_)) => {
                atom.visit_expr(&c.func);
                (None, label(&c.func), &c.args, line)
            }
            Expr::MethodCall(c) if c.attrs.is_empty() => {
                if let Some(types) = &c.turbofish {
                    atom.visit_angle_bracketed_generic_arguments(types);
                }
                let method = &c.method;
                let types = &c.turbofish;
                (
                    Some(&*c.receiver),
                    format!("$.{}", label(&quote::quote!(#method #types))),
                    &c.args,
                    method.span().start().line,
                )
            }
            _ => return self.unknown(line, reason),
        };
        if let Some(reason) = atom.0 {
            return self.unknown(line, reason);
        }
        let positions = (1..=args.len())
            .map(|i| format!("${i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let mut head = self.add(
            Event::Action,
            format!("{callee}({positions})"),
            at,
            [("next", next)],
        );
        for arg in args.iter().rev() {
            head = self.evaluation(arg, head);
        }
        if let Some(base) = receiver {
            head = self.evaluation(base, head);
        }
        head
    }

    fn evaluation(&mut self, e: &Expr, next: usize) -> usize {
        let line = e.span().start().line;
        match e {
            Expr::Paren(p) if p.attrs.is_empty() => self.evaluation(&p.expr, next),
            Expr::If(i) if i.attrs.is_empty() => self.expr(e, next, Contexts::default()),
            Expr::Match(m) if m.attrs.is_empty() && !m.arms.is_empty() => {
                self.expr(e, next, Contexts::default())
            }
            Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => {
                self.expr(e, next, Contexts::default())
            }
            Expr::Binary(b)
                if b.attrs.is_empty() && matches!(b.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) =>
            {
                self.expr(e, next, Contexts::default())
            }
            Expr::Unary(u)
                if u.attrs.is_empty()
                    && matches!(u.op, syn::UnOp::Not(_))
                    && matches!(&*u.expr, Expr::Try(_) | Expr::Await(_)) =>
            {
                let neg = self.add(Event::Action, "!$", line, [("next", next)]);
                self.evaluation(&u.expr, neg)
            }
            Expr::Try(t) if t.attrs.is_empty() => {
                let line = t.question_token.span.start().line;
                let exit = self.add(Event::Return, "FromResidual", line, []);
                let branch = self.add(
                    Event::Try,
                    "?",
                    line,
                    [("continue", next), ("residual", exit)],
                );
                self.evaluation(&t.expr, branch)
            }
            Expr::Await(a) if a.attrs.is_empty() => {
                let poll = self.add(
                    Event::Await,
                    "await",
                    a.await_token.span.start().line,
                    [("ready", next)],
                );
                self.states[poll].next.insert("pending".into(), poll);
                self.evaluation(&a.base, poll)
            }
            _ => {
                let mut atom = Atom::default();
                atom.visit_expr(e);
                match atom.0 {
                    Some(reason) => self.call(e, next, reason),
                    None => {
                        let id = self.add(Event::Action, label(e), line, [("next", next)]);
                        self.states[id].calls = atom.calls();
                        id
                    }
                }
            }
        }
    }

    // Number reachable states from entry, discarding dead suffixes after exits.
    fn reachable(self, start: usize) -> Self {
        let mut ids = vec![None; self.states.len()];
        let mut work = vec![start];
        ids[start] = Some(0);
        let mut states = vec![];
        while states.len() < work.len() {
            let mut s = self.states[work[states.len()]].clone();
            for to in s.next.values_mut() {
                *to = *ids[*to].get_or_insert_with(|| {
                    work.push(*to);
                    work.len() - 1
                });
            }
            states.push(s);
        }
        Self {
            guards: self.guards,
            states,
        }
    }
}

pub(crate) fn lower(function: &Function<'_>) -> Machine {
    let mut m = Machine {
        guards: function.guards.clone(),
        states: vec![],
    };
    let exit = m.add(Event::Return, "()", function.end(), []);
    let start = if function.transformed {
        m.unknown(function.start(), "преобразующий атрибут")
    } else {
        m.block(
            function.body,
            exit,
            Contexts {
                tail: true,
                cycle: None,
            },
        )
    };
    m.reachable(start)
}

pub fn extract(source: &str, name: &str) -> Result<Machine> {
    Ok(located(source, name)?.0)
}

pub(crate) fn located(
    source: &str,
    name: &str,
) -> Result<(Machine, std::ops::RangeInclusive<usize>)> {
    crate::project::with_stack(circuit_model::stack::source_stack(source), || {
        let file = syn::parse_file(source).context("Не удалось разобрать Rust")?;
        let mut found = flow::ast_functions(&file)
            .into_iter()
            .filter(|f| f.name == name);
        let f = found
            .next()
            .with_context(|| format!("Не найдено точное имя {name}"))?;
        ensure!(found.next().is_none(), "Неоднозначная функция {name}");
        Ok((lower(&f), f.start()..=f.end()))
    })?
}

pub fn lift(files: &FileMap, entries: &[String]) -> Result<Schema> {
    ensure!(
        !entries.is_empty(),
        "Для --trace укажите --entry 'src/lib.rs#Type::method'"
    );
    let mut schema = Schema::default();
    for selector in entries {
        let (path, name) = selector
            .rsplit_once('#')
            .context("Нужен путь и символ через #")?;
        let source = files
            .get(path)
            .with_context(|| format!("Нет файла {path}"))?;
        let machine = extract(source, name)?;
        ensure!(schema.node(name).is_none(), "Повторное имя узла {name}");
        if schema.entry.is_empty() {
            schema.entry = name.to_owned()
        }
        schema.nodes.push(Node {
            id: name.into(),
            kind: "trace".into(),
            implementation: Some(Implementation {
                mode: Mode::Manual,
                symbol: name.into(),
                file: Some(path.into()),
            }),
            behavior: Some(serde_json::to_value(machine)?),
            ..Default::default()
        });
    }
    Ok(schema)
}

impl Machine {
    pub fn validate(&self) -> Result<()> {
        ensure!(!self.states.is_empty(), "Пустая схема действий");
        let mut seen = vec![false; self.states.len()];
        let mut stack = vec![0];
        while let Some(i) = stack.pop() {
            ensure!(i < self.states.len(), "Нет состояния {i}");
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            let s = &self.states[i];
            let keys = s.next.keys().map(String::as_str);
            let ok = match s.kind {
                Event::Test => keys.eq(["no", "yes"]),
                Event::Iterate => keys.eq(["end", "item"]),
                Event::Try => keys.eq(["continue", "residual"]),
                Event::Await => keys.eq(["pending", "ready"]) && s.next["pending"] == i,
                Event::Match => !s.next.is_empty() && !s.next.contains_key(""),
                Event::Return | Event::Open => s.next.is_empty(),
                _ => keys.eq(["next"]),
            };
            ensure!(ok, "Неверные исходы состояния {i}");
            stack.extend(s.next.values().copied());
        }
        ensure!(
            seen.into_iter().all(|x| x),
            "В схеме есть состояния без пути от входа"
        );
        Ok(())
    }
}

// Breadth-first product traversal gives a shortest distinguishing sequence.
// A join, repeated poll or back edge never expands the same state pair twice.
pub fn compare(a: &Machine, b: &Machine, deadline: Option<Instant>) -> Report {
    let expired = || deadline.is_none_or(|d| Instant::now() >= d);
    if expired() {
        return Report::open("Бюджет проверки исчерпан");
    }
    for m in [a, b] {
        if let Err(e) = m.validate() {
            return Report::open(e.to_string());
        }
    }
    if a.guards != b.guards {
        return Report::open("Различаются условия компиляции");
    }
    let mut report = Report::open("Бюджет проверки исчерпан");
    let mut queue = VecDeque::from([(0, 0)]);
    let mut gap = None;
    let mut previous =
        BTreeMap::<(usize, usize), Option<((usize, usize), &str)>>::from([((0, 0), None)]);
    while let Some((i, j)) = queue.pop_front() {
        if expired() {
            return report;
        }
        report.explored += 1;
        let (l, r) = (&a.states[i], &b.states[j]);
        if let Some(s) = [l, r].into_iter().find(|s| s.kind == Event::Open) {
            gap.get_or_insert(s);
            continue;
        }
        if l.kind != r.kind || l.text != r.text || !l.next.keys().eq(r.next.keys()) {
            report.status = Status::Refuted;
            report.reason = "В графах явных действий есть расхождение. Путь условный.".into();
            report.before = Some(l.into());
            report.after = Some(r.into());
            let mut cursor = (i, j);
            while let Some((from, choice)) = previous[&cursor] {
                let step = &a.states[from.0];
                report.path.push(Step {
                    state: from.0,
                    kind: step.kind,
                    text: step.text.clone(),
                    outcome: choice.into(),
                });
                cursor = from;
            }
            report.path.reverse();
            return report;
        }
        for (outcome, x) in &l.next {
            let to = (*x, r.next[outcome]);
            if let std::collections::btree_map::Entry::Vacant(slot) = previous.entry(to) {
                slot.insert(Some(((i, j), outcome)));
                queue.push_back(to);
            }
        }
    }
    if let Some(s) = gap {
        let suffix = if s.line == 0 {
            String::new()
        } else {
            format!(" · строка {}", s.line)
        };
        report.reason = format!("Нет модели · {}{suffix}", s.text);
        return report;
    }
    report.status = Status::Proved;
    report.reason = "Графы явных действий совпадают для всех последовательностей исходов.".into();
    report
}

#[derive(Serialize)]
pub struct Walk {
    pub steps: Vec<Step>,
    pub stop: Point,
    pub consumed: usize,
    pub complete: bool,
}

impl Machine {
    pub fn follow(&self, choices: &[String]) -> Result<Walk> {
        self.validate()?;
        let mut steps = vec![];
        let mut at = 0;
        let mut consumed = 0;
        let mut visited = std::collections::BTreeSet::new();
        loop {
            let s = &self.states[at];
            let stop = || Point::from(s);
            let outcome = if s.next.contains_key("next") && s.kind != Event::Match {
                Some("next")
            } else {
                choices.get(consumed).map(String::as_str)
            };
            let next = outcome.and_then(|k| s.next.get_key_value(k));
            if next.is_none() || !visited.insert((at, consumed)) {
                return Ok(Walk {
                    steps,
                    stop: stop(),
                    consumed,
                    complete: s.kind == Event::Return && consumed == choices.len(),
                });
            }
            let (key, to) = next.unwrap();
            if key != "next" || s.kind == Event::Match {
                consumed += 1
            }
            steps.push(Step {
                state: at,
                kind: s.kind,
                text: s.text.clone(),
                outcome: key.clone(),
            });
            at = *to;
        }
    }
}

// Only compare unambiguous leaf calls. The CFG test rules out swaps between
// disjoint arms, and loop back edges cannot manufacture an ordering.
impl Machine {
    fn landmarks(&self) -> BTreeMap<&str, (usize, &Call)> {
        let mut unique = BTreeMap::new();
        for (i, s) in self.states.iter().enumerate() {
            for c in &s.calls {
                unique
                    .entry(c.text.as_str())
                    .and_modify(|p| *p = None)
                    .or_insert(Some((i, c)));
            }
        }
        unique
            .into_iter()
            .filter_map(|(text, site)| Some((text, site?)))
            .collect()
    }

    fn dominates(&self, first: usize, second: usize, until: Instant) -> bool {
        if first == second {
            return false;
        }
        let mut seen = vec![false; self.states.len()];
        seen[first] = true;
        let mut work = vec![0];
        while let Some(id) = work.pop() {
            if id == second || Instant::now() >= until {
                return false;
            }
            if !std::mem::replace(&mut seen[id], true) {
                work.extend(self.states[id].next.values().copied())
            }
        }
        true
    }
}

pub(crate) fn review(a: &Function<'_>, b: &Function<'_>, deadline: Option<Instant>) -> Report {
    let left = lower(a);
    let right = lower(b);
    let mut result = compare(&left, &right, deadline);
    let Some(until) = deadline else { return result };
    if result.status != Status::Refuted || Instant::now() >= until {
        return result;
    }
    let other = right.landmarks();
    let mut common = left
        .landmarks()
        .into_iter()
        .filter_map(|(text, site)| Some((site, *other.get(text)?)))
        .collect::<Vec<_>>();
    let pos = |s: &Call| (s.line, s.column);
    common.sort_unstable_by_key(|((_, s), _)| pos(s));
    for pair in common.windows(2) {
        if Instant::now() >= until {
            break;
        }
        let ((i, x), (j, y)) = pair[0];
        let ((k, u), (l, v)) = pair[1];
        if pos(y) > pos(v) && left.dominates(i, k, until) && right.dominates(l, j, until) {
            result.reordered.push(Reordering {
                before: [x.clone(), u.clone()],
                after: [v.clone(), y.clone()],
            });
        }
    }
    result
}
