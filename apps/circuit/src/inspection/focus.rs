//! Local differences between syntactic steps. These do not establish reachability.
use crate::predicates::{self, PredicateReport};
use crate::{
    flow::{Step, show},
    reading::Section,
};
use quote::ToTokens;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
use syn::{BinOp, Expr, UnOp};

#[derive(Serialize)]
pub struct At {
    pub(crate) section: usize,
    line: usize,
    text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    guards: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    scope: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub setup: Vec<String>,
}

#[derive(Serialize)]
pub struct Fork {
    pub when: String,
    pub before: String,
    pub after: String,
}

#[derive(Serialize)]
pub struct Shift {
    pub kind: String,
    pub before: Option<At>,
    pub after: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fork: Option<Fork>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<PredicateReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arithmetic: Option<crate::arithmetic::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub following: Option<At>,
}

pub type Renames<'a> = BTreeMap<&'a str, &'a str>;

struct Site<'a> {
    item: &'a Step,
    then: Option<String>,
    scope: Vec<&'a str>,
    guards: Vec<&'a str>,
    next_wait: Option<&'a Step>,
    next: Option<&'a Step>,
    preceding: &'a [Step],
}

fn collect<'a>(
    list: &'a [Step],
    scope: &mut Vec<&'a str>,
    guards: &mut Vec<&'a str>,
    next_wait: Option<&'a Step>,
    out: &mut Vec<Site<'a>>,
) {
    let mut waiting = next_wait;
    for (ix, step) in list.iter().enumerate().rev() {
        let n = guards.len();
        guards.extend(step.guards.iter().map(String::as_str));
        let kind = step.kind.as_str();
        let boundary = matches!(kind, "closure" | "loop");
        let nested = matches!(kind, "if" | "else" | "arm" | "closure" | "loop" | "match");
        if nested {
            scope.extend([kind, &step.text]);
        }
        if !step.children.is_empty() {
            collect(
                &step.children,
                scope,
                guards,
                if boundary { None } else { waiting },
                out,
            );
        }
        if nested {
            scope.truncate(scope.len() - 2);
        }
        if matches!(
            kind,
            "if" | "match"
                | "loop"
                | "assign"
                | "call"
                | "return"
                | "break"
                | "let"
                | "try"
                | "value"
                | "opaque"
        ) {
            let then = step.direct_exit.clone();
            out.push(Site {
                item: step,
                then,
                scope: scope.clone(),
                guards: guards.clone(),
                next_wait: waiting,
                next: list.get(ix + 1),
                preceding: &list[..ix],
            });
        }
        guards.truncate(n);
        if step.waits {
            waiting = Some(step);
        }
    }
}

fn sites(s: &Section) -> Vec<Site<'_>> {
    let mut out = vec![];
    collect(
        &s.flow.steps,
        &mut vec![],
        &mut s.flow.guards.iter().map(String::as_str).collect(),
        None,
        &mut out,
    );
    out.reverse();
    out
}

pub(crate) fn strip(e: &Expr) -> &Expr {
    match e {
        Expr::Paren(x) => strip(&x.expr),
        Expr::Group(x) => strip(&x.expr),
        _ => e,
    }
}
fn stated(e: &Expr, yes: bool) -> String {
    match strip(e) {
        Expr::Unary(u) if matches!(u.op, UnOp::Not(_)) => stated(&u.expr, !yes),
        other => {
            if yes {
                show(other)
            } else {
                format!("!({})", show(other))
            }
        }
    }
}

// For a short-circuit suffix the distinguishing case is a single conjunction.
// An operand may itself be a call. The result describes only normal evaluation.
fn suffix(simple: &Expr, extended: &Expr) -> Option<(String, bool)> {
    let Expr::Binary(op) = strip(extended) else {
        return None;
    };
    if strip(simple) != strip(&op.left) {
        return None;
    }
    let truth = match op.op {
        BinOp::And(_) => true,
        BinOp::Or(_) => false,
        _ => return None,
    };
    if strip(simple) == strip(&op.right) {
        return None;
    }
    Some((
        format!(
            "({}) && ({})",
            stated(simple, truth),
            stated(&op.right, !truth)
        ),
        truth,
    ))
}

