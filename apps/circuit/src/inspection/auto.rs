use crate::{
    flow,
    reading::{self, Reading, Section},
    verify,
};
use anyhow::Result;
use circuit_patch::GitChange;
use serde::Serialize;
use similar::{ChangeTag, TextDiff};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(clap::Args)]
pub struct Args {
    /// Начальная Git-ревизия.
    #[arg(long, default_value = "HEAD")]
    pub base: String,
    /// Конечная Git-ревизия или WORKTREE.
    #[arg(long, default_value = "WORKTREE")]
    pub head: String,
    /// Показывать изменения после ранее просмотренной ревизии.
    #[arg(long)]
    pub since: Option<String>,
    #[arg(long)]
    pub title: Option<String>,
    /// Ссылка на GitHub PR для перехода к строкам исходников по SHA.
    #[arg(long,value_parser=pr_url)]
    pub pr: Option<String>,
    /// Путь из исходного комментария. Влияет только на порядок.
    #[arg(long)]
    pub review_path: Option<String>,
    /// Якорь GitHub для перехода к исходному событию.
    #[arg(long,requires="pr",value_parser=review_event)]
    pub review_event: Option<String>,
    /// Как выбраны сравниваемые версии, например ревизия из комментария.
    #[arg(long)]
    pub scope_note: Option<String>,
    #[arg(long)]
    pub context: Option<String>,
    #[arg(long)]
    pub observations: Option<PathBuf>,
    /// Импорт результатов отдельного запуска публичных вызовов.
    #[arg(long)]
    pub replay_report: Option<PathBuf>,
    #[arg(long)]
    pub html: Option<PathBuf>,
    /// Время для проверки моделей и графов действий. 0 отключает проверки.
    #[arg(long, default_value = "5s", value_parser = crate::cli::duration)]
    pub budget: Duration,
    #[arg(long)]
    pub json: bool,
    /// Компактное сообщение для IDE или агента.
    #[arg(long, conflicts_with = "json")]
    pub brief: bool,
}

pub(crate) fn review_event(value: &str) -> Result<String, String> {
    if let Some(id) = value
        .strip_prefix("discussion_r")
        .or_else(|| value.strip_prefix("pullrequestreview-"))
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
    {
        Ok(value.to_owned())
    } else {
        Err("Нужен якорь GitHub discussion_r… или pullrequestreview-…".into())
    }
}

pub(crate) fn pr_url(url: &str) -> Result<String, String> {
    let parts = url
        .strip_prefix("https://github.com/")
        .unwrap_or("")
        .split('/')
        .collect::<Vec<_>>();
    let valid = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
    };
    if let [owner, repo, "pull", number] = parts.as_slice()
        && valid(owner)
        && valid(repo)
        && number.bytes().all(|b| b.is_ascii_digit())
        && number.parse::<u64>().is_ok_and(|x| x > 0)
    {
        Ok(url.to_string())
    } else {
        Err("Ожидается https://github.com/owner/repo/pull/42".into())
    }
}

#[derive(Serialize)]
pub struct LineRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Serialize)]
pub struct FileCoverage {
    pub path: String,
    pub status: String,
    pub before_path: Option<String>,
    pub after_path: Option<String>,
    pub uncovered_before: Vec<LineRange>,
    pub uncovered_after: Vec<LineRange>,
    pub sections: Vec<String>,
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_full_diff: Option<bool>,
    pub discussed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_change: Option<TextChange>,
}

#[derive(Serialize)]
pub struct ScalarCheck {
    pub path: String,
    pub function: String,
    pub status: circuit_prove::Status,
    pub method: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocker: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub signature_blockers: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace: Option<crate::trace::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fragment: Option<FragmentCheck>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<verify::Example>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<circuit_model::Expr>,
}

#[derive(Serialize)]
pub struct FragmentCheck {
    pub status: circuit_prove::Status,
    pub scope: &'static str,
    pub summarized_loop: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<circuit_prove::Interval>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<verify::Example>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<circuit_model::Expr>,
}

#[path = "replay.rs"]
mod replay;

#[derive(Serialize)]
pub struct AutoReview {
    #[serde(flatten)]
    pub reading: Reading,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_event: Option<String>,
    pub files: Vec<FileCoverage>,
    pub since: Option<String>,
    pub scope: String,
    pub full_changes: Option<Vec<GitChange>>,
    pub checks: Vec<ScalarCheck>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay: Option<replay::Report>,
}

fn lines(old: &str, new: &str) -> (BTreeSet<usize>, BTreeSet<usize>) {
    let diff = TextDiff::from_lines(old, new);
    let mut before = BTreeSet::new();
    let mut after = BTreeSet::new();
    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Delete => {
                before.insert(change.old_index().unwrap() + 1);
            }
            ChangeTag::Insert => {
                after.insert(change.new_index().unwrap() + 1);
            }
            ChangeTag::Equal => {}
        }
    }
    (before, after)
}

