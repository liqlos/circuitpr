//! Small edits for a coding assistant. All writes still go through sync::preview.
use crate::{
    project::{View, Workspace},
    sync::{Edit, Preview},
    verify::Inputs,
};
use anyhow::{Context, Result, bail, ensure};
use circuit_execute::{Outcome, execute_until, format_formula, infer, parse_formula};
use circuit_model::{Binding, Node, Output, Port, Scenario, Schema, Value as Datum};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    changes: Vec<Change>,
    #[serde(default)]
    question: Option<String>,
    #[serde(default)]
    entry: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    id: String,
    formula: String,
    #[serde(default, rename = "type")]
    ty: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Set {
        node: String,
        binding: String,
        formula: String,
    },
    Create {
        node: String,
        name: Option<String>,
        input: String,
        #[serde(rename = "type")]
        ty: String,
        formula: String,
    },
    Define {
        node: String,
        name: Option<String>,
        inputs: Vec<Port>,
        outputs: Vec<Port>,
        rules: Vec<Rule>,
    },
    Scenario {
        case: Scenario,
    },
}

#[derive(Clone, Debug, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expectation {
    pub node: String,
    pub inputs: Inputs,
    pub outputs: Inputs,
}

#[derive(Clone, Debug, serde::Serialize, Deserialize)]
pub struct Sample {
    pub expected: Expectation,
    pub schema: Outcome,
    pub code: Outcome,
    pub matched: bool,
}

fn output<'a>(n: &'a Node, name: &str) -> Result<&'a Port> {
    n.outputs
        .iter()
        .find(|p| p.id == name)
        .or_else(|| {
            n.results
                .iter()
                .position(|p| p.r#ref == name)
                .and_then(|i| n.outputs.get(i))
        })
        .with_context(|| format!("{} · нет выхода {name}", n.id))
}

fn validate_row(n: &Node, values: &Inputs, carry: Option<&BTreeMap<String, String>>) -> Result<()> {
    for k in values.keys() {
        ensure!(
            n.inputs.iter().any(|p| p.id == *k),
            "{} · нет входа {k}",
            n.id
        );
    }
    for p in &n.inputs {
        if carry.is_some_and(|f| f.contains_key(&p.id)) {
            ensure!(
                !values.contains_key(&p.id),
                "{} · {} уже переносится с прошлого шага",
                n.id,
                p.id
            );
            continue;
        }
        let val = values
            .get(&p.id)
            .with_context(|| format!("{} · пропущен вход {}", n.id, p.id))?;
        ensure!(
            val.ty() == p.ty,
            "{} · {} должен иметь тип {}",
            n.id,
            p.id,
            p.ty
        );
    }
    Ok(())
}

fn validate_case(n: &Node, case: &Scenario) -> Result<()> {
    for (input, from) in &case.feedback {
        let to = n
            .inputs
            .iter()
            .find(|p| p.id == *input)
            .with_context(|| format!("{} · нет входа {input}", n.id))?;
        ensure!(
            to.ty == output(n, from)?.ty,
            "{} · несовместимые типы при переносе {input} ← {from}",
            n.id
        );
    }
    for (i, row) in case.rows.iter().enumerate() {
        validate_row(n, row, (i > 0).then_some(&case.feedback))
            .with_context(|| format!("{} · шаг {}", case.name, i + 1))?;
    }
    Ok(())
}

fn results<'a>(o: &'a Outcome, n: &Node) -> Option<&'a [Datum]> {
    let Outcome::Returned { values } = o else {
        return None;
    };
    let mut vs = values.as_slice();
    if let [Datum::Tuple(xs)] = vs
        && n.outputs.len() > 1
    {
        vs = xs;
    }
    (n.outputs.len() == vs.len() && n.outputs.iter().zip(vs).all(|(p, v)| p.ty == v.ty()))
        .then_some(vs)
}