fn branch(a: &Site<'_>, b: &Site<'_>) -> Option<Fork> {
    if a.item.kind != "if" {
        return None;
    }
    let exit = a.then.as_ref()?;
    if a.then != b.then || a.scope != b.scope || a.guards != b.guards {
        return None;
    }
    let old = syn::parse_str::<Expr>(a.item.condition.as_deref()?).ok()?;
    let new = syn::parse_str::<Expr>(b.item.condition.as_deref()?).ok()?;
    let (when, used_to_exit) =
        suffix(&old, &new).or_else(|| suffix(&new, &old).map(|(s, t)| (s, !t)))?;
    let next = "Пройти дальше".to_string();
    let (before, after) = if used_to_exit {
        (exit.clone(), next)
    } else {
        (next, exit.clone())
    };
    Some(Fork {
        when,
        before,
        after,
    })
}

impl Site<'_> {
    fn loc(&self, i: usize) -> At {
        At {
            setup: vec![],
            section: i,
            line: self.item.start,
            text: self.item.text.clone(),
            scope: self.scope.iter().map(|s| s.to_string()).collect(),
            guards: self.guards.iter().map(|s| s.to_string()).collect(),
        }
    }
    fn target(&self) -> Option<(&str, &str, &[&str])> {
        Some((
            &self.item.kind,
            self.item.call_target.as_deref()?,
            &self.scope,
        ))
    }
    fn operand(&self) -> Option<(&str, &[&str])> {
        if !matches!(&*self.item.kind, "call" | "value") {
            return None;
        }
        Some((&self.item.arithmetic.as_ref()?.operand, &self.scope))
    }
    fn key(&self, by_target: bool, by_operand: bool) -> (&str, bool, Option<&str>, &[&str]) {
        if by_operand && let Some((operand, scope)) = self.operand() {
            return ("arithmetic", false, Some(operand), scope);
        }
        let anchor = match &*self.item.kind {
            "let" | "assign" => self.item.text.split_once(" = ").map(|v| v.0),
            "call" | "try" if by_target => self.item.call_target.as_deref(),
            "call" | "try" => self.item.call_shape.as_deref(),
            _ => self.then.as_deref(),
        };
        (&self.item.kind, by_target, anchor, &self.scope)
    }
    fn identity(&self) -> (&str, &str, &[&str], &[&str]) {
        (&self.item.kind, &self.item.text, &self.scope, &self.guards)
    }
    fn changed(&self, s: &Section) -> bool {
        let k = s.changed.partition_point(|l| *l < self.item.start);
        s.changed.get(k).is_some_and(|l| *l <= self.item.end)
    }
}

fn decision(
    a: &Section,
    old: &Site<'_>,
    b: &Section,
    new: &Site<'_>,
    deadline: Option<Instant>,
) -> Option<PredicateReport> {
    if old.item.kind != "if" || new.item.kind != "if" {
        return None;
    }
    let (left, right) = (old.item.condition.as_ref()?, new.item.condition.as_ref()?);
    if old.scope != new.scope || old.guards != new.guards || left == right {
        return None;
    }
    let types = a
        .flow
        .inputs
        .iter()
        .filter(|(k, ty)| b.flow.inputs.get(*k) == Some(*ty))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let remaining = deadline?.checked_duration_since(Instant::now())?;
    if remaining.is_zero() {
        return None;
    }
    predicates::compare(left, right, &types, remaining)
}

fn propagation(site: &Site<'_>) -> Option<String> {
    let expr = site.item.condition.as_deref()?;
    if site.item.kind == "try" {
        return Some(expr.to_owned());
    }
    if site.item.kind != "if" || site.then.is_none() {
        return None;
    }
    let e = syn::parse_str::<Expr>(expr).ok()?;
    let Expr::MethodCall(m) = strip(&e) else {
        return None;
    };
    if !m.args.is_empty()
        || !matches!(
            m.method.to_string().as_str(),
            "is_none" | "is_err" | "is_break"
        )
    {
        return None;
    }
    Some(m.receiver.to_token_stream().to_string())
}