fn ranges(lines: &BTreeSet<usize>) -> Vec<LineRange> {
    let mut out: Vec<LineRange> = Vec::new();
    for &line in lines {
        if let Some(last) = out.last_mut()
            && last.end + 1 == line
        {
            last.end = line;
            continue;
        }
        out.push(LineRange {
            start: line,
            end: line,
        });
    }
    out
}

fn source(path: &str, f: &flow::Function<'_>, text: &[&str], changed: &BTreeSet<usize>) -> Section {
    let flow = f.to_flow();
    let start = flow.start;
    let end = flow.end;
    let source = text[start - 1..end].join("\n");
    Section {
        path: path.into(),
        flow,
        source,
        changed: changed.range(start..=end).copied().collect(),
    }
}

fn group(file: &syn::File) -> BTreeMap<String, Vec<flow::Function<'_>>> {
    let flows = flow::ast_functions(file);
    let mut by_name: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for f in flows {
        by_name.entry(f.name.clone()).or_default().push(f);
    }
    by_name
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextChange {
    SameSyntax,
    Documentation,
}

impl TextChange {
    fn description(self) -> &'static str {
        match self {
            Self::SameSyntax => "Синтаксис Rust совпал, позиции в файле могли измениться",
            Self::Documentation => {
                "Изменение строк документации и комментариев, другой синтаксис Rust совпал"
            }
        }
    }
}

// Strip only line docs recognized by the Rust parser. A line starting with
// "///" inside a raw string may be data, including in a test fixture.
fn without_line_docs(text: &str, file: &syn::File) -> Option<syn::File> {
    use syn::{spanned::Spanned, visit::Visit};
    struct Docs(BTreeSet<usize>);
    impl<'ast> Visit<'ast> for Docs {
        fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
            if attr.path().is_ident("doc") {
                self.0.insert(attr.span().start().line);
            }
        }
    }
    let mut lines = Docs(BTreeSet::new());
    lines.visit_file(file);
    let masked = text
        .split_inclusive('\n')
        .enumerate()
        .map(|(i, line)| {
            if lines.0.contains(&(i + 1)) && line.trim_start().starts_with("//") {
                "\n"
            } else {
                line
            }
        })
        .collect::<String>();
    syn::parse_file(&masked).ok()
}

fn comment_lines(text: &str, changed: &BTreeSet<usize>) -> bool {
    text.lines()
        .enumerate()
        .filter(|(i, _)| changed.contains(&(i + 1)))
        .all(|(_, line)| {
            let line = line.trim();
            line.is_empty() || line.starts_with("//")
        })
}

fn analyze_file(
    change: circuit_patch::ReviewChange,
    old: Option<&str>,
    new: Option<&str>,
    before: &mut Vec<Section>,
    after: &mut Vec<Section>,
    checks: &mut Vec<ScalarCheck>,
    deadline: Option<Instant>,
) -> FileCoverage {
    let mut file = FileCoverage {
        path: change.path,
        status: change.status,
        before_path: change.before_path,
        after_path: change.after_path,
        uncovered_before: vec![],
        uncovered_after: vec![],
        sections: vec![],
        note: None,
        in_full_diff: None,
        discussed: false,
        text_change: None,
    };
    let rust = |p: &Option<String>| p.as_ref().is_none_or(|p| p.ends_with(".rs"));
    if !rust(&file.before_path) || !rust(&file.after_path) {
        file.note = Some("Файл вне анализа Rust".into());
        return file;
    }
    if (file.before_path.is_some() && old.is_none()) || (file.after_path.is_some() && new.is_none())
    {
        file.note = Some("Недоступный, бинарный или нерегулярный файл".into());
        return file;
    }
    let old = old.unwrap_or("");
    let new = new.unwrap_or("");
    let (mut old_lines, mut new_lines) = lines(old, new);
    let parsed_old = syn::parse_file(old);
    let parsed_new = syn::parse_file(new);
    let (old_ast, new_ast) = match (parsed_old, parsed_new) {
        (Ok(a), Ok(b)) => {
            if file.before_path == file.after_path && old != new {
                if a == b {
                    file.text_change = Some(TextChange::SameSyntax);
                } else if comment_lines(old, &old_lines)
                    && comment_lines(new, &new_lines)
                    && let (Some(x), Some(y)) =
                        (without_line_docs(old, &a), without_line_docs(new, &b))
                    && x == y
                {
                    file.text_change = Some(TextChange::Documentation);
                }
            }
            (a, b)
        }
        _ => {
            file.note = Some("Не удалось разобрать Rust; изменения не сопоставлены".into());
            file.uncovered_before = ranges(&old_lines);
            file.uncovered_after = ranges(&new_lines);
            return file;
        }
    };
    let old_flows = group(&old_ast);
    let new_flows = group(&new_ast);
    let (old_text, new_text) = (
        old.lines().collect::<Vec<_>>(),
        new.lines().collect::<Vec<_>>(),
    );
    let mut pairs = vec![];
    let names: BTreeSet<_> = old_flows.keys().chain(new_flows.keys()).collect();
    let mut ambiguous = false;
    for name in names {
        let a = old_flows.get(name).map(Vec::as_slice).unwrap_or_default();
        let b = new_flows.get(name).map(Vec::as_slice).unwrap_or_default();
        let affected = a
            .iter()
            .any(|f| old_lines.range(f.start()..=f.end()).next().is_some())
            || b.iter()
                .any(|f| new_lines.range(f.start()..=f.end()).next().is_some());
        if !affected {
            continue;
        }
        if a.len() > 1 || b.len() > 1 {
            ambiguous = true;
            continue;
        }
        file.sections.push(name.clone());
        if let ([a], [b]) = (a, b) {
            pairs.push((a, b))
        }
        if let (Some(f), Some(path)) = (a.first(), file.before_path.as_ref()) {
            before.push(source(path, f, &old_text, &old_lines));
        }
        if let (Some(f), Some(path)) = (b.first(), file.after_path.as_ref()) {
            after.push(source(path, f, &new_text, &new_lines));
        }
    }
    checks.extend(scalar_checks(&file, old, new, pairs, deadline));
    for (lines, found) in [(&mut old_lines, &old_flows), (&mut new_lines, &new_flows)] {
        for name in &file.sections {
            if let Some(f) = found.get(name).and_then(|v| v.first()) {
                for line in lines
                    .range(f.start()..=f.end())
                    .copied()
                    .collect::<Vec<_>>()
                {
                    lines.remove(&line);
                }
            }
        }
    }
    file.uncovered_before = ranges(&old_lines);
    file.uncovered_after = ranges(&new_lines);
    if ambiguous {
        file.note = Some("Повторяющиеся имена функций не сопоставлены".into());
    }
    file
}