fn agrees(n: &Node, e: &Expectation, outcome: &Outcome) -> Result<Option<bool>> {
    validate_row(n, &e.inputs, None)?;
    ensure!(
        !e.outputs.is_empty(),
        "{} · нужен хотя бы один ожидаемый выход",
        n.id
    );
    let mut required = BTreeMap::new();
    for (key, val) in &e.outputs {
        let port = output(n, key)?;
        ensure!(
            port.ty == val.ty(),
            "{} · выход {key} должен иметь тип {}",
            n.id,
            port.ty
        );
        ensure!(
            required.insert(&port.id, val).is_none(),
            "{} · выход {key} указан дважды",
            n.id
        );
    }
    Ok(results(outcome, n).map(|vs| {
        n.outputs
            .iter()
            .zip(vs)
            .all(|(p, v)| required.get(&p.id).is_none_or(|expected| v == *expected))
    }))
}

pub(crate) fn matches_examples(
    s: &Schema,
    node: &str,
    examples: &[Expectation],
    deadline: Option<Instant>,
) -> Result<Option<bool>> {
    let n = s.node(node).context("Не найден блок для сравнения")?;
    let mut all = true;
    for e in examples.iter().filter(|e| e.node == node) {
        let run = execute_until(s, node, &e.inputs, &Default::default(), deadline);
        let Some(ok) = agrees(n, e, &run.outcome)? else {
            return Ok(None);
        };
        all &= ok;
    }
    Ok(Some(all))
}

pub fn observe(w: &Workspace, e: &Expectation) -> Result<Sample> {
    observe_until(w, e, None)
}

pub(crate) fn observe_until(
    w: &Workspace,
    e: &Expectation,
    deadline: Option<Instant>,
) -> Result<Sample> {
    let s = &w.view.schema;
    let n = s
        .node(&e.node)
        .with_context(|| format!("Пример · неизвестный блок {}", e.node))?;
    let schema = execute_until(s, &n.id, &e.inputs, &Default::default(), deadline).outcome;
    let symbol = crate::project::normalize_entry(&w.view.project, n.symbol());
    let code = match w.raw.node(symbol) {
        Some(actual)
            if actual.inputs.len() == n.inputs.len()
                && actual
                    .inputs
                    .iter()
                    .zip(&n.inputs)
                    .all(|(a, b)| a.ty == b.ty) =>
        {
            execute_until(
                &w.raw,
                symbol,
                &crate::verify::positional(n, actual, &e.inputs),
                &Default::default(),
                deadline,
            )
            .outcome
        }
        _ => Outcome::Open {
            message: format!("Нет совместимой реализации {symbol}"),
        },
    };
    let matched = agrees(n, e, &schema)? == Some(true) && agrees(n, e, &code)? == Some(true);
    Ok(Sample {
        expected: e.clone(),
        schema,
        code,
        matched,
    })
}

fn type_at(s: &Schema, node: &Node, name: &str) -> Result<String> {
    let mut env = node
        .inputs
        .iter()
        .map(|v| (v.id.clone(), v.ty.clone()))
        .collect::<BTreeMap<_, _>>();
    for b in &node.bindings {
        let ty = infer(&b.expr(), &env, s).map_err(anyhow::Error::msg)?;
        if b.id == name {
            return Ok(ty);
        }
        env.insert(b.id.clone(), ty);
    }
    bail!("Нет правила {}#{name}", node.id)
}

pub fn outline(v: &View) -> Value {
    let blocks: Vec<_> = v
        .schema
        .nodes
        .iter()
        .map(|n| {
            let inputs = n
                .inputs
                .iter()
                .map(|p| (&p.id, &p.ty))
                .collect::<BTreeMap<_, _>>();
            let rules = n
                .bindings
                .iter()
                .map(|b| (&b.id, format_formula(&b.expr())))
                .collect::<BTreeMap<_, _>>();
            json!({"id":n.id,"name":n.label.as_deref().unwrap_or(&n.id),"inputs":inputs,
            "rules":rules,"outputs":n.outputs,"manual":n.is_manual(),"kind":n.kind})
        })
        .collect();
    json!({"revision":v.revision,"entry":v.schema.entry,"blocks":blocks,"terms":v.schema.terms,"scenarios":v.schema.scenarios,"stored":v.stored})
}