fn exit_loc(site: &Site<'_>, section: usize) -> At {
    let mut point = site.loc(section);
    if let Some(action) = &site.then {
        point.text = format!("if {} {{ {action} }}", point.text);
    } else {
        point.text.push('?');
    }
    point
}

fn one_line<'a>(section: &'a Section, s: &Step) -> Option<(usize, &'a str)> {
    let mut lines = section
        .changed
        .iter()
        .copied()
        .filter(|n| *n >= s.start && *n <= s.end);
    let line = lines.next()?;
    if lines.next().is_some() {
        return None;
    }
    let text = section
        .source
        .lines()
        .nth(line.checked_sub(section.flow.start)?)?
        .trim();
    (!text.is_empty()).then_some((line, text))
}

fn pair(
    a: &Section,
    i: usize,
    b: &Section,
    j: usize,
    out: &mut Vec<Shift>,
    deadline: Option<Instant>,
) {
    let old = sites(a);
    let new = sites(b);
    let unchanged_old: BTreeSet<_> = old
        .iter()
        .filter(|x| x.changed(a))
        .map(Site::identity)
        .collect();
    let unchanged_new: BTreeSet<_> = new
        .iter()
        .filter(|x| x.changed(b))
        .map(Site::identity)
        .collect();
    let mut balance = BTreeMap::new();
    for site in &old {
        *balance.entry(site.identity()).or_insert(0i64) -= 1;
    }
    for site in &new {
        *balance.entry(site.identity()).or_insert(0i64) += 1;
    }
    // Prefer a stable target when arguments change. Only match by receiver and
    // arguments when the target itself disappeared in the other revision.
    let targets: BTreeSet<_> = old.iter().filter_map(Site::target).collect();
    let shared: BTreeSet<_> = new
        .iter()
        .filter_map(Site::target)
        .filter(|t| targets.contains(t))
        .collect();
    let named = |site: &Site<'_>| site.target().is_some_and(|t| shared.contains(&t));
    let operands: BTreeSet<_> = old.iter().filter_map(Site::operand).collect();
    let both: BTreeSet<_> = new
        .iter()
        .filter_map(Site::operand)
        .filter(|v| operands.contains(v))
        .collect();
    let by_operand = |site: &Site<'_>| site.operand().is_some_and(|v| both.contains(&v));
    let mut prior = BTreeMap::new();
    let mut counts = BTreeMap::new();
    for site in old
        .iter()
        .filter(|s| s.changed(a) && !unchanged_new.contains(&s.identity()))
    {
        prior
            .entry(site.key(named(site), by_operand(site)))
            .or_insert_with(Vec::new)
            .push(site);
    }
    for site in new
        .iter()
        .filter(|s| s.changed(b) && !unchanged_old.contains(&s.identity()))
    {
        *counts
            .entry(site.key(named(site), by_operand(site)))
            .or_insert(0usize) += 1;
    }
    let exits = |group: &[Site<'_>], section: &Section| {
        let mut found = BTreeMap::new();
        for (index, site) in group.iter().enumerate().filter(|(_, s)| s.changed(section)) {
            if let Some(arg) = propagation(site) {
                found.entry(arg).or_insert_with(Vec::new).push(index);
            }
        }
        found
    };
    let past = exits(&old, a);
    let future = exits(&new, b);
    let mut covered: Option<(&Step, &Step)> = None;
    for site in &new {
        if !site.changed(b) || unchanged_old.contains(&site.identity()) {
            continue;
        }
        let kind = site.item.kind.as_str();
        let prev = prior.get(&site.key(named(site), by_operand(site)));
        if let Some(arg) = propagation(site)
            && let Some([index]) = past.get(&arg).map(Vec::as_slice)
            && future.get(&arg).is_some_and(|v| v.len() == 1)
            && let left = &old[*index]
            && left.item.kind != kind
            && left.scope == site.scope
            && left.guards == site.guards
        {
            out.push(Shift {
                kind: "propagation".into(),
                before: Some(exit_loc(left, i)),
                after: exit_loc(site, j),
                action: None,
                following: None,
                fork: None,
                arithmetic: None,
                decision: None,
            });
            continue;
        }
        if let Some([left]) = prev.map(Vec::as_slice)
            && counts[&site.key(named(site), by_operand(site))] == 1
            && (matches!(
                kind,
                "if" | "match" | "loop" | "return" | "assign" | "let" | "call" | "value" | "try"
            ) || site.guards != left.guards)
        {
            // A single try expression can be printed in full by its assignment.
            if kind == "try"
                && covered
                    .is_some_and(|(l, r)| std::ptr::eq(l, left.item) && std::ptr::eq(r, site.item))
            {
                continue;
            }
            if matches!(kind, "let" | "assign" | "return")
                && let ([l], [r]) = (left.item.children.as_slice(), site.item.children.as_slice())
                && l.kind == "try"
                && r.kind == "try"
                && left.item.text.ends_with(&format!("{}?", l.text))
                && site.item.text.ends_with(&format!("{}?", r.text))
            {
                covered = Some((l, r));
            }
            let mut first = left.loc(i);
            let mut second = site.loc(j);
            let mut label = kind;
            if kind == "call"
                && first.text.len().max(second.text.len()) > 240
                && let Some((line1, text1)) = one_line(a, left.item)
                && let Some((line2, text2)) = one_line(b, site.item)
                && text1 != text2
            {
                (first.line, first.text) = (line1, text1.to_owned());
                (second.line, second.text) = (line2, text2.to_owned());
                label = "call_line";
            }
            let arithmetic = if deadline.is_some_and(|d| Instant::now() < d)
                && left.scope == site.scope
                && left.guards == site.guards
                && let (Some(x), Some(y)) = (&left.item.arithmetic, &site.item.arithmetic)
            {
                crate::arithmetic::compare(x, &a.flow.inputs, y, &b.flow.inputs)
            } else {
                None
            };
            if arithmetic.is_some() {
                label = "arithmetic";
            }
            out.push(Shift {
                kind: label.to_string(),
                before: Some(first),
                after: second,
                action: site.then.clone(),
                arithmetic,
                fork: branch(left, site),
                following: None,
                decision: decision(a, left, b, site, deadline),
            });
        } else if site.then.is_some() && prev.is_none() && balance[&site.identity()] > 0 {
            let following = site
                .next
                .filter(|x| matches!(x.kind.as_str(), "if" | "match" | "loop" | "call" | "try"))
                .map(|x| At {
                    setup: vec![],
                    section: j,
                    line: x.start,
                    text: x.text.clone(),
                    guards: x.guards.clone(),
                    scope: vec![],
                });
            let kind = if kind == "let" {
                "else_exit"
            } else {
                "early_exit"
            };
            out.push(Shift {
                kind: kind.to_string(),
                before: None,
                after: site.loc(j),
                fork: None,
                arithmetic: None,
                decision: None,
                action: site.then.clone(),
                following,
            });
        } else if kind == "call"
            && site.item.explicit_drop
            && let Some(wait) = site.next_wait
        {
            out.push(Shift {
                kind: "drop_before_await".into(),
                before: None,
                after: site.loc(j),
                fork: None,
                arithmetic: None,
                decision: None,
                action: None,
                following: Some(At {
                    setup: vec![],
                    section: j,
                    line: wait.start,
                    text: wait.text.clone(),
                    guards: wait.guards.clone(),
                    scope: vec![],
                }),
            });
        }
    }
}