fn signature_blockers(f: &flow::Function<'_>, out: &mut Vec<(&'static str, &'static str)>) {
    let mut add = |issue| {
        if !out.contains(&issue) {
            out.push(issue)
        }
    };
    let sig = f.sig;
    if sig.asyncness.is_some() {
        add(("async", "Асинхронная функция, результат зависит от Future"));
    }
    if f.transformed {
        add(("attribute", "Нужно раскрыть атрибуты компилятором"));
    }
    if !f.guards.is_empty() {
        add(("cfg", "Нужна конфигурация сборки"));
    }
    if sig.unsafety.is_some() || sig.abi.is_some() {
        add(("unsafe_abi", "Функция unsafe или с внешним ABI"));
    }
    let generic = |g: &syn::Generics| !g.params.is_empty() || g.where_clause.is_some();
    if generic(&sig.generics) || f.owner.is_some_and(|i| generic(&i.generics)) {
        add(("generic", "Нужны конкретные параметры типа"));
    }
    if f.owner.is_some_and(|i| i.trait_.is_some()) {
        add(("trait", "Нужно разрешить реализацию типажа"));
    }
    if let Some(r) = sig.receiver()
        && (r.mutability.is_some() || r.reference.is_none() || r.colon_token.is_some())
    {
        add((
            "receiver",
            "Изменяемый, потребляемый или явно типизированный self",
        ));
    }
    let simple = |t: &syn::Type| matches!(t,syn::Type::Path(p) if p.qself.is_none() && p.path.get_ident().is_some_and(|i|crate::predicates::scalar(&i.to_string())));
    match &sig.output {
        syn::ReturnType::Default => add(("unit", "Нет скалярного результата")),
        syn::ReturnType::Type(_, t) if matches!(&**t, syn::Type::Tuple(t) if t.elems.is_empty()) => {
            add(("unit", "Нет скалярного результата"))
        }
        syn::ReturnType::Type(_, t)
            if !simple(t) && !matches!(&**t,syn::Type::Tuple(t) if t.elems.iter().all(&simple)) =>
        {
            add((
                "output",
                "Результат требует модели типа вне поддерживаемых скаляров",
            ))
        }
        _ => {}
    }
    if sig
        .inputs
        .iter()
        .any(|x| matches!(x,syn::FnArg::Typed(t) if !simple(&t.ty)))
    {
        add(("input", "Вход требует модели ссылки или составного типа"));
    }
}

fn exact_model(
    index: &circuit_lift::Index<'_>,
    f: &flow::Function<'_>,
) -> anyhow::Result<circuit_lift::Lifted> {
    let m = index.lift_with_spans(&f.name, false)?;
    anyhow::ensure!(
        m.schema.entry == f.name
            && m.locations.iter().any(|l| l.node == f.name
                && l.function.line <= f.start()
                && l.function.end_line == f.end()),
        "Нет точной привязки к телу функции"
    );
    if let Some(d) = m.diagnostics.first() {
        anyhow::bail!("{} · {}", d.node, d.message)
    }
    for n in &m.schema.nodes {
        let receiver = n.id == f.name
            && m.symbols
                .iter()
                .any(|s| s.id == n.id && s.receiver.is_some());
        anyhow::ensure!(
            n.kind == "pure"
                && n.has_rule()
                && !n.has_effects()
                && (n.note.is_none() || receiver || circuit_lift::has_loop_summary(n))
                && !n.outputs.is_empty()
                && n.callees().iter().all(|id| m.schema.node(id).is_some())
                && m.locations.iter().any(|l| l.node == n.id),
            "{} · отсутствует полная модель чистого вычисления",
            n.id
        );
    }
    Ok(m)
}