fn scalar_type(ty: &str) -> bool {
    matches!(
        ty,
        "bool" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64"
    )
}

fn identifier(id: &str) -> bool {
    syn::parse_str::<syn::Ident>(id).is_ok() && circuit_execute::ident(id) == id
}

fn declare(
    s: &mut Schema,
    node: &str,
    name: &Option<String>,
    inputs: &[Port],
    outputs: &[Port],
) -> Result<()> {
    ensure!(s.node(node).is_none(), "Блок {node} уже есть");
    ensure!(
        !node.is_empty() && !outputs.is_empty(),
        "Нужны имя блока и хотя бы один выход"
    );
    for ports in [inputs, outputs] {
        let mut ids = BTreeSet::new();
        for p in ports {
            ensure!(
                identifier(&p.id) && ids.insert(&p.id),
                "Неверный или повторный порт {} в {node}",
                p.id
            );
            ensure!(scalar_type(&p.ty), "Неподдерживаемый тип {} в {node}", p.ty);
        }
    }
    let mut n: Node = serde_json::from_value(json!({"id":node,"kind":"pure","label":name}))?;
    n.inputs = inputs.to_vec();
    n.outputs = outputs.to_vec();
    n.results = outputs.iter().map(|p| Output::new(&p.id)).collect();
    n.implementation = Some(crate::generate::default_impl(node));
    crate::generate::symbol(&n)?;
    if s.nodes.is_empty() {
        s.entry = node.into();
    }
    s.nodes.push(n);
    Ok(())
}

fn add_rule(s: &mut Schema, node: &str, rule: &Rule) -> Result<()> {
    let n = s.node(node).context("Нет блока")?;
    ensure!(
        identifier(&rule.id)
            && !n.inputs.iter().any(|p| p.id == rule.id)
            && !n.bindings.iter().any(|b| b.id == rule.id),
        "Неверное или повторное правило {node}#{}",
        rule.id
    );
    let declared = n
        .outputs
        .iter()
        .find(|p| p.id == rule.id)
        .map(|p| p.ty.clone());
    if let (Some(a), Some(b)) = (&declared, &rule.ty) {
        ensure!(
            a == b,
            "Тип правила {node}#{} отличается от типа выхода",
            rule.id
        );
    }
    let specified = rule.ty.clone().or(declared);
    let (expr, _ty) = if let Some(ty) = specified {
        let expr = parse_formula(&rule.formula, &ty, s, node, "")
            .with_context(|| format!("Ошибка в {node}#{}", rule.id))?;
        (expr, ty)
    } else {
        let mut types: BTreeSet<String> =
            ["bool", "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64"]
                .into_iter()
                .map(str::to_owned)
                .collect();
        for n in &s.nodes {
            if n.outputs.len() > 1 {
                types.insert(format!(
                    "({})",
                    n.outputs
                        .iter()
                        .map(|p| p.ty.as_str())
                        .collect::<Vec<_>>()
                        .join(",")
                ));
            }
        }
        let mut matches = types
            .iter()
            .filter_map(|ty| {
                parse_formula(&rule.formula, ty, s, node, "")
                    .ok()
                    .map(|e| (e, ty.clone()))
            })
            .collect::<Vec<_>>();
        ensure!(
            matches.len() == 1,
            "Укажите type для {node}#{} или исправьте формулу",
            rule.id
        );
        matches.pop().unwrap()
    };
    s.node_mut(node)
        .unwrap()
        .bindings
        .push(Binding::new(&rule.id, expr));
    Ok(())
}