#[derive(Serialize, Default)]
pub struct Assertions {
    pub before: Vec<At>,
    pub after: Vec<At>,
}

pub fn assertions(before: &[Section], after: &[Section], renamed: &Renames<'_>) -> Assertions {
    fn has_assertion(steps: &[Step]) -> bool {
        steps
            .iter()
            .any(|s| s.assertion || has_assertion(&s.children))
    }
    let mut changes = Assertions::default();
    let mut old = BTreeMap::new();
    let mut new = BTreeMap::new();
    for (sections, lookup, previous) in [(before, &mut old, true), (after, &mut new, false)] {
        for (i, s) in sections.iter().enumerate() {
            if !has_assertion(&s.flow.steps) {
                continue;
            }
            let path = if previous {
                renamed.get(s.path.as_str()).copied().unwrap_or(&s.path)
            } else {
                &s.path
            };
            for site in sites(s)
                .into_iter()
                .filter(|x| x.item.assertion && x.changed(s))
            {
                let mut at = site.loc(i);
                at.setup = site
                    .preceding
                    .iter()
                    .rev()
                    .take_while(|x| {
                        !x.assertion
                            && matches!(x.kind.as_str(), "call" | "loop" | "let" | "assign" | "try")
                    })
                    .map(|x| match (x.kind.as_str(), x.children.as_slice()) {
                        ("loop", [body])
                            if body.children.is_empty()
                                && matches!(body.kind.as_str(), "call" | "assign" | "let") =>
                        {
                            format!("{} {{ {} }}", x.text, body.text)
                        }
                        ("loop", _) => format!("{} {{ … }}", x.text),
                        _ => x.text.clone(),
                    })
                    .collect();
                at.setup.reverse();
                let key = (
                    path,
                    &s.flow.name,
                    at.text.clone(),
                    at.scope.clone(),
                    at.guards.clone(),
                );
                lookup.entry(key).or_insert_with(Vec::new).push(at);
            }
        }
    }
    for (k, mut group) in old {
        if let Some(items) = new.get_mut(&k) {
            let count = group.len().min(items.len());
            group.truncate(group.len() - count);
            items.truncate(items.len() - count);
        }
        changes.before.extend(group);
    }
    changes.after.extend(new.into_values().flatten());
    for items in [&mut changes.before, &mut changes.after] {
        items.sort_by_key(|v| (v.section, v.line));
    }
    changes
}

