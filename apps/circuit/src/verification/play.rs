use crate::{
    project::{self, Workspace, at},
    review,
    verify::{self, Inputs},
};
use anyhow::{Context, Result, bail, ensure};
use circuit_execute::{Options, execute_until};
use circuit_model::{Schema, Value};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

pub fn inputs(s: &Schema, id: &str, text: &str) -> Result<Inputs> {
    let node = s.node(id).context("Узел не найден")?;
    let values: BTreeMap<String, Json> =
        serde_json::from_str(text).context("Ожидается объект JSON с именами входов")?;
    ensure!(
        values.len() == node.inputs.len(),
        "Число входов не соответствует схеме"
    );
    let mut input = Inputs::new();
    for p in &node.inputs {
        let v = values
            .get(&p.id)
            .with_context(|| format!("Отсутствует {}", p.id))?;
        let typed = if v.is_object() {
            serde_json::from_value::<Value>(v.clone())?
        } else if let Some(x) = v.as_bool() {
            Value::Bool(x)
        } else {
            let raw = v
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| v.to_string());
            Value::integer(&p.ty, raw.replace('_', "").parse()?)
                .context("Число за пределами диапазона")?
        };
        ensure!(p.ty == typed.ty(), "Неверный тип {}", p.id);
        input.insert(p.id.clone(), typed);
    }
    Ok(input)
}

pub fn run(
    w: &Workspace,
    id: &str,
    values: &Inputs,
    substitutions: BTreeMap<String, Vec<Value>>,
) -> Result<Json> {
    run_until(w, id, values, substitutions, None)
}

pub fn run_until(
    w: &Workspace,
    id: &str,
    values: &Inputs,
    substitutions: BTreeMap<String, Vec<Value>>,
    deadline: Option<std::time::Instant>,
) -> Result<Json> {
    let s = &w.view.schema;
    let n = s.node(id).context("Не найден узел")?;
    let spec = at(s, id);
    let actual = project::raw_for(n, &w.raw);
    let mut example = verify::replay_until(&spec, &actual, values, deadline);
    if !substitutions.is_empty() {
        example.left = execute_until(
            s,
            id,
            values,
            &Options {
                substitutions,
                ..Default::default()
            },
            deadline,
        );
        example.differs = None;
    }
    Ok(json!(example))
}

pub fn scenarios(w: &Workspace) -> Json {
    json!(review::scenarios(&w.view.schema, &w.raw, &w.view.schema))
}

pub fn payment(options: circuit_effects::PaymentOptions) -> Result<Json> {
    use circuit_effects::{deadlock_free, eventually_terminal, payment, payment_bound};
    let model = payment(options);
    let states = model.states.len();
    Ok(
        json!({"assumptions":options,"states":model.states.len(),"edges":model.edges.len(),
        "one_debit":payment_bound(&model,2,1,states)?,"one_send":payment_bound(&model,1,2,states)?,
        "deadlock":deadlock_free(&model,states)?,"termination":eventually_terminal(&model,states)?}),
    )
}

pub fn specialized(w: &Workspace, id: &str, data: &Json) -> Result<Json> {
    let n = w.view.schema.node(id).context("Не найден узел")?;
    let file = n
        .implementation
        .as_ref()
        .and_then(|i| i.file.as_ref())
        .context("Нужна реализация")?;
    let source = w.files.get(file).context("Нет файла")?;
    match n.kind.as_str() {
        "trace" => {
            let choices: Vec<String> = serde_json::from_value(data.clone())?;
            let spec: crate::trace::Machine =
                serde_json::from_value(n.behavior.clone().context("Нет схемы действий")?)?;
            let actual = crate::trace::extract(source, n.symbol())?;
            Ok(
                json!({"schema":spec.follow(&choices)?,"code":actual.follow(&choices)?,"scope":crate::trace::SCOPE}),
            )
        }
        "reduction" => {
            let items: Vec<u64> = serde_json::from_value(data.clone())?;
            let rule = circuit_loops::from_node(n)?;
            let actual = circuit_loops::extract(source, n.symbol().rsplit("::").next().unwrap())?;
            Ok(json!({"schema":rule.evaluate(&items)?,"code":actual.evaluate(&items)?}))
        }
        "protocol" => {
            let events: Vec<String> = serde_json::from_value(data.clone())?;
            let spec: circuit_effects::Protocol =
                serde_json::from_value(n.behavior.clone().context("Нет протокола")?)?;
            spec.validate()?;
            let actual = circuit_effects::extract_rust(source, &spec.initial, &spec.terminal)?;
            let path = |p: &circuit_effects::Protocol| {
                (0..=events.len())
                    .map(|i| p.replay(&events[..i]))
                    .collect::<Result<Vec<_>>>()
            };
            Ok(json!({"schema":path(&spec)?,"code":path(&actual)?}))
        }
        "glob" => {
            let rules = n.behavior.as_ref().context("Нет правил")?;
            let path = data["path"].as_str().context("Нет пути")?;
            let is_dir = data["directory"].as_bool().unwrap_or(false);
            let parents = rules["parents"].as_bool().unwrap_or(true);
            let spec = rules["source"].as_str().context("Нет списка правил")?;
            Ok(
                json!({"schema":circuit_globs::replay(spec,path,is_dir,parents)?,"code":circuit_globs::replay(source,path,is_dir,parents)?}),
            )
        }
        _ => bail!("Неизвестный специализированный узел"),
    }
}