fn check_calls(
    s: &Schema,
    root: &str,
    active: &mut BTreeSet<String>,
    done: &mut BTreeSet<String>,
) -> Result<()> {
    if done.contains(root) {
        return Ok(());
    }
    ensure!(
        active.insert(root.into()),
        "Рекурсивный вызов {root} требует проверки завершения и инварианта. Для этой схемы такой проверки пока нет."
    );
    let n = s.node(root).with_context(|| format!("Нет блока {root}"))?;
    for callee in n.callees() {
        check_calls(s, callee, active, done)?;
    }
    active.remove(root);
    done.insert(root.into());
    Ok(())
}

pub fn prepare(v: &View, r: Request) -> Result<Edit> {
    if let Some(q) = r.question {
        bail!("Уточнение · {q}");
    }
    if let Some(rev) = r.revision {
        ensure!(
            v.revision == rev,
            "Исходники или схема изменились. Обновите inspect --agent"
        );
    }
    ensure!(!r.changes.is_empty(), "Нет изменений в changes");
    let mut schema = v.schema.clone();
    let mut seen = BTreeSet::new();
    let mut selected = BTreeSet::new();
    let mut cases = BTreeSet::new();
    // Register signatures first, so a caller can precede its callee in the request.
    for change in &r.changes {
        match change {
            Change::Create {
                node,
                name,
                input,
                ty,
                ..
            } => {
                ensure!(input != "result", "Имя входа должно отличаться от result");
                declare(
                    &mut schema,
                    node,
                    name,
                    &[Port::new(input, ty)],
                    [Port::new("result", ty)].as_slice(),
                )?;
            }
            Change::Define {
                node,
                name,
                inputs,
                outputs,
                ..
            } => declare(&mut schema, node, name, inputs, outputs)?,
            _ => {}
        }
    }
    if let Some(entry) = r.entry {
        ensure!(schema.node(&entry).is_some(), "Нет точки входа {entry}");
        schema.entry = entry;
    }
    for change in r.changes {
        match change {
            Change::Set {
                node,
                binding,
                formula,
            } => {
                ensure!(
                    seen.insert((node.clone(), binding.clone())),
                    "Повторная правка правила {node}#{binding}"
                );
                let n = schema
                    .node(&node)
                    .with_context(|| format!("Нет блока {node}"))?;
                ensure!(n.kind == "pure", "Для {node} нужна полная схема");
                let ty = type_at(&schema, n, &binding)?;
                let expr = parse_formula(&formula, &ty, &schema, &node, &binding)
                    .with_context(|| format!("Ошибка в {node}#{binding}"))?;
                let b = schema
                    .node_mut(&node)
                    .unwrap()
                    .bindings
                    .iter_mut()
                    .find(|x| x.id == binding)
                    .unwrap();
                *b = Binding::new(binding, expr);
                selected.insert(node);
            }
            Change::Create {
                node,
                name,
                input,
                ty,
                formula,
            } => {
                let _ = (name, input, ty);
                add_rule(
                    &mut schema,
                    &node,
                    &Rule {
                        id: "result".into(),
                        formula,
                        ty: None,
                    },
                )?;
                selected.insert(node);
            }
            Change::Define {
                node,
                name,
                inputs,
                outputs,
                rules,
            } => {
                let _ = (name, inputs, outputs);
                for rule in rules {
                    add_rule(&mut schema, &node, &rule)?;
                }
                let n = schema.node(&node).unwrap();
                for p in &n.outputs {
                    ensure!(
                        n.bindings.iter().any(|b| b.id == p.id)
                            || n.inputs.iter().any(|i| i.id == p.id && i.ty == p.ty),
                        "Нет правила для выхода {node}#{}",
                        p.id
                    );
                }
                selected.insert(node);
            }
            Change::Scenario { case } => {
                let id = (&case.node, &case.name);
                ensure!(
                    !case.name.is_empty()
                        && !case.rows.is_empty()
                        && cases.insert((case.node.clone(), case.name.clone())),
                    "Нужен уникальный сценарий с входами"
                );
                let node = schema
                    .node(&case.node)
                    .with_context(|| format!("Сначала задайте блок {}", case.node))?;
                validate_case(node, &case)?;
                if let Some(old) = schema
                    .scenarios
                    .iter_mut()
                    .find(|s| (&s.node, &s.name) == id)
                {
                    *old = case;
                } else {
                    schema.scenarios.push(case);
                }
            }
        }
    }
    let mut done = BTreeSet::new();
    for node in &selected {
        check_calls(&schema, node, &mut BTreeSet::new(), &mut done)?;
    }
    Ok(Edit {
        schema: Some(schema),
        selected: Some(selected),
        ..Default::default()
    })
}