impl Assertions {
    pub fn text(
        &self,
        out: &mut String,
        before: &[Section],
        after: &[Section],
        include: impl Fn(&str) -> bool,
    ) -> bool {
        let old: Vec<_> = self
            .before
            .iter()
            .filter(|a| include(&before[a.section].path))
            .collect();
        let new: Vec<_> = self
            .after
            .iter()
            .filter(|a| include(&after[a.section].path))
            .collect();
        if old.is_empty() && new.is_empty() {
            return false;
        }
        out.push_str("\nИзменённые проверки · макросы по тексту, без запуска\n");
        for (prefix, sections, items) in [("−", before, &old), ("+", after, &new)] {
            for a in items.iter().take(4) {
                let f = &sections[a.section];
                out.push_str(&format!(
                    "  {prefix} {}:{} · {}\n",
                    f.path, a.line, f.flow.name
                ));
                let mut near = a
                    .scope
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| p[1].as_str())
                    .collect::<Vec<_>>();
                near.extend(a.setup.iter().map(String::as_str));
                if !near.is_empty() {
                    out.push_str(&format!("    Рядом · {}\n", near.join(" · ")));
                }
                out.push_str(&format!("    {}\n", a.text));
            }
            if items.len() > 4 {
                out.push_str(&format!("  {prefix} ещё {}\n", items.len() - 4));
            }
        }
        true
    }
}

