use crate::{
    project::{self, View, Workspace, at},
    verify::{self, Cache, Check, Settings, Verification},
};
use anyhow::{Context, Result};
use circuit_execute::{Outcome, ScenarioRun, scenario_until};
use circuit_model::{FileMap, Node, Scenario, Schema, Value};
use circuit_patch::{GitChange, Plan};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::Path,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScenarioDiff {
    pub name: String,
    pub node: String,
    pub before: ScenarioRun,
    pub after: ScenarioRun,
    pub changed: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transfers: Vec<Transfer>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transfer {
    pub index: usize,
    pub inputs: Vec<Carried>,
    pub new_on_old: Outcome,
    pub old_on_new: Outcome,
    pub cause: Cause,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    Carried,
    Current,
    Both,
    Open,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Carried {
    pub input: String,
    pub output: String,
    pub before: Value,
    pub after: Value,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Delta {
    pub checks: Vec<Check>,
    pub scenarios: Vec<ScenarioDiff>,
    pub warnings: Vec<String>,
}

#[derive(Serialize)]
pub struct Review {
    pub base: String,
    pub head: String,
    pub changes: Vec<GitChange>,
    pub uncovered_files: Vec<String>,
    pub fragments: Vec<crate::coverage::Fragment>,
    pub before: Verification,
    pub after: Verification,
    pub implementation: Delta,
    pub specification: Delta,
    pub diff: String,
    pub previous: Schema,
    pub view: View,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_event: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observations: Option<crate::reading::Table>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope_note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_changes: Option<Vec<GitChange>>,
}

fn bind_scenario(
    view: &Schema,
    actual: &Schema,
    case: &Scenario,
    deadline: Option<Instant>,
) -> ScenarioRun {
    let Some(a) = view.node(&case.node) else {
        return scenario_until(actual, case, deadline);
    };
    let Some(b) = actual.node(a.symbol()).or_else(|| actual.node(&a.id)) else {
        return ScenarioRun {
            name: case.name.clone(),
            runs: vec![],
            error: Some(format!("Не найдена реализация {}", a.symbol())),
        };
    };
    let mut case = case.clone();
    case.node = b.id.clone();
    case.rows = case
        .rows
        .iter()
        .map(|x| verify::positional(a, b, x))
        .collect();
    for (input, output) in std::mem::take(&mut case.feedback) {
        let p = a
            .inputs
            .iter()
            .position(|p| p.id == input)
            .and_then(|i| b.inputs.get(i));
        let q = a
            .outputs
            .iter()
            .position(|p| p.id == output)
            .or_else(|| a.results.iter().position(|p| p.r#ref == output))
            .and_then(|i| b.results.get(i));
        if let (Some(p), Some(q)) = (p, q) {
            case.feedback.insert(p.id.clone(), q.r#ref.clone());
        } else {
            return ScenarioRun {
                name: case.name,
                runs: vec![],
                error: Some(format!("Потеряна обратная связь {input} ← {output}")),
            };
        }
    }
    scenario_until(actual, &case, deadline)
}

// Cross both states with both versions. Only the previous explicit feedback
// changes here. This accounts for the sampled transition, not arbitrary histories.
fn transfer(
    s: &Scenario,
    contract: &Schema,
    versions: [(&Schema, &ScenarioRun); 2],
    i: usize,
    deadline: Option<Instant>,
) -> Option<Transfer> {
    if i == 0 || s.feedback.is_empty() {
        return None;
    }
    let [(old, a), (new, b)] = versions;
    let root = contract.node(&s.node)?;
    let Outcome::Returned { values: old_values } = &a.runs.get(i - 1)?.outcome else {
        return None;
    };
    let Outcome::Returned { values: new_values } = &b.runs.get(i - 1)?.outcome else {
        return None;
    };
    let mut was = s.rows.get(i)?.clone();
    let mut now = was.clone();
    let mut inputs = vec![];
    for (input, output) in &s.feedback {
        let index = root
            .outputs
            .iter()
            .position(|x| &x.id == output)
            .or_else(|| root.results.iter().position(|x| &x.r#ref == output))?;
        let before = old_values.get(index)?;
        let after = new_values.get(index)?;
        was.insert(input.clone(), before.clone());
        now.insert(input.clone(), after.clone());
        if before != after {
            inputs.push(Carried {
                input: input.clone(),
                output: output.clone(),
                before: before.clone(),
                after: after.clone(),
            });
        }
    }
    if inputs.is_empty() {
        return None;
    }
    let replay = |target: &Schema, row| {
        let one = Scenario {
            node: s.node.clone(),
            rows: vec![row],
            ..Default::default()
        };
        bind_scenario(contract, target, &one, deadline)
            .runs
            .pop()
            .map(|r| r.outcome)
    };
    let new_on_old = replay(new, was)?;
    let old_on_new = replay(old, now)?;
    let before = &a.runs[i].outcome;
    let after = &b.runs[i].outcome;
    let cause = match (
        verify::difference(&new_on_old, before),
        verify::difference(&old_on_new, after),
        verify::difference(&old_on_new, before),
        verify::difference(&new_on_old, after),
    ) {
        (None, _, _, _) | (_, None, _, _) | (_, _, None, _) | (_, _, _, None) => Cause::Open,
        (Some(false), Some(false), _, _) => Cause::Carried,
        (_, _, Some(false), Some(false)) => Cause::Current,
        _ => Cause::Both,
    };
    Some(Transfer {
        index: i,
        inputs,
        new_on_old,
        old_on_new,
        cause,
    })
}

pub fn scenarios(before: &Schema, after: &Schema, contract: &Schema) -> Vec<ScenarioDiff> {
    scenarios_until(before, after, contract, None)
}
pub fn scenarios_until(
    before: &Schema,
    after: &Schema,
    contract: &Schema,
    deadline: Option<Instant>,
) -> Vec<ScenarioDiff> {
    contract
        .scenarios
        .iter()
        .map(|s| {
            let a = bind_scenario(contract, before, s, deadline);
            let b = bind_scenario(contract, after, s, deadline);
            let changed: Vec<_> = a
                .runs
                .iter()
                .zip(&b.runs)
                .enumerate()
                .filter_map(|(i, (x, y))| {
                    (verify::difference(&x.outcome, &y.outcome) == Some(true)).then_some(i)
                })
                .collect();
            let transfers = changed
                .iter()
                .filter_map(|&i| transfer(s, contract, [(before, &a), (after, &b)], i, deadline))
                .collect();
            ScenarioDiff {
                name: s.name.clone(),
                node: s.node.clone(),
                before: a,
                after: b,
                changed,
                transfers,
            }
        })
        .collect()
}

fn calculate(
    before: &Schema,
    after: &Schema,
    old: &Schema,
    new: &Schema,
    code: bool,
    budget: Duration,
) -> Delta {
    let start = Instant::now();
    let mut result = Delta::default();
    let all: BTreeSet<_> = old.nodes.iter().chain(&new.nodes).map(|n| &n.id).collect();
    let mut order = all.into_iter().collect::<Vec<_>>();
    let rank = verify::dependency_order(old);
    order.sort_by_cached_key(|id| rank.get(id.as_str()).copied().unwrap_or(usize::MAX));
    for id in order {
        let (Some(a), Some(b)) = (old.node(id), new.node(id)) else {
            result.warnings.push(if old.node(id).is_some() {
                format!("Блок {id} удалён")
            } else {
                format!("Блок {id} добавлен")
            });
            continue;
        };
        let map = |n: &Node| {
            if code {
                n.symbol().to_owned()
            } else {
                n.id.clone()
            }
        };
        let left = at(before, &map(a));
        let right = at(after, &map(b));
        if !code {
            if a.inputs != b.inputs || a.outputs != b.outputs {
                result
                    .warnings
                    .push(format!("Изменён интерфейс или единицы {id}"));
            }
            if a.effects != b.effects {
                result
                    .warnings
                    .push(format!("Изменены наблюдаемые эффекты {id}"));
            }
            if a.has_rule() && !b.has_rule() {
                result.warnings.push(format!("Для {id} удалено правило"));
            }
            if a.implementation != b.implementation {
                result.warnings.push(format!("Изменена привязка {id}"));
            }
        }
        if left.nodes == right.nodes && left.entry == right.entry {
            continue;
        }
        let candidates = verify::call_candidates(&left, &result.checks);
        let mut opt = verify::options(budget.saturating_sub(start.elapsed()));
        opt.candidates = candidates;
        result.checks.push(verify::pair(
            &left,
            &right,
            id,
            if code { "code-diff" } else { "schema-diff" },
            opt,
        ));
    }
    if !code {
        for id in &old.required {
            if !new.required.contains(id) {
                result.warnings.push(format!("Снято требование {id}"));
            }
        }
    }
    result.scenarios = scenarios_until(before, after, new, start.checked_add(budget));
    result
}
pub fn schema_diff(a: &Schema, b: &Schema, budget: Duration) -> Delta {
    calculate(a, b, a, b, false, budget)
}
pub fn code_diff(a: &Workspace, b: &Workspace, budget: Duration) -> Delta {
    let started = Instant::now();
    let mut d = calculate(&a.raw, &b.raw, &a.view.schema, &b.view.schema, true, budget);
    for n in &b.view.schema.nodes {
        if a.view.schema.node(&n.id).is_none() {
            continue;
        }
        let text = |w: &Workspace| {
            let span = &w.view.locations.iter().find(|l| l.node == n.id)?.function;
            w.files
                .get(&span.file)?
                .get(span.start..span.end)
                .map(str::to_owned)
        };
        if text(a) != text(b) && !d.checks.iter().any(|c| c.node == n.id) {
            let left = project::raw_for(a.view.schema.node(&n.id).unwrap(), &a.raw);
            let right = project::raw_for(n, &b.raw);
            d.checks.push(verify::pair(
                &left,
                &right,
                &n.id,
                "code-diff",
                verify::options(budget.saturating_sub(started.elapsed())),
            ));
        }
    }
    d
}

pub fn compare(
    root: &Path,
    base: &str,
    head: &str,
    entry: &str,
    budget: Duration,
) -> Result<Review> {
    compare_with_since(root, base, head, None, entry, budget)
}

pub fn compare_with_since(
    root: &Path,
    base: &str,
    head: &str,
    since: Option<&str>,
    entry: &str,
    budget: Duration,
) -> Result<Review> {
    let remaining = verify::remaining(budget);
    let comparison = since.unwrap_or(base);
    let old = project::git_files(root, comparison)?;
    let (new, changes) = if head == "WORKTREE" || head.is_empty() {
        (
            project::read_files(root)?,
            circuit_patch::working_changes(root, comparison)?,
        )
    } else {
        (
            project::git_files(root, head)?,
            circuit_patch::changed(root, comparison, head)?,
        )
    };
    let mut report = compare_files(
        old,
        new,
        changes,
        CompareScope { base, head, entry },
        remaining(),
        None,
    )?;
    if let Some(since) = since {
        report.since = Some(circuit_patch::resolve_revision(root, since)?);
        report.full_changes = Some(if head == "WORKTREE" {
            circuit_patch::working_changes(root, base)?
        } else {
            circuit_patch::changed(root, base, head)?
        });
    }
    Ok(report)
}

pub struct CompareScope<'a> {
    pub base: &'a str,
    pub head: &'a str,
    pub entry: &'a str,
}

fn verification_settings<'a>(
    remaining: &impl Fn() -> Duration,
    stages: u32,
    mir: Option<&'a circuit_mir::Build>,
) -> Settings<'a> {
    Settings {
        budget: remaining() / stages,
        mir,
        ..Default::default()
    }
}

pub fn compare_files(
    old: FileMap,
    new: FileMap,
    changes: Vec<GitChange>,
    scope: CompareScope<'_>,
    budget: Duration,
    mir: Option<(&circuit_mir::Build, &circuit_mir::Build)>,
) -> Result<Review> {
    let remaining = verify::remaining(budget);
    let diff = Plan::between(&old, &new)?.diff();
    let (b, a) = if let Some((old_build, new_build)) = mir {
        let deadline = Instant::now() + budget;
        let old_schema = verify::lift_mir(&old, old_build, &[scope.entry.to_owned()], deadline)?;
        let new_schema = verify::lift_mir(&new, new_build, &[scope.entry.to_owned()], deadline)?;
        let mut a = Workspace::from(old, Some(old_schema), scope.entry)
            .context("Не удалось прочитать базовую MIR-версию")?;
        let mut b = Workspace::from(new, Some(new_schema), scope.entry)
            .context("Не удалось прочитать новую MIR-версию")?;
        // This mode compares two MIR projections even if the snapshots include circuit.json.
        for workspace in [&mut a, &mut b] {
            workspace.view.stored = false;
            workspace.raw = workspace.view.schema.clone();
        }
        (b, a)
    } else {
        (
            Workspace::new(new, scope.entry).context("Не удалось прочитать новую версию")?,
            Workspace::new(old, scope.entry).context("Не удалось прочитать базовую версию")?,
        )
    };
    let mut before_cache = Cache::default();
    let mut after_cache = Cache::default();
    let before = verify::run(
        &a,
        &verification_settings(&remaining, 4, mir.map(|m| m.0)),
        &mut before_cache,
        |_, _| {},
    );
    let after = verify::run(
        &b,
        &verification_settings(&remaining, 3, mir.map(|m| m.1)),
        &mut after_cache,
        |_, _| {},
    );
    let mut implementation = code_diff(&a, &b, remaining() / 2);
    let specification = schema_diff(&a.view.schema, &b.view.schema, remaining());
    let tracked = |v: &View, path: &str| {
        v.locations.iter().any(|l| l.function.file == path)
            || v.schema
                .nodes
                .iter()
                .any(|n| n.implementation.as_ref().and_then(|i| i.file.as_deref()) == Some(path))
    };
    let uncovered_files = changes
        .iter()
        .filter(|c| {
            c.path != project::MODEL && !tracked(&a.view, &c.path) && !tracked(&b.view, &c.path)
        })
        .map(|c| c.path.clone())
        .collect();
    for c in &before.checks {
        if c.status == circuit_prove::Status::Proved
            && !after
                .checks
                .iter()
                .any(|d| d.node == c.node && d.status == circuit_prove::Status::Proved)
        {
            implementation
                .warnings
                .push(format!("Потеряно подтверждение {}", c.node));
        }
    }
    if mir.is_some() {
        implementation.warnings.push(
            "Обе схемы извлечены из MIR. Сравнения кода и схем используют одни и те же данные. Сохранённые спецификации здесь не проверялись.".into(),
        );
    } else if !a.view.stored || !b.view.stored {
        implementation.warnings.push(
            "Хотя бы одна схема извлечена на лету. Сохранённой спецификации для этой стороны нет."
                .into(),
        );
    }
    let fragments =
        crate::coverage::fragments_until(&a, &b, &changes, Instant::now().checked_add(remaining()));
    Ok(Review {
        base: scope.base.into(),
        head: scope.head.into(),
        changes,
        uncovered_files,
        fragments,
        before,
        after,
        implementation,
        specification,
        diff,
        previous: a.view.schema,
        view: b.view,
        pr: None,
        review_event: None,
        title: None,
        context: None,
        observations: None,
        since: None,
        scope_note: None,
        full_changes: None,
    })
}