fn term(s: &Schema, n: &Node, id: &str) -> String {
    s.terms
        .get(&format!("{}#{id}", n.id))
        .or_else(|| s.terms.get(id))
        .cloned()
        .unwrap_or_else(|| id.to_owned())
}
fn value(v: &Datum) -> String {
    match v {
        Datum::Bool(x) => if *x { "да" } else { "нет" }.into(),
        Datum::Tuple(vs) => format!("({})", vs.iter().map(value).collect::<Vec<_>>().join(", ")),
        _ => v.as_int().unwrap().to_string(),
    }
}
pub(crate) fn row(s: &Schema, n: &Node, x: &Inputs) -> String {
    x.iter()
        .map(|(k, v)| format!("{} = {}", term(s, n, k), value(v)))
        .collect::<Vec<_>>()
        .join(", ")
}
fn outcome(o: &Outcome) -> String {
    match o {
        Outcome::Open { message } => format!("без вывода ({message})"),
        Outcome::Panic { .. } => "паника".into(),
        Outcome::Returned { values } => values.iter().map(value).collect::<Vec<_>>().join(", "),
    }
}
fn difference(s: &Schema, n: &Node, a: &Outcome, b: &Outcome) -> String {
    let (Some(a), Some(b)) = (results(a, n), results(b, n)) else {
        return format!("{} → {}", outcome(a), outcome(b));
    };
    n.outputs
        .iter()
        .zip(a.iter().zip(b))
        .filter(|(_, (x, y))| x != y)
        .map(|(p, (x, y))| format!("{} {} → {}", term(s, n, &p.id), value(x), value(y)))
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn describe_example(s: &Schema, x: &Sample) -> String {
    let e = &x.expected;
    let Some(n) = s.node(&e.node) else {
        return format!("Нет блока {}", e.node);
    };
    let prefix = format!(
        "{} · {} · ожидается {}",
        n.label.as_ref().unwrap_or(&n.id),
        row(s, n, &e.inputs),
        row(s, n, &e.outputs)
    );
    if x.matched {
        return format!("{prefix} · совпало на схеме и модели Rust");
    }
    let named = |o: &Outcome| {
        let Some(vs) = results(o, n) else {
            return outcome(o);
        };
        n.outputs
            .iter()
            .zip(vs)
            .filter(|(p, _)| {
                e.outputs
                    .keys()
                    .any(|k| output(n, k).is_ok_and(|port| port == *p))
            })
            .map(|(p, v)| format!("{} = {}", term(s, n, &p.id), value(v)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "Пример не выполнен · {prefix} · схема дала {} · модель Rust дала {}",
        named(&x.schema),
        named(&x.code)
    )
}

pub fn brief(previous: &Schema, v: &Preview) {
    let s = &v.schema;
    println!(
        "{} · файлы проекта не изменены",
        if v.ready {
            "Предложение готово"
        } else {
            "Нет готового патча"
        }
    );
    for n in &s.nodes {
        for b in &n.bindings {
            let old = previous
                .node(&n.id)
                .and_then(|m| m.bindings.iter().find(|q| q.id == b.id));
            if old == Some(b) {
                continue;
            }
            let from = old
                .map(|q| format!("{} → ", format_formula(&q.expr())))
                .unwrap_or_default();
            println!(
                "{} · {} ({}#{}) · {from}{}",
                n.label.as_ref().unwrap_or(&n.id),
                term(s, n, &b.id),
                n.id,
                b.id,
                format_formula(&b.expr())
            );
        }
    }
    for note in v.conflicts.iter().chain(&v.warnings) {
        println!("  {note}");
    }
    if !v.examples.is_empty() {
        println!(
            "Примеры из запроса · совпало на схеме и модели Rust {} из {}",
            v.examples.iter().filter(|x| x.matched).count(),
            v.examples.len()
        );
    }
    for c in &v.impact.checks {
        if c.opposite.is_some() {
            println!("Решение меняется в обе стороны");
        }
        for ex in c
            .example
            .iter()
            .chain(&c.opposite)
            .filter(|e| e.differs == Some(true))
        {
            if let Some(n) = s.node(&c.node) {
                println!(
                    "{} · {} · {}",
                    n.label.as_ref().unwrap_or(&n.id),
                    row(s, n, &ex.inputs),
                    difference(s, n, &ex.left.outcome, &ex.right.outcome)
                );
            }
        }
        if let Some(p) = &c.proof {
            if let Some(exact) = &p.exact_condition {
                println!("Все различия · {}", format_formula(&exact.predicate));
            } else if p.intervals_complete && !p.regions.is_empty() {
                let regions = p
                    .regions
                    .iter()
                    .map(|r| {
                        r.iter()
                            .map(|(k, v)| {
                                if v.start == v.end {
                                    format!("{k} = {}", v.start)
                                } else {
                                    format!("{k} ∈ [{}…{}]", v.start, v.end)
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" и ")
                    })
                    .collect::<Vec<_>>()
                    .join(" или ");
                println!("Все различия · {regions}");
            }
        }
        if c.status == circuit_prove::Status::Open {
            println!("{} · без вывода · {}", c.node, c.reason);
        }
    }
    for scene in &v.impact.scenarios {
        let Some(n) = s.node(&scene.node) else {
            continue;
        };
        for &index in &scene.changed {
            let mut cause = String::new();
            if let Some(t) = scene.transfers.iter().find(|t| t.index == index) {
                use crate::review::Cause;
                let how = match t.cause {
                    Cause::Carried => "влияет перенос",
                    Cause::Current => "влияет новое правило",
                    Cause::Both => "совместное влияние",
                    Cause::Open => "причина открыта",
                };
                let args = t
                    .inputs
                    .iter()
                    .map(|i| {
                        format!(
                            "{} {} → {}",
                            term(s, n, &i.input),
                            value(&i.before),
                            value(&i.after)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                cause = format!(" · {how} ({args})");
            }
            println!(
                "{} · шаг {} · {}{cause}",
                scene.name,
                index + 1,
                difference(
                    s,
                    n,
                    &scene.before.runs[index].outcome,
                    &scene.after.runs[index].outcome
                )
            );
        }
        if previous.node(&scene.node).is_some()
            && let Some(error) = &scene.before.error
        {
            println!("{} · до · {error}", scene.name);
        }
        if let Some(error) = &scene.after.error {
            println!("{} · после · {error}", scene.name);
        }
    }
    if !v.changed.is_empty() {
        println!("Файлы в предложении · {}", v.changed.join(", "));
    }
    let proved = v
        .after
        .checks
        .iter()
        .filter(|c| c.status == circuit_prove::Status::Proved)
        .count();
    println!(
        "После правки соответствие подтверждено для {proved} из {} блоков в модели.",
        v.after.checks.len()
    );
    for c in &v.after.checks {
        if c.status != circuit_prove::Status::Proved {
            println!("{} · {:?} · {}", c.node, c.status, c.reason);
        }
    }
    for note in &v.impact.warnings {
        println!("  {note}");
    }
    for c in &v.ambiguities {
        println!(
            "Нужен выбор · --choice '{}#{}=linked' или independent",
            c.node, c.binding
        );
    }
}