// An unrelated glob import can prevent name resolution in the file. A closed
// arithmetic fragment still has a checkable *conditional* interpretation.
fn fragment(
    a: &flow::Function<'_>,
    b: &flow::Function<'_>,
    deadline: Option<Instant>,
) -> Option<FragmentCheck> {
    fn isolated(f: &flow::Function<'_>) -> Option<circuit_model::Schema> {
        if f.sig.receiver().is_some() {
            return None;
        }
        use syn::visit::Visit;
        struct Calls(bool);
        impl<'ast> Visit<'ast> for Calls {
            fn visit_expr_call(&mut self, _: &'ast syn::ExprCall) {
                self.0 = true
            }
            fn visit_expr_method_call(&mut self, _: &'ast syn::ExprMethodCall) {
                self.0 = true
            }
        }
        let (sig, body) = (f.sig, f.body);
        let mut calls = Calls(false);
        calls.visit_block(body);
        if calls.0 {
            return None;
        }
        let unit = quote::quote!(#sig #body).to_string();
        let files = circuit_model::FileMap::from([("src/lib.rs".into(), unit)]);
        let lifted = circuit_lift::Index::new(&files)
            .lift_with_spans(&sig.ident.to_string(), false)
            .ok()?;
        let n = lifted.schema.entry_node()?;
        (lifted.diagnostics.is_empty()
            && n.kind == "pure"
            && n.has_rule()
            && !n.has_effects()
            && n.callees().is_empty()
            && !n.outputs.is_empty()
            && (n.note.is_none() || circuit_lift::has_loop_summary(n)))
        .then_some(lifted.schema)
    }
    let (l, r) = (isolated(a)?, isolated(b)?);
    let result = verify::pair(
        &l,
        &r,
        &l.entry,
        "isolated-scalar",
        verify::options(deadline?.checked_duration_since(Instant::now())?),
    );
    (result.status!=circuit_prove::Status::Open).then(||FragmentCheck{
        status:result.status,
        scope:"Функции изолированы от импортов модуля. Приняты встроенные типы Rust и проверка переполнения. Поведение вызывающего кода не проверено.",
        summarized_loop:l.nodes.iter().chain(&r.nodes).any(circuit_lift::has_loop_summary),
        example:result.example,
        ranges: result.proof.as_ref().filter(|p| p.intervals_complete && l.entry_node().is_some_and(|n|n.inputs.len()==1)).map(|p| p.intervals.clone()).unwrap_or_default(),
        exact:result.proof.and_then(|proof|proof.exact_condition.map(|c|c.predicate)),
    })
}

fn scalar_checks(
    file: &FileCoverage,
    old: &str,
    new: &str,
    pairs: Vec<(&flow::Function<'_>, &flow::Function<'_>)>,
    deadline: Option<Instant>,
) -> Vec<ScalarCheck> {
    use circuit_prove::Status;
    let remaining = || {
        deadline
            .and_then(|d| d.checked_duration_since(Instant::now()))
            .unwrap_or_default()
    };
    let mut checks = Vec::with_capacity(pairs.len());
    let mut candidates = Vec::new();
    for (a, b) in pairs {
        let mut check = ScalarCheck {
            path: file.path.clone(),
            function: b.name.clone(),
            status: Status::Open,
            method: "source-scalar".into(),
            reason: "Бюджет проверки исчерпан".into(),
            blocker: Some("budget"),
            signature_blockers: vec![],
            trace: None,
            fragment: None,
            example: None,
            exact: None,
        };
        if !remaining().is_zero() {
            let mut issues = Vec::new();
            signature_blockers(b, &mut issues);
            signature_blockers(a, &mut issues);
            if let Some(&(code, reason)) = issues.first() {
                check.signature_blockers = issues.into_iter().map(|(key, _)| key).collect();
                check.blocker = Some(code);
                check.reason = reason.into();
                check.trace = Some(crate::trace::review(a, b, deadline));
            } else {
                candidates.push((checks.len(), a, b));
            }
        }
        checks.push(check);
    }
    if candidates.is_empty() || remaining().is_zero() {
        return checks;
    }
    let old_files = circuit_model::FileMap::from([("src/lib.rs".into(), old.into())]);
    let new_files = circuit_model::FileMap::from([("src/lib.rs".into(), new.into())]);
    let old_index = circuit_lift::Index::new(&old_files);
    let new_index = circuit_lift::Index::new(&new_files);
    for (i, a, b) in candidates {
        if remaining().is_zero() {
            break;
        }
        let check = &mut checks[i];
        let models =
            exact_model(&old_index, a).and_then(|l| exact_model(&new_index, b).map(|r| (l, r)));
        let (l, r) = match models {
            Ok(models) => models,
            Err(e) => {
                check.blocker = Some("lowering");
                check.reason = e.to_string();
                if !remaining().is_zero() {
                    check.fragment = fragment(a, b, deadline);
                }
                check.trace = Some(crate::trace::review(a, b, deadline));
                continue;
            }
        };
        let signature = |m: &circuit_lift::Lifted| {
            m.symbols.iter().find(|s| s.id == m.schema.entry).map(|s| {
                (
                    s.owner.clone(),
                    s.receiver.as_ref().map(|r| {
                        r.fields
                            .iter()
                            .map(|x| (x.name.clone(), x.ty.clone()))
                            .collect::<Vec<_>>()
                    }),
                )
            })
        };
        if signature(&l) != signature(&r)
            || a.sig.receiver().is_some() != b.sig.receiver().is_some()
        {
            check.blocker = Some("receiver");
            check.reason =
                "Изменился владелец метода или поля self. Нужна явная привязка входов.".into();
            continue;
        }
        if a.sig.receiver().is_some() {
            check.method = "source-fields".into()
        }
        let result = verify::pair(
            &l.schema,
            &r.schema,
            &b.name,
            &check.method,
            verify::options(remaining()),
        );
        check.status = result.status;
        check.blocker = if result.status == Status::Open {
            Some(if remaining().is_zero() {
                "budget"
            } else {
                "solver"
            })
        } else {
            None
        };
        check.reason=match result.status {
            Status::Proved=>"Извлечённые модели возвращают одинаковые значения и одинаково завершаются паникой при включённом контроле переполнения. Сборка не проверена.".into(),
            Status::Refuted=>"Различие воспроизведено на извлечённых моделях. Сборка не проверена.".into(),
            Status::Open=>result.reason,
        };
        if a.sig.receiver().is_some() {
            check
                .reason
                .push_str(" Поля &self рассматриваются как независимые входы.")
        }
        if check.status == Status::Refuted {
            check.exact = result
                .proof
                .and_then(|p| p.exact_condition.map(|c| c.predicate));
        }
        check.example = result.example;
    }
    checks
}

pub fn read(root: &Path, args: &Args) -> Result<AutoReview> {
    let base = circuit_patch::resolve_revision(root, &args.base)?;
    let head = if args.head == "WORKTREE" {
        "WORKTREE".to_owned()
    } else {
        circuit_patch::resolve_revision(root, &args.head)?
    };
    let since = args
        .since
        .as_deref()
        .map(|s| circuit_patch::resolve_revision(root, s))
        .transpose()?;
    let comparison = since.as_deref().unwrap_or(&base);
    let target = if head == "WORKTREE" {
        None
    } else {
        Some(head.as_str())
    };
    let mut changes = circuit_patch::review_changes(root, comparison, target)?;
    let full_changes = if since.is_some() {
        let mut all = Vec::new();
        for change in circuit_patch::review_changes(root, &base, target)? {
            if change.status.starts_with('R') {
                if let Some(path) = change.before_path {
                    all.push(GitChange {
                        status: "D".into(),
                        path,
                    });
                }
                if let Some(path) = change.after_path {
                    all.push(GitChange {
                        status: "A".into(),
                        path,
                    });
                }
            } else {
                all.push(GitChange {
                    status: change.status,
                    path: change.path,
                });
            }
        }
        Some(all)
    } else {
        None
    };
    let full_paths = full_changes
        .as_ref()
        .map(|all| all.iter().map(|c| c.path.as_str()).collect::<BTreeSet<_>>());
    let rank = |change: &circuit_patch::ReviewChange| {
        let mut paths = change.before_path.iter().chain(&change.after_path);
        let discussed = paths.clone().any(|s| Some(s) == args.review_path.as_ref());
        let in_full = full_paths
            .as_ref()
            .map(|all| paths.any(|p| all.contains(p.as_str())));
        (!discussed, in_full == Some(false))
    };
    changes.sort_by_key(&rank);
    let mut scope = if since.is_some() {
        "Изменения после указанной ревизии".to_owned()
    } else {
        "Изменения между выбранными версиями".to_owned()
    };
    if since.is_some() {
        let ancestry_head = target.unwrap_or("HEAD");
        if !circuit_patch::is_ancestor(root, &base, comparison)?
            || !circuit_patch::is_ancestor(root, comparison, ancestry_head)?
        {
            scope.push_str(". Внимание: история расходится или была переписана, since не лежит между base и HEAD");
        }
    }
    if let Some(note) = &args.scope_note {
        scope.push_str(". ");
        scope.push_str(note);
    }
    if let Some(path) = &args.review_path {
        let changed = changes.iter().any(|c| !rank(c).0);
        scope.push_str(&format!(
            " Файл обсуждения · {path} · {}",
            if changed {
                "есть в сравнении"
            } else {
                "по этому пути изменений не найдено"
            }
        ));
    }
    let remaining = verify::remaining(args.budget);
    let mut before = vec![];
    let mut after = vec![];
    let mut files = vec![];
    let mut checks = vec![];
    let rust_changes: Vec<_> = changes
        .iter()
        .filter(|change| {
            change
                .before_path
                .as_ref()
                .is_none_or(|p| p.ends_with(".rs"))
                && change
                    .after_path
                    .as_ref()
                    .is_none_or(|p| p.ends_with(".rs"))
        })
        .collect();
    let old_paths: Vec<_> = rust_changes
        .iter()
        .filter_map(|c| c.before_path.as_deref())
        .collect();
    let new_paths: Vec<_> = rust_changes
        .iter()
        .filter_map(|c| c.after_path.as_deref())
        .collect();
    let mut old_blobs = circuit_patch::review_blobs(root, comparison, &old_paths)?;
    let mut new_blobs = match target {
        Some(head) => circuit_patch::review_blobs(root, head, &new_paths)?,
        None => BTreeMap::new(),
    };
    for change in changes {
        let is_rust = change
            .before_path
            .as_ref()
            .is_none_or(|p| p.ends_with(".rs"))
            && change
                .after_path
                .as_ref()
                .is_none_or(|p| p.ends_with(".rs"));
        let old = if is_rust {
            change
                .before_path
                .as_deref()
                .and_then(|p| old_blobs.remove(p))
        } else {
            None
        };
        let new = if is_rust {
            match (target, change.after_path.as_deref()) {
                (Some(_), Some(p)) => new_blobs.remove(p),
                (None, Some(p)) => circuit_patch::review_worktree(root, p)?,
                (_, None) => None,
            }
        } else {
            None
        };
        let (unrelated, outside) = rank(&change);
        let stack = old
            .iter()
            .chain(&new)
            .map(|s| circuit_model::stack::source_stack(s))
            .max()
            .unwrap_or_default();
        let mut file = crate::project::with_stack(stack, || {
            analyze_file(
                change,
                old.as_deref(),
                new.as_deref(),
                &mut before,
                &mut after,
                &mut checks,
                Instant::now().checked_add(remaining()),
            )
        })?;
        file.in_full_diff = full_paths.as_ref().map(|_| !outside);
        file.discussed = !unrelated;
        files.push(file);
    }
    let observations = args
        .observations
        .as_deref()
        .map(|p| reading::table(p, Some(comparison), &head))
        .transpose()?;
    let moves = files
        .iter()
        .filter_map(|f| Some((f.before_path.as_deref()?, f.after_path.as_deref()?)))
        .collect();
    let assertions = crate::focus::assertions(&before, &after, &moves);
    let mut shifts = crate::focus::diff(
        &before,
        &after,
        &moves,
        Instant::now().checked_add(remaining()),
    );
    if since.is_some() || args.review_path.is_some() {
        let priority = files
            .iter()
            .map(|f| {
                (
                    f.path.as_str(),
                    (!f.discussed, f.in_full_diff == Some(false)),
                )
            })
            .collect::<BTreeMap<_, _>>();
        shifts.sort_by_key(|s| priority[&*after[s.after.section].path]);
    }
    let replay = args
        .replay_report
        .as_deref()
        .map(|path| {
            replay::load(
                path,
                since.as_deref().unwrap_or(&base),
                &head,
                &before,
                &after,
            )
        })
        .transpose()?;
    Ok(AutoReview {
        replay,
        pr: args.pr.clone(),
        review_event: args.review_event.clone(),
        reading: Reading {
            title: args
                .title
                .clone()
                .unwrap_or_else(|| "Обзор изменений".into()),
            context: args.context.clone(),
            base: Some(base),
            head,
            before,
            after,
            observations,
            shifts,
            assertions,
        },
        files,
        since,
        scope,
        full_changes,
        checks,
    })
}

fn reorderings(out: &mut String, check: &ScalarCheck) {
    if let Some(trace) = &check.trace {
        for pair in &trace.reordered {
            let line = |sites: &[crate::trace::Call; 2]| {
                format!(
                    "{} (L{}) → {} (L{})",
                    sites[0].text, sites[0].line, sites[1].text, sites[1].line
                )
            };
            out.push_str(&format!(
                "  {}#{} · порядок на путях графа\n    До      {}\n    После   {}\n",
                check.path,
                check.function,
                line(&pair.before),
                line(&pair.after)
            ));
        }
    }
}

pub fn text(review: &AutoReview) -> String {
    let r = &review.reading;
    let mut out = format!(
        "{}\n{}\n{} → {}\n",
        r.title,
        review.scope,
        review.since.as_deref().or(r.base.as_deref()).unwrap_or(""),
        r.head
    );
    if let Some(replay) = &review.replay {
        out.push_str(&replay.summary());
    }
    if let Some(context) = &r.context {
        out.push_str(context);
        out.push('\n');
    }
    r.assertions.text(&mut out, &r.before, &r.after, |_| true);
    crate::focus::text(&mut out, &r.shifts, &r.after);
    for file in &review.files {
        out.push_str(&format!("\n{} {}\n", file.status, file.path));
        if file.before_path != file.after_path {
            out.push_str(&format!(
                "  {} → {}\n",
                file.before_path.as_deref().unwrap_or("∅"),
                file.after_path.as_deref().unwrap_or("∅")
            ));
        }
        if let Some(kind) = file.text_change {
            out.push_str(&format!("  {}\n", kind.description()));
        }
        if let Some(note) = &file.note {
            out.push_str(&format!("  ? {note}\n"));
        }
        for (side, ranges) in [
            ("до", &file.uncovered_before),
            ("после", &file.uncovered_after),
        ] {
            if !ranges.is_empty() {
                let spans = ranges
                    .iter()
                    .map(|r| {
                        if r.start == r.end {
                            r.start.to_string()
                        } else {
                            format!("{}–{}", r.start, r.end)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push_str(&format!(
                    "  Вне сопоставленных функций ({side}) · {spans}\n"
                ));
            }
        }
        for name in &file.sections {
            out.push_str(&format!("  {name}\n"));
            for (side, sections) in [("−", &r.before), ("+", &r.after)] {
                let path = if side == "−" {
                    &file.before_path
                } else {
                    &file.after_path
                };
                if let Some(section) = sections
                    .iter()
                    .find(|s| Some(&s.path) == path.as_ref() && s.flow.name == *name)
                {
                    out.push_str(&format!(
                        "    {side} {}:{}–{}\n",
                        section.path, section.flow.start, section.flow.end
                    ));
                    fn steps(
                        items: &[flow::Step],
                        changed: &[usize],
                        out: &mut String,
                        depth: usize,
                    ) {
                        for step in items {
                            if changed.iter().any(|l| (step.start..=step.end).contains(l)) {
                                let indent = "  ".repeat(depth);
                                out.push_str(&format!(
                                    "      {indent}{} {} ({}–{})\n",
                                    step.kind, step.text, step.start, step.end
                                ));
                                steps(&step.children, changed, out, depth + 1);
                            }
                        }
                    }
                    steps(&section.flow.steps, &section.changed, &mut out, 0);
                }
            }
        }
    }
    if !review.checks.is_empty() {
        out.push_str(
            "\nСкалярные модели до и после · значения и факт паники при проверяемом переполнении\n",
        );
        for check in &review.checks {
            out.push_str(&format!(
                "  {}#{} {:?} · {}\n",
                check.path, check.function, check.status, check.reason
            ));
            reorderings(&mut out, check);
            if let Some(f) = &check.fragment {
                out.push_str(&format!(
                    "    Изолированное вычисление · {:?} · {}\n",
                    f.status, f.scope
                ));
            }
            if let Some(t) = &check.trace {
                out.push_str(&format!("    Действия · {:?} · {}\n", t.status, t.reason));
                if let (Some(a), Some(b)) = (&t.before, &t.after) {
                    out.push_str(&format!("      {} → {}\n", a.text, b.text));
                }
            }
        }
    }
    if let Some(t) = &r.observations {
        out.push_str(&format!(
            "\n{} · {}\n{}\n",
            t.origin(),
            t.scope,
            t.columns.join("\t")
        ));
        for row in &t.rows {
            out.push_str(&row.join("\t"));
            out.push('\n');
        }
    }
    out.push_str("\nOPEN · Сопоставление по синтаксису. Вызовы, макросы, конфигурации и внешнее состояние не проверены.\n");
    out
}

pub fn brief(review: &AutoReview) -> String {
    let r = &review.reading;
    let unplaced = review
        .files
        .iter()
        .filter(|f| {
            f.note.is_some() || !f.uncovered_before.is_empty() || !f.uncovered_after.is_empty()
        })
        .count();
    let mut out = format!(
        "{}\n{} · {} → {}\n",
        r.title,
        review.scope,
        review.since.as_deref().or(r.base.as_deref()).unwrap_or(""),
        r.head
    );
    if let Some(replay) = &review.replay {
        out.push_str(&replay.summary());
    }
    if let Some(t) = &review.pr {
        let fragment = review
            .review_event
            .as_deref()
            .map(|id| format!("#{id}"))
            .unwrap_or_default();
        out.push_str(&format!("{t}{fragment}\n"));
    }
    if let Some(t) = &r.context {
        out.push_str(&format!("Контекст автора · {t}\n"));
    }
    out.push_str(&format!(
        "Файлов {} · функций до {} / после {} · файлов с пробелами {}\n",
        review.files.len(),
        r.before.len(),
        r.after.len(),
        unplaced
    ));
    if let Some(all) = &review.full_changes {
        let overlap = review
            .files
            .iter()
            .filter(|f| f.in_full_diff == Some(true))
            .count();
        out.push_str(&format!("Полное сравнение с базой · {} записей Git. Изменения после просмотра · {overlap} в тех же путях, {} за пределами итогового списка.\n",all.len(),review.files.len()-overlap));
    }
    let relevant = review
        .files
        .iter()
        .filter(|f| f.discussed || f.in_full_diff != Some(false))
        .collect::<Vec<_>>();
    let separate = !relevant.is_empty() && relevant.len() < review.files.len();
    let paths = relevant
        .iter()
        .flat_map(|f| f.before_path.iter().chain(&f.after_path))
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let include = |p: &str| !separate || paths.contains(p);
    if separate {
        out.push_str("Ниже только пути итогового сравнения и обсуждения. Остальные доступны в JSON и HTML.\n");
    }
    let listed = review
        .files
        .iter()
        .filter(|f| include(&f.path))
        .collect::<Vec<_>>();
    for f in listed.iter().filter(|f| f.text_change.is_some()).take(4) {
        out.push_str(&format!(
            "  {} · {}\n",
            f.path,
            f.text_change.unwrap().description()
        ));
    }
    let checks = review
        .checks
        .iter()
        .filter(|c| include(&c.path))
        .collect::<Vec<_>>();
    let different: Vec<_> = checks
        .iter()
        .filter(|c| c.status == circuit_prove::Status::Refuted)
        .collect();
    let same = checks
        .iter()
        .filter(|c| c.status == circuit_prove::Status::Proved)
        .count();
    if !checks.is_empty() {
        out.push_str(&format!(
            "Скалярные модели · различаются {} · совпадают {} · открыто {}\n",
            different.len(),
            same,
            checks.len() - same - different.len()
        ));
    }
    let traces = checks
        .iter()
        .filter_map(|c| c.trace.as_ref())
        .collect::<Vec<_>>();
    if !traces.is_empty() {
        let same = traces
            .iter()
            .filter(|t| t.status == circuit_prove::Status::Proved)
            .count();
        let changed = traces
            .iter()
            .filter(|t| t.status == circuit_prove::Status::Refuted)
            .count();
        out.push_str(&format!("Явные действия · различаются {changed} · совпадают {same} · открыто {}. Исходы веток заданы извне.\n",traces.len()-same-changed));
    }
    for c in &checks {
        reorderings(&mut out, c);
        if let Some(f) = &c.fragment
            && let Some(x) = &f.example
        {
            out.push_str(&format!(
                "  Изолированно · {}#{} · {} → {} / {}\n  {}\n",
                c.path,
                c.function,
                serde_json::json!(x.inputs),
                serde_json::json!(x.left.outcome),
                serde_json::json!(x.right.outcome),
                f.scope
            ));
        }
    }
    for check in different.iter().take(5) {
        if let Some(x) = &check.example {
            out.push_str(&format!(
                "  {}#{} · {} → {} / {}\n",
                check.path,
                check.function,
                serde_json::json!(x.inputs),
                serde_json::json!(x.left.outcome),
                serde_json::json!(x.right.outcome)
            ));
        }
        if let Some(exact) = &check.exact {
            out.push_str(&format!(
                "  Точное условие расхождения · {}\n",
                circuit_execute::format_formula(exact)
            ));
        }
    }
    let has_checks = r.assertions.text(&mut out, &r.before, &r.after, include);
    let changes = r
        .shifts
        .iter()
        .filter(|s| include(&r.after[s.after.section].path))
        .collect::<Vec<_>>();
    let changed = !changes.is_empty();
    crate::focus::text(&mut out, changes, &r.after);
    if !changed && !has_checks && different.is_empty() {
        for f in listed.iter().filter(|f| f.text_change.is_none()).take(6) {
            let names = f
                .sections
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!(
                "  {} {} · {}{}\n",
                f.status,
                f.path,
                names,
                f.note.as_deref().unwrap_or_default()
            ));
        }
        if listed.len() > 6 {
            out.push_str(&format!("  Ещё файлов · {}\n", listed.len() - 6));
        }
    }
    if let Some(t) = &r.observations {
        out.push_str(&format!(
            "{} · {}\n{}\n",
            t.origin(),
            t.scope,
            t.columns.join(" / ")
        ));
        for row in t.rows.iter().take(4) {
            out.push_str(&format!("  {}\n", row.join(" / ")));
        }
        if t.rows.len() > 4 {
            out.push_str(&format!("  Ещё строк · {}\n", t.rows.len() - 4));
        }
    }
    out.push_str("Сравниваются модели двух версий. Сборка, эффекты и соответствие спецификации не проверены.\n");
    out
}