pub fn diff(
    before: &[Section],
    after: &[Section],
    renamed: &Renames<'_>,
    deadline: Option<Instant>,
) -> Vec<Shift> {
    let mut out = vec![];
    let mut lookup = BTreeMap::new();
    for (i, s) in before.iter().enumerate() {
        let path = renamed.get(s.path.as_str()).copied().unwrap_or(&s.path);
        lookup
            .entry((path, &s.flow.name))
            .or_insert_with(Vec::new)
            .push(i);
    }
    for (j, s) in after.iter().enumerate() {
        if let Some([i]) = lookup
            .get(&(s.path.as_str(), &s.flow.name))
            .map(Vec::as_slice)
        {
            pair(&before[*i], *i, s, j, &mut out, deadline);
        }
    }
    out.sort_by_key(|d| {
        if d.decision
            .as_ref()
            .is_some_and(|r| r.status == circuit_prove::Status::Proved)
        {
            5
        } else if d.decision.as_ref().is_some_and(|r| r.witness.is_some())
            || d.arithmetic.is_some()
            || d.fork.is_some()
        {
            0
        } else if d.following.is_some() {
            1
        } else if matches!(&*d.kind, "early_exit" | "else_exit" | "propagation") {
            2
        } else if matches!(&*d.kind, "if" | "match" | "loop") {
            3
        } else {
            4
        }
    });
    out
}

pub fn text<'a>(out: &mut String, items: impl IntoIterator<Item = &'a Shift>, after: &[Section]) {
    let items: Vec<_> = items.into_iter().collect();
    if items.is_empty() {
        return;
    }
    out.push_str("\nИзменения в ветвях · локально по синтаксису, достижимость не проверена\n");
    for change in items.iter().take(8) {
        let at = &change.after;
        let section = &after[at.section];
        out.push_str(&format!(
            "  {}:{} · {}\n",
            section.path, at.line, section.flow.name
        ));
        if let Some(r) = &change.arithmetic {
            out.push_str(&format!(
                "    При одинаковом X = {} ({}) в обеих версиях. Переполнение при X ∈ [{}; {}].\n",
                r.operand, r.ty, r.from, r.to
            ));
            for p in &r.profiles {
                let checks = if p.checks { "yes" } else { "no" };
                out.push_str(&format!(
                    "    X = {} · overflow-checks={checks} · {} → {}\n",
                    r.from, p.before, p.after
                ));
            }
            out.push_str("    Только последняя операция со стандартными целыми Rust. За пределами интервала ответы совпадают.\n");
        } else if let Some(d) = &change.decision {
            let scope = if d.context.is_empty() {
                "условие"
            } else {
                "фрагмент условия"
            };
            let inputs = d
                .inputs
                .iter()
                .map(|(k, t)| format!("{k}: {t}"))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!(
                "    {scope} · {} → {} · [{inputs}]\n",
                d.before, d.after
            ));
            for g in &d.context {
                out.push_str(&format!("    При {} = {}\n", g.expression, g.required));
            }
            if let Some(w) = &d.witness {
                out.push_str(&format!(
                    "    {} · {} → {}\n",
                    serde_json::json!(w.inputs),
                    w.before,
                    w.after
                ));
            } else if d.status == circuit_prove::Status::Proved {
                out.push_str("    Результат совпадает на всех значениях этих скалярных типов.\n");
            } else {
                out.push_str("    Без вывода.\n");
            }
        } else if let Some(f) = &change.fork {
            out.push_str(&format!(
                "    Если {} · {} → {}\n",
                f.when, f.before, f.after
            ));
        } else if let Some(wait) = &change.following
            && change.kind == "drop_before_await"
        {
            out.push_str(&format!(
                "    {} · далее по тексту {}\n",
                at.text, wait.text
            ));
        } else if let Some(exit) = &change.action {
            let label = if change.kind == "else_exit" {
                "Если образец не совпал"
            } else {
                "Выход после правки"
            };
            out.push_str(&format!("    {label} · {} → {}\n", at.text, exit));
        } else if let Some(a) = &change.before {
            out.push_str(&format!("    {} · {} → {}\n", change.kind, a.text, at.text));
        }
    }
    if items.len() > 8 {
        out.push_str(&format!(
            "  Ещё {} · полный список в JSON или HTML\n",
            items.len() - 8
        ));
    }
}
