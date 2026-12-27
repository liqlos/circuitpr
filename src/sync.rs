use crate::{
    edits::{Edits, patch_node, same_local},
    generate,
    project::{self, Workspace, at, scalar},
    review::{self, Delta},
    verify::{self, Check, Settings, Verification},
};
use anyhow::{Context, Result, bail, ensure};
use circuit_model::{Expr, Mode, Node, Schema};
use circuit_patch::Plan;
use circuit_prove::Status;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::Duration,
};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, clap::ValueEnum, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FromSide {
    #[default]
    Schema,
    Code,
    Both,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Edit {
    pub schema: Option<Schema>,
    #[serde(skip)]
    pub selected: Option<BTreeSet<String>>,
    #[serde(skip)]
    pub expect: Vec<crate::intent::Expectation>,
    pub from: FromSide,
    /// New Rust function bodies associated with explicitly manual nodes.
    pub manual: BTreeMap<String, String>,
    /// Import a selected manual rule, leaving other manual contracts untouched.
    pub adopt: Vec<String>,
    /// Per-node decisions at divergent three-way merges.
    pub resolve: BTreeMap<String, FromSide>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ambiguity {
    pub node: String,
    pub binding: String,
    pub difference: Check,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preview {
    pub from: FromSide,
    pub revision: String,
    pub schema: Schema,
    pub diff: String,
    pub changed: Vec<String>,
    pub before: Verification,
    pub after: Verification,
    pub impact: Delta,
    pub conflicts: Vec<String>,
    pub warnings: Vec<String>,
    pub ambiguities: Vec<Ambiguity>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<crate::intent::Sample>,
    pub ready: bool,
}

pub struct Proposal {
    pub preview: Preview,
    pub plan: Plan,
    pub view: project::View,
}

fn same(a: Option<&Node>, b: Option<&Node>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => same_local(x, y),
        (None, None) => true,
        _ => false,
    }
}
fn equivalent(a: &Schema, b: &Schema, id: &str, budget: Duration) -> bool {
    verify::pair(
        &at(a, id),
        &at(b, id),
        id,
        "rebind",
        verify::options(budget),
    )
    .status
        == Status::Proved
}
fn adopt(w: &Workspace, n: &mut Node) -> Result<()> {
    let imp = n.implementation.as_ref();
    let source = || {
        imp.and_then(|i| i.file.as_ref())
            .and_then(|f| w.files.get(f))
            .context("Не найден модуль")
    };
    match n.kind.as_str() {
        "trace" => {
            let actual = crate::trace::extract(source()?, n.symbol())?;
            ensure!(
                !actual
                    .states
                    .iter()
                    .any(|s| s.kind == crate::trace::Event::Open),
                "В реализации остались действия без модели"
            );
            n.behavior = Some(serde_json::to_value(actual)?);
        }
        "reduction" => {
            n.behavior = Some(serde_json::to_value(circuit_loops::extract(
                source()?,
                n.symbol().rsplit("::").next().unwrap(),
            )?)?);
        }
        "protocol" => {
            let p: circuit_effects::Protocol =
                serde_json::from_value(n.behavior.clone().context("Нет протокола")?)?;
            n.behavior = Some(serde_json::to_value(circuit_effects::extract_rust(
                source()?,
                &p.initial,
                &p.terminal,
            )?)?);
        }
        "glob" => {
            let mut data = n.behavior.take().unwrap_or_else(|| serde_json::json!({}));
            data["source"] = serde_json::json!(source()?);
            n.behavior = Some(data);
        }
        _ => {
            let code = w.view.code.node(&n.id).context("Код не привязан к узлу")?;
            ensure!(code.has_rule(), "В {} остался непонятный код", n.id);
            n.kind = code.kind.clone();
            n.bindings.clone_from(&code.bindings);
            n.results.clone_from(&code.results);
            let mut inputs = code.inputs.clone();
            for (p, old) in inputs.iter_mut().zip(&n.inputs) {
                if old.ty == p.ty {
                    p.unit.clone_from(&old.unit);
                }
            }
            n.inputs = inputs;
            if n.outputs.len() != code.outputs.len()
                || n.outputs
                    .iter()
                    .zip(&code.outputs)
                    .any(|(p, q)| p.ty != q.ty)
            {
                n.outputs = code.outputs.clone();
            }
            n.decisions.retain(|k, _| {
                w.view
                    .choices
                    .iter()
                    .any(|x| x.node == n.id && x.binding == *k)
            });
        }
    }
    Ok(())
}

fn ambiguities(
    w: &Workspace,
    s: &mut Schema,
    remaining: impl Fn() -> Duration,
) -> Result<Vec<Ambiguity>> {
    let mut list = vec![];
    for ch in &w.view.choices {
        let Some(n) = s.node(&ch.node) else { continue };
        let Some(disk) = w.view.code.node(&ch.node) else {
            continue;
        };
        let rate = |n: &Node| n.binding(&ch.tariff).and_then(|b| b.args.get(2)).cloned();
        if rate(n) == rate(disk) || n.binding(&ch.binding).is_none_or(|b| b.op != "min") {
            continue;
        }
        if let Some(decision) = n.decisions.get(&ch.binding) {
            ensure!(
                matches!(decision.as_str(), "linked" | "independent"),
                "Неверный выбор {decision}"
            );
            if decision == "independent" {
                let n = s.node_mut(&ch.node).unwrap();
                *n.bindings.iter_mut().find(|b| b.id == ch.binding).unwrap() =
                    ch.independent.clone();
            }
            continue;
        }
        let linked = at(s, &ch.node);
        let mut independent = linked.clone();
        *independent
            .node_mut(&ch.node)
            .unwrap()
            .bindings
            .iter_mut()
            .find(|b| b.id == ch.binding)
            .unwrap() = ch.independent.clone();
        let difference = verify::pair(
            &linked,
            &independent,
            &ch.node,
            "alternatives",
            verify::options(remaining()),
        );
        if difference.status != Status::Proved {
            list.push(Ambiguity {
                node: ch.node.clone(),
                binding: ch.binding.clone(),
                difference,
            });
        }
    }
    Ok(list)
}

fn merge_rules(old: &Node, contract: &Node, program: &Node) -> Option<Node> {
    if old.is_manual() || contract.is_manual() || program.kind != "pure" {
        return None;
    }
    for n in [contract, program] {
        let mut check = n.clone();
        check.bindings = old.bindings.clone();
        if !same_local(old, &check)
            || !old
                .bindings
                .iter()
                .map(|b| &b.id)
                .eq(n.bindings.iter().map(|b| &b.id))
        {
            return None;
        }
    }
    let mut next = contract.clone();
    fn reads(args: &[Expr], tainted: &BTreeSet<String>) -> bool {
        args.iter().any(|a| match a {
            Expr::Ref(id) => tainted.contains(id),
            Expr::Op { args, .. } => reads(args, tainted),
            _ => false,
        })
    }
    let (mut from_code, mut from_model) = (BTreeSet::new(), BTreeSet::new());
    for ((prev, model), rust) in old
        .bindings
        .iter()
        .zip(&mut next.bindings)
        .zip(&program.bindings)
    {
        let m = prev != model;
        let r = prev != rust;
        if model != rust
            && (m && r
                || m && reads(&model.args, &from_code)
                || r && reads(&rust.args, &from_model))
        {
            return None;
        }
        if m || reads(&model.args, &from_model) {
            from_model.insert(model.id.clone());
        }
        if r || reads(&rust.args, &from_code) {
            from_code.insert(rust.id.clone());
        }
        if r {
            model.clone_from(rust);
        }
    }
    Some(next)
}

fn relink(
    w: &Workspace,
    base: &Workspace,
    req: &mut Edit,
    notes: &mut Vec<String>,
    remaining: impl Fn() -> Duration,
) -> Result<Option<Workspace>> {
    let mut bound = w.view.schema.clone();
    let mut changed = false;
    let mut occupied: BTreeSet<String> = bound.nodes.iter().map(|n| n.symbol().into()).collect();
    for n in &mut bound.nodes {
        if n.is_manual() || !n.has_rule() || w.view.code.node(&n.id).is_some() {
            continue;
        }
        let Some(prev) = base.view.schema.node(&n.id) else {
            continue;
        };
        let Some(prior) = &prev.implementation else {
            continue;
        };
        if n.implementation != prev.implementation {
            continue;
        }
        let Some(ref mut link) = n.implementation else {
            continue;
        };
        let mut found = Vec::new();
        // A rename keeps the call slot and function signature. Ambiguous moves require a human choice.
        for b in &w.view.code.nodes {
            if occupied.contains(b.symbol())
                || b.kind != "pure"
                || b.implementation.as_ref().and_then(|i| i.file.as_ref()) != prior.file.as_ref()
            {
                continue;
            }
            let retains_call = base.view.code.nodes.iter().any(|caller| {
                let Some(now) = w.view.code.node(&caller.id) else {
                    return false;
                };
                caller.bindings.iter().any(|old| {
                    old.op == format!("call:{}", n.id)
                        && now
                            .binding(&old.id)
                            .is_some_and(|x| x.op == format!("call:{}", b.id))
                })
            });
            if !retains_call || base.view.code.node(&b.id).is_some() {
                continue;
            }
            let a = at(&base.view.schema, &n.id);
            let code = project::raw_for(b, &w.raw);
            if verify::pair(&a, &code, &n.id, "rebind", verify::options(remaining())).status
                == Status::Proved
            {
                found.push(b);
            }
        }
        if let [candidate] = found.as_slice() {
            notes.push(format!(
                "{} · символ {} переименован в {}. Поведение и место вызова сохранены.",
                n.id,
                link.symbol,
                candidate.symbol()
            ));
            link.symbol = candidate.symbol().into();
            occupied.insert(link.symbol.clone());
            if let Some(node) = req.schema.as_mut().and_then(|s| s.node_mut(&n.id))
                && node.implementation == prev.implementation
            {
                node.implementation.clone_from(&n.implementation);
            }
            changed = true;
        }
    }
    if changed {
        Ok(Some(Workspace::from(w.files.clone(), Some(bound), "")?))
    } else {
        Ok(None)
    }
}

pub fn preview(
    input: &Workspace,
    base: Option<&Workspace>,
    original: &Edit,
    budget: Duration,
) -> Result<Proposal> {
    let deadline = std::time::Instant::now().checked_add(budget);
    let remaining = verify::remaining(budget);
    let mut req = original.clone();
    let mut warnings = vec![];
    let remapped = if let Some(base) = base {
        relink(input, base, &mut req, &mut warnings, &remaining)?
    } else {
        None
    };
    let w = remapped.as_ref().unwrap_or(input);
    ensure!(
        req.from != FromSide::Both || base.is_some(),
        "Для трёхсторонней синхронизации нужна общая ревизия --base"
    );
    let mut schema = req.schema.clone().unwrap_or_else(|| w.view.schema.clone());
    ensure!(
        schema.format == 6 && schema.entry_node().is_some(),
        "В схеме нужна точка входа"
    );
    let mut conflicts = vec![];
    let mut cache = verify::Cache::default();
    let opts = |stages| Settings {
        budget: remaining() / stages,
        priority: req
            .selected
            .as_ref()
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default(),
        ..Settings::default()
    };
    let mut sources = BTreeSet::new();
    let mut imports = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for n in &mut schema.nodes {
        ensure!(
            !n.id.is_empty() && ids.insert(n.id.clone()),
            "Идентификатор пуст или повторён {}",
            n.id
        );
        if n.implementation.is_none() {
            n.implementation = w
                .view
                .code
                .node(&n.id)
                .and_then(|x| x.implementation.clone())
                .or_else(|| Some(generate::default_impl(&n.id)));
        }
        if let Some(prior) = w.view.schema.node(&n.id)
            && prior.is_manual()
        {
            ensure!(
                n.is_manual() && n.implementation == prior.implementation,
                "Защищённая привязка {} изменилась",
                n.id
            );
        }
        if req
            .selected
            .as_ref()
            .is_some_and(|ids| !ids.contains(&n.id))
        {
            continue;
        }
        let b_spec = base.and_then(|v| v.view.schema.node(&n.id));
        let b_code = base.and_then(|v| v.view.code.node(&n.id));
        let now = w.view.code.node(&n.id);
        let changed_code = !same(b_code, now);
        let changed_schema = !same(b_spec, Some(n));
        let side = req.resolve.get(&n.id).copied().unwrap_or(req.from);
        let use_code = if req.adopt.contains(&n.id) {
            true
        } else {
            match side {
                FromSide::Code => true,
                FromSide::Schema => false,
                FromSide::Both => match (changed_schema, changed_code) {
                    (false, true) => true,
                    (true, true) => {
                        if same(Some(n), now) {
                            continue;
                        }
                        if let (Some(prev), Some(curr)) = (b_spec, now)
                            && same(b_spec, b_code)
                            && let Some(merged) = merge_rules(prev, n, curr)
                        {
                            warnings.push(format!(
                                "{} · объединены независимые правки схемы и реализации",
                                n.id
                            ));
                            *n = merged;
                        } else if !base.is_some_and(|b| {
                            equivalent(&b.view.code, &w.view.code, &n.id, remaining())
                        }) {
                            conflicts.push(format!("{} · и схема, и реализация изменились относительно базы. Выберите источник для блока.",n.id));
                            continue;
                        }
                        false
                    }
                    (true, false) => false,
                    (false, false) => continue,
                },
            }
        };
        if use_code {
            imports.insert(n.id.clone());
        } else {
            sources.insert(n.id.clone());
        }
    }
    for n in &w.view.schema.nodes {
        if schema.node(&n.id).is_none() {
            warnings.push(format!(
                "Блок {} исключается из схемы. Исходный код сохранится.",
                n.id
            ));
        }
    }
    for id in &imports {
        let n = schema.node(id).unwrap();
        if n.is_manual() && !req.adopt.contains(id) && !n.has_rule() {
            warnings.push(format!("{} остаётся ручным блоком без правила", id));
            continue;
        }
        if scalar(n)
            && n.has_rule()
            && (same(Some(n), w.view.code.node(id))
                || equivalent(&schema, &w.view.code, id, remaining()))
        {
            continue;
        }
        if n.is_manual() && !req.adopt.contains(id) {
            conflicts.push(format!("{id} · сохранённый контракт ручного блока изменится. Сначала примите новое правило явно через «Взять правило из кода» или --adopt {id}."));
            continue;
        }
        let n = schema.node_mut(id).unwrap();
        if let Err(e) = adopt(w, n) {
            conflicts.push(format!("{id} · {e:#}"));
            continue;
        }
        let mut todo: Vec<String> = n.callees().into_iter().map(str::to_owned).collect();
        while let Some(next) = todo.pop() {
            if schema.node(&next).is_some() {
                continue;
            }
            if let Some(extra) = w.view.code.node(&next) {
                todo.extend(extra.callees().into_iter().map(str::to_owned));
                schema.nodes.push(extra.clone());
            }
        }
    }
    let mut choices = ambiguities(w, &mut schema, &remaining)?;
    if let [choice] = choices.as_slice()
        && req.expect.iter().any(|e| e.node == choice.node)
        && let Some(alt) = w
            .view
            .choices
            .iter()
            .find(|a| a.node == choice.node && a.binding == choice.binding)
    {
        use crate::intent::matches_examples;
        let mut separate = schema.clone();
        let n = separate.node_mut(&choice.node).context("Не найден блок")?;
        *n.bindings
            .iter_mut()
            .find(|b| b.id == choice.binding)
            .context("Не найдено правило")? = alt.independent.clone();
        if let (Some(linked), Some(independent)) = (
            matches_examples(&schema, &choice.node, &req.expect, deadline)?,
            matches_examples(&separate, &choice.node, &req.expect, deadline)?,
        ) && linked != independent
        {
            if independent {
                schema = separate;
            }
            let selected = if linked {
                "общие тариф и граница"
            } else {
                "независимая граница"
            };
            warnings.push(format!(
                "{} · по примерам для этой правки выбраны {selected}",
                choice.node
            ));
            choices.clear();
        }
    }
    let projected = Workspace::from(w.files.clone(), Some(schema.clone()), "")?;
    let before = verify::run(
        if req.from == FromSide::Code {
            input
        } else {
            &projected
        },
        &opts(3),
        &mut cache,
        |_, _| {},
    );
    let mut files = w.files.clone();
    let mut edits = Edits::default();
    let mut new_nodes = vec![];
    let mut edited = BTreeSet::new();
    for id in &sources {
        let n = schema.node(id).unwrap();
        let actual = projected.view.code.node(id);
        let implementation = n.implementation.as_ref().unwrap();
        if n.kind == "trace" {
            ensure!(
                n.is_manual() && !req.manual.contains_key(id),
                "Схема действий не заменяет реализацию {id}"
            );
            continue;
        }
        if actual.is_none() && n.kind != "glob" {
            if projected.view.symbols.iter().any(|s| s.id == n.symbol()) {
                conflicts.push(format!(
                    "{id} · функция уже существует, требуется точная привязка"
                ));
                continue;
            }
            let text = if n.is_manual() {
                let body = req
                    .manual
                    .get(id)
                    .with_context(|| format!("Нужно тело ручного блока {id}"))?;
                generate::manual(n, body)?
            } else {
                ensure!(
                    implementation.mode == Mode::Generated,
                    "Для {id} не найдена функция, выберите генерацию явно"
                );
                generate::function(&schema, n)?
            };
            new_nodes.push((n, text));
            edited.insert(id.clone());
            continue;
        }
        if req.manual.contains_key(id) {
            bail!("Существующий ручной блок {id} нельзя перезаписать из схемы");
        }
        if before
            .checks
            .iter()
            .any(|c| c.node == *id && c.status == Status::Proved)
        {
            continue;
        }
        if same(Some(n), actual) {
            continue;
        }
        if n.is_manual() {
            warnings.push(format!(
                "{id} · ручная реализация сохранена, проверьте её контракт"
            ));
            continue;
        }
        if !scalar(n) && w.view.schema.node(id) == Some(n) {
            continue;
        }
        if let Err(e) = patch_node(&projected, &w.view.schema, &schema, n, &mut edits) {
            conflicts.push(format!("{id} · {e:#}"));
            continue;
        }
        edited.insert(id.clone());
    }
    if conflicts.is_empty() {
        edits.apply(&mut files)?;
        if !new_nodes.is_empty() && !files.contains_key("Cargo.toml") {
            for (name, text) in generate::crate_files() {
                files.entry(name).or_insert(text);
            }
        }
        for (n, text) in new_nodes {
            generate::append(&mut files, n, &text)?;
        }
    }
    for (path, source) in &files {
        if path.ends_with(".rs") && w.files.get(path) != Some(source) {
            syn::parse_file(source)
                .with_context(|| format!("Предложение не разбирается как Rust · {path}"))?;
        }
    }
    project::save_schema(&mut files, &schema)?;
    let candidate = Workspace::new(files, "")?;
    for e in &candidate.view.validation {
        if e.node.is_empty()
            || edited.contains(&e.node)
            || w.view.schema.node(&e.node) != schema.node(&e.node)
        {
            conflicts.push(format!("{} · {}", e.node, e.message));
        }
    }
    let after = verify::run(&candidate, &opts(2), &mut cache, |_, _| {});
    for check in &after.checks {
        let Some(node) = schema.node(&check.node) else {
            continue;
        };
        if check.status == Status::Refuted {
            let changed = !same(w.view.schema.node(&check.node), Some(node));
            if node.is_manual() && changed {
                conflicts.push(format!("{} · контракт расходится с ручной реализацией. Исправьте код в редакторе или пересмотрите правило.",check.node));
            } else if changed
                || edited.contains(&check.node)
                || before
                    .checks
                    .iter()
                    .any(|c| c.node == check.node && c.status == Status::Proved)
            {
                conflicts.push(format!(
                    "{} · после предложенной правки остаётся расхождение",
                    check.node
                ));
            } else {
                warnings.push(format!(
                    "{} · прежнее расхождение пока не устранено",
                    check.node
                ));
            }
        }
        if check.status == Status::Open && edited.contains(&check.node) {
            warnings.push(format!(
                "{} · открытая проверка. {}",
                check.node, check.reason
            ));
        }
        if let Some(p) = &check.proof
            && p.safety.right == Status::Refuted
        {
            let example = p
                .safety
                .right_witness
                .as_ref()
                .map(|x| format!(" при {}", crate::intent::row(&schema, node, x)))
                .unwrap_or_default();
            warnings.push(format!(
                "{} · возможна паника в модели Rust{example}",
                node.label.as_ref().unwrap_or(&node.id)
            ));
        }
    }
    for id in &schema.required {
        if schema.node(id).is_none() {
            conflicts.push(format!("Отсутствует обязательное утверждение {id}"));
        }
    }
    let plan = Plan::between(&w.files, &candidate.files)?;
    let mut examples = vec![];
    for x in &req.expect {
        let sample = crate::intent::observe_until(&candidate, x, deadline)?;
        if !sample.matched {
            conflicts.push(crate::intent::describe_example(
                &candidate.view.schema,
                &sample,
            ));
        }
        examples.push(sample);
    }
    let impact = if req.from == FromSide::Code {
        review::schema_diff(&w.view.schema, &candidate.view.schema, remaining())
    } else {
        review::code_diff(input, &candidate, remaining())
    };
    let ready = conflicts.is_empty() && choices.is_empty() && !plan.changes.is_empty();
    let preview = Preview {
        from: req.from,
        revision: w.view.revision.clone(),
        schema,
        changed: plan.changes.iter().map(|p| p.path.clone()).collect(),
        diff: plan.diff(),
        before,
        after,
        conflicts,
        warnings,
        ambiguities: choices,
        impact,
        examples,
        ready,
    };
    Ok(Proposal {
        preview,
        plan,
        view: candidate.view,
    })
}

pub fn apply(root: &Path, plan: &Plan) -> Result<()> {
    ensure!(
        project::read_files(root)? == plan.inputs,
        "Состав или содержимое проекта изменились после просмотра. Обновите предложение."
    );
    for c in &plan.changes {
        ensure!(
            project::relevant(&c.path),
            "Изменение вне проекта {}",
            c.path
        );
    }
    circuit_patch::apply(root, plan)
}
