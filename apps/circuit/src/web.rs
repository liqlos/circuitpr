use crate::{
    play,
    project::{self, View, Workspace},
    review::{self, Review},
    sync::{self, Edit},
    verify::{self, Check, Settings, Verification},
};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json, Router,
    extract::{Path as Route, Request as HttpRequest, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use circuit_model::{Binding, FileMap, Schema};
use circuit_patch::{GitChange, Plan};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const UI: &str = include_str!(concat!(env!("OUT_DIR"), "/ui.html"));
const DEMOS: &[&str] = &["payouts", "dispatch", "chunks", "masks", "blank"];

pub(crate) fn bundle(data: Value) -> Result<String> {
    ensure!(
        !UI.trim().is_empty(),
        "Соберите интерфейс через npm ci && npm run build в web, затем пересоберите circuit"
    );
    let json = serde_json::to_string(&data)?
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    Ok(UI.replacen(
        "<head>",
        &format!("<head><script id=\"circuit-data\" type=\"application/json\">{json}</script>"),
        1,
    ))
}
pub fn offline(
    view: &View,
    report: &Verification,
    review: Option<&Review>,
    deadline: Option<Instant>,
) -> Result<String> {
    let evaluated;
    let scenes = if let Some(r) = review {
        &r.specification.scenarios
    } else {
        evaluated = review::scenarios_until(&view.schema, &view.schema, &view.schema, deadline);
        &evaluated
    };
    let mut data = json!({"offline":true,"readOnly":true,"view":view,"report":report,"review":review,"formulas":formulas(&view.schema),"scenes":scenes});
    if let Some(d) = data["review"].as_object_mut() {
        d.remove("view");
        d.remove("after");
    }
    bundle(data)
}

fn requested_case(p: &sync::Proposal) -> Option<circuit_model::Scenario> {
    let s = &p.view.schema;
    if s.scenarios
        .iter()
        .any(|case| case.node == s.entry && !case.rows.is_empty())
    {
        return None;
    }
    let rows: Vec<_> = p
        .preview
        .examples
        .iter()
        .filter(|x| x.expected.node == s.entry)
        .map(|x| x.expected.inputs.clone())
        .collect();
    (!rows.is_empty()).then(|| circuit_model::Scenario {
        name: "Примеры из запроса".into(),
        node: s.entry.clone(),
        rows,
        ..Default::default()
    })
}

#[derive(Serialize)]
struct Probe {
    scenario: circuit_model::Scenario,
    after: Vec<circuit_execute::Outcome>,
}

fn probes(before: &Schema, p: &sync::Proposal, deadline: Option<Instant>) -> Vec<Probe> {
    let view = &p.view;
    let contract = &view.schema;
    let mut probes = vec![];
    for c in &p.preview.after.checks {
        if let Some(row) = c
            .proof
            .as_ref()
            .and_then(|proof| proof.safety.right_witness.as_ref())
            && let panic @ circuit_execute::Outcome::Panic { .. } = circuit_execute::execute_until(
                &view.schema,
                &c.node,
                row,
                &Default::default(),
                deadline,
            )
            .outcome
        {
            let name = format!("Паника · {}", c.node);
            if !contract
                .scenarios
                .iter()
                .any(|s| s.name == name && s.node == c.node)
            {
                probes.push(Probe {
                    scenario: circuit_model::Scenario {
                        name,
                        node: c.node.clone(),
                        rows: vec![row.clone()],
                        ..Default::default()
                    },
                    after: vec![panic],
                });
            }
        }
    }
    for c in &p.preview.impact.checks {
        let (Some(a), Some(b)) = (&c.example, &c.opposite) else {
            continue;
        };
        let valid = [a, b].iter().all(|e| {
            [(before, &e.left), (&view.schema, &e.right)]
                .iter()
                .all(|(s, run)| {
                    let value = circuit_execute::execute_until(
                        s,
                        &c.node,
                        &e.inputs,
                        &Default::default(),
                        deadline,
                    );
                    verify::difference(&value.outcome, &run.outcome) == Some(false)
                })
        });
        let name = format!("Решение меняется в обе стороны · {}", c.node);
        if valid
            && !contract
                .scenarios
                .iter()
                .any(|s| s.name == name && s.node == c.node)
        {
            probes.push(Probe {
                scenario: circuit_model::Scenario {
                    name,
                    node: c.node.clone(),
                    rows: vec![a.inputs.clone(), b.inputs.clone()],
                    ..Default::default()
                },
                after: vec![a.right.outcome.clone(), b.right.outcome.clone()],
            });
        }
    }
    probes
}
pub fn proposal(before: &Schema, p: &sync::Proposal, deadline: Option<Instant>) -> Result<String> {
    let view = &p.view;
    let probes = probes(before, p, deadline);
    let request_case = requested_case(p);
    let mut contract = view.schema.clone();
    contract.scenarios.extend(
        request_case
            .iter()
            .chain(probes.iter().map(|p| &p.scenario))
            .cloned(),
    );
    let scenes = review::scenarios_until(before, &view.schema, &contract, deadline);
    bundle(
        json!({"offline":true,"readOnly":true,"draft":true,"probes":probes,"requestCase":request_case,"expected":p.preview.examples,"previous":before,"view":view,"report":p.preview.after,
        "formulas":formulas(&view.schema),"scenes":scenes}),
    )
}

fn example(id: &str) -> Result<FileMap> {
    macro_rules! files{
        ($ex:literal, $($name:literal),+)=>{FileMap::from([$(($name.into(),include_str!(concat!("../../../examples/",$ex,"/",$name)).into())),+])};
    }
    Ok(match id {
        "payouts" => files!(
            "payouts",
            "Cargo.toml",
            "Cargo.lock",
            "src/lib.rs",
            "src/fees.rs",
            "src/limits.rs",
            "src/partner.rs",
            "examples/batch.rs",
            "circuit.json"
        ),
        "dispatch" => files!(
            "dispatch",
            "Cargo.toml",
            "Cargo.lock",
            "src/lib.rs",
            "circuit.json"
        ),
        "chunks" => files!(
            "chunks",
            "Cargo.toml",
            "Cargo.lock",
            "src/lib.rs",
            "circuit.json"
        ),
        "masks" => files!("masks", ".gitignore", "circuit.json"),
        "blank" => FileMap::new(),
        _ => bail!("Неизвестный проект"),
    })
}
fn demo_root(root: &Path, id: &str) -> Result<PathBuf> {
    ensure!(DEMOS.contains(&id), "Неизвестный пример");
    let mut dir = root.to_path_buf();
    for part in [".circuit-cache", "studio", id] {
        dir.push(part);
        if !dir.try_exists()? {
            fs::create_dir(&dir)?;
        }
        ensure!(
            dir.symlink_metadata()?.is_dir(),
            "Для примера нужен локальный каталог"
        );
    }
    if fs::read_dir(&dir)?.next().is_none() {
        let plan = Plan::between(&Default::default(), &example(id)?)?;
        if !plan.changes.is_empty() {
            circuit_patch::apply(&dir, &plan)?;
        }
        fs::write(
            dir.join("README.md"),
            format!(
                "# CircuitPR · {id}\n\nЛокальная рабочая копия для студии. Здесь хранятся применённые изменения. После сохранения нужных результатов в своём проекте эту копию можно архивировать.\n"
            ),
        )?;
    }
    Ok(dir)
}

fn token() -> Result<String> {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
#[derive(Default, Clone, Serialize)]
struct Task {
    id: String,
    current: String,
    checks: Vec<Check>,
    complete: bool,
    report: Option<Verification>,
    error: Option<String>,
    #[serde(skip)]
    cancel: Arc<AtomicBool>,
}

struct Patch {
    offer: String,
    project: String,
    id: String,
    plan: Plan,
}
struct Editor(std::sync::mpsc::Receiver<String>);
impl Editor {
    fn new() -> Self {
        use std::io::BufRead;
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Self(rx)
    }
    fn ready(&self, plan: &Plan) -> Result<()> {
        #[derive(Deserialize)]
        struct Reply {
            id: String,
            blocked: Vec<String>,
        }
        let id = token()?;
        let new_files: Vec<_> = plan
            .changes
            .iter()
            .filter(|c| c.before.is_none())
            .map(|c| &c.path)
            .collect();
        let files: Vec<_> = plan
            .inputs
            .keys()
            .chain(new_files.iter().copied())
            .collect();
        println!(
            "CIRCUIT_CHECK={}",
            json!({"id":id,"files":files,"new_files":new_files})
        );
        std::io::stdout().flush()?;
        let limit = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            let line = self
                .0
                .recv_timeout(limit.saturating_duration_since(std::time::Instant::now()))
                .context("Нет ответа редактора. Изменения не записаны.")?;
            let reply: Reply = serde_json::from_str(&line)?;
            if reply.id != id {
                continue;
            }
            ensure!(
                reply.blocked.is_empty(),
                "Проверьте открытые файлы в редакторе · {}",
                reply.blocked.join(", ")
            );
            return Ok(());
        }
    }
}
#[derive(clap::Args)]
pub struct Ui {
    #[arg(long, default_value = "")]
    entry: String,
    #[arg(long, default_value_t = 0)]
    port: u16,
    /// Время на одну проверку или создание одного предложения.
    #[arg(long,default_value="15s",value_parser=crate::cli::duration)]
    budget: Duration,
    #[arg(long)]
    no_open: bool,
    /// Отдельная рабочая копия примера выплат.
    #[arg(long)]
    demo: bool,
    /// Не разрешать запись в проект через браузер.
    #[arg(long)]
    read_only: bool,
    /// Координировать применение со стандартными потоками расширения VS Code.
    #[arg(long, hide = true, conflicts_with = "demo")]
    editor: bool,
    /// Следить за файлом правок от агента. Формат как у sync --changes.
    #[arg(long, conflicts_with = "demo")]
    changes: Option<PathBuf>,
    /// Примеры для предложений агента и уточнений в редакторе.
    #[arg(long, requires = "changes")]
    expect: Option<PathBuf>,
}

struct Offer {
    id: String,
    changes: String,
    expect: Option<String>,
}

struct Watch {
    changes: PathBuf,
    expect: Option<PathBuf>,
}

impl Watch {
    fn read(&self) -> Result<Offer> {
        let changes = fs::read_to_string(&self.changes)
            .with_context(|| format!("Не удалось прочитать {}", self.changes.display()))?;
        let expect = self
            .expect
            .as_ref()
            .map(|path| {
                fs::read_to_string(path)
                    .with_context(|| format!("Не удалось прочитать {}", path.display()))
            })
            .transpose()?;
        let id = verify::fingerprint(&(&changes, &expect));
        Ok(Offer {
            id,
            changes,
            expect,
        })
    }
}

struct App {
    watch: Option<Watch>,
    budget: Duration,
    editor: Option<Mutex<Editor>>,
    root: PathBuf,
    entry: String,
    origin: String,
    token: String,
    demo: bool,
    read_only: bool,
    job: Mutex<Task>,
    cache: Mutex<verify::Cache>,
    pending: Mutex<Option<Patch>>,
    undo: Mutex<Option<Patch>>,
}

impl App {
    fn offer_id(&self) -> Result<Option<String>> {
        let Some(w) = &self.watch else {
            return Ok(None);
        };
        if !w.changes.try_exists()? {
            return Ok(None);
        }
        Ok(Some(w.read()?.id))
    }
    fn current_offer(&self, id: &str) -> Result<Offer> {
        let current = self
            .watch
            .as_ref()
            .context("Файл предложений не задан")?
            .read()?;
        ensure!(
            current.id == id,
            "Агент обновил предложение. Откройте новую версию."
        );
        Ok(current)
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Request {
    project: String,
    revision: String,
    entry: String,
    schema: Option<Schema>,
    budget_ms: Option<u64>,
    id: String,
    node: String,
    binding: String,
    formula: String,
    expected: String,
    file: String,
    edit: Option<Edit>,
    base: String,
    head: String,
    data: Value,
    priority: Vec<String>,
    substitutions: BTreeMap<String, Vec<circuit_model::Value>>,
}

fn formulas(s: &Schema) -> Value {
    let mut data = json!({});
    for n in &s.nodes {
        let mut env = n
            .inputs
            .iter()
            .map(|p| (p.id.clone(), p.ty.clone()))
            .collect::<BTreeMap<_, _>>();
        let mut items = json!({});
        for b in &n.bindings {
            let e = b.expr();
            let ty = circuit_execute::infer(&e, &env, s).unwrap_or_default();
            if !ty.is_empty() {
                env.insert(b.id.clone(), ty.clone());
            }
            items[&b.id] = json!({"text":circuit_execute::format_formula(&e),"type":ty});
        }
        data[&n.id] = items;
    }
    data
}

fn start_check(
    app: &Arc<App>,
    w: Workspace,
    budget: Duration,
    priority: Vec<String>,
) -> Result<Value> {
    let id = token()?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut job = app.job.lock().unwrap();
        job.cancel.store(true, Ordering::Relaxed);
        *job = Task {
            id: id.clone(),
            cancel: cancel.clone(),
            ..Default::default()
        };
    }
    let state = app.clone();
    let task_id = id.clone();
    std::thread::Builder::new()
        .name("circuit-verify".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let opt = Settings {
                budget,
                cancel,
                priority,
                ..Default::default()
            };
            let mut cache = state.cache.lock().unwrap();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                verify::run(&w, &opt, &mut cache, |node, checks| {
                    let mut job = state.job.lock().unwrap();
                    if job.id == task_id {
                        job.current = node.into();
                        let done = job.checks.len();
                        job.checks.extend_from_slice(&checks[done..]);
                    }
                })
            }));
            let mut job = state.job.lock().unwrap();
            if job.id == task_id {
                job.complete = true;
                job.current.clear();
                job.checks.clear();
                match result {
                    Ok(v) => job.report = Some(v),
                    Err(_) => job.error = Some("Проверка прервана из-за ошибки движка".into()),
                }
            }
        })?;
    Ok(json!({"id":id}))
}

fn handle(app: &Arc<App>, action: &str, mut req: Request) -> Result<Value> {
    let selected = if app.demo {
        if req.project.is_empty() {
            "payouts".into()
        } else {
            req.project
        }
    } else {
        String::new()
    };
    let root = if app.demo {
        demo_root(&app.root, &selected)?
    } else {
        app.root.clone()
    };
    let entry = if req.entry.is_empty() && !app.demo {
        &app.entry
    } else {
        &req.entry
    };
    let budget = req
        .budget_ms
        .map(Duration::from_millis)
        .unwrap_or(app.budget);
    let remaining = verify::remaining(budget);
    match action {
        "poll" | "stop" => {
            let job = app.job.lock().unwrap();
            ensure!(
                job.id == req.id && !job.id.is_empty(),
                "Запущена другая проверка"
            );
            if action == "stop" {
                job.cancel.store(true, Ordering::Relaxed);
            }
            return Ok(json!(*job));
        }
        "payment" => return play::payment(serde_json::from_value(req.data)?),
        "formula" => {
            let s = req.schema.context("Не задана схема")?;
            let expr = circuit_execute::parse_formula(
                &req.formula,
                &req.expected,
                &s,
                &req.node,
                &req.binding,
            )?;
            return Ok(json!(Binding::new(&req.binding, expr)));
        }
        "validate" => {
            let s = req.schema.context("Не задана схема")?;
            let mut errors = circuit_execute::validate(&s);
            errors.retain(|e| s.node(&e.node).is_none_or(project::scalar));
            return Ok(json!({"validation":errors,"formulas":formulas(&s)}));
        }
        "apply" | "undo" => {
            ensure!(!app.read_only, "Режим чтения");
            let current = if action == "apply" {
                &app.pending
            } else {
                &app.undo
            };
            let mut slot = current.lock().unwrap();
            let patch = slot.as_ref().context("Предложение отсутствует")?;
            ensure!(
                patch.id == req.id && patch.project == selected,
                "Этот просмотр устарел"
            );
            if let Some(gate) = &app.editor {
                gate.lock().unwrap().ready(&patch.plan)?;
            }
            if action == "apply" && !patch.offer.is_empty() {
                app.current_offer(&patch.offer)?;
            }
            sync::apply(&root, &patch.plan)?;
            let inverse = patch.plan.inverse();
            *slot = None;
            drop(slot);
            let mut undo = None;
            if action == "apply" {
                let id = token()?;
                *app.undo.lock().unwrap() = Some(Patch {
                    offer: String::new(),
                    project: selected.clone(),
                    id: id.clone(),
                    plan: inverse,
                });
                undo = Some(id);
            }
            return Ok(json!({"undo":undo}));
        }
        _ => (),
    }
    let files = project::read_files(&root)?;
    if action == "revision" {
        return Ok(json!({"revision":project::digest(&files),"offer":app.offer_id()?}));
    }
    if !req.revision.is_empty() {
        ensure!(
            project::digest(&files) == req.revision,
            "Исходники изменились на диске. Обновите проект и повторите действие."
        );
    }
    if action == "source" {
        ensure!(
            req.file.ends_with(".rs") || req.file.ends_with(".gitignore"),
            "Нужен исходный файл"
        );
        return Ok(json!({"text":files.get(&req.file).context("Файл не найден")?}));
    }
    if action == "sheet" {
        let draft = req.schema.context("Нет схемы для запуска")?;
        let case: circuit_model::Scenario = serde_json::from_value(req.data)?;
        let contract = Schema {
            scenarios: vec![case],
            ..draft.clone()
        };
        let model = project::schema_from(&files)?;
        let saved = Workspace::build(files, model, entry, false)?;
        return Ok(serde_json::to_value(
            review::scenarios_until(
                &saved.view.schema,
                &draft,
                &contract,
                std::time::Instant::now().checked_add(remaining()),
            )
            .pop(),
        )?);
    }
    if action == "review" {
        let mut report = if app.demo {
            let before = example(&selected)?;
            let changes = Plan::between(&before, &files)?
                .changes
                .into_iter()
                .map(|c| GitChange {
                    status: if c.before.is_none() {
                        "A"
                    } else if c.after.is_none() {
                        "D"
                    } else {
                        "M"
                    }
                    .to_owned(),
                    path: c.path,
                })
                .collect();
            review::compare_files(
                before,
                files,
                changes,
                review::CompareScope {
                    base: "Исходный пример",
                    head: "Сейчас",
                    entry,
                },
                remaining(),
                None,
            )?
        } else {
            review::compare(
                &root,
                &req.base,
                if req.head.is_empty() {
                    "WORKTREE"
                } else {
                    &req.head
                },
                entry,
                remaining(),
            )?
        };
        circuit_lift::pack_paths(&mut report.view.expressions);
        return Ok(serde_json::to_value(report)?);
    }
    let schema = match req.schema.take() {
        Some(schema) => Some(schema),
        None => project::schema_from(&files)?,
    };
    let navigation = !matches!(action, "verify" | "scenarios" | "run");
    let mut w = Workspace::build(files, schema, entry, navigation)?;
    match action {
        "view" => {
            circuit_lift::pack_paths(&mut w.view.expressions);
            let undo = app
                .undo
                .lock()
                .unwrap()
                .as_ref()
                .filter(|u| u.project == selected)
                .map(|u| u.id.clone());
            Ok(
                json!({"view":w.view,"formulas":formulas(&w.view.schema),"undo":undo,"folder":root.display().to_string(),"offer":app.offer_id()?}),
            )
        }
        "verify" => start_check(app, w, remaining(), req.priority),
        "run" => {
            let node = w.view.schema.node(&req.node).context("Блок не найден")?;
            if project::scalar(node) {
                let inputs = play::inputs(
                    &w.view.schema,
                    &req.node,
                    &serde_json::to_string(&req.data)?,
                )?;
                play::run_until(
                    &w,
                    &req.node,
                    &inputs,
                    req.substitutions,
                    std::time::Instant::now().checked_add(remaining()),
                )
            } else {
                play::specialized(&w, &req.node, &req.data)
            }
        }
        "scenarios" => Ok(json!(review::scenarios_until(
            &w.view.schema,
            &w.raw,
            &w.view.schema,
            std::time::Instant::now().checked_add(remaining())
        ))),
        "preview" | "incoming" => {
            let offer = if action == "incoming" || !req.id.is_empty() {
                Some(app.current_offer(&req.id)?)
            } else {
                None
            };
            let mut edit = if action == "incoming" {
                let text = &offer.as_ref().unwrap().changes;
                crate::intent::prepare(
                    &w.view,
                    project::decode(text).context("Нет корректного JSON с предложением")?,
                )?
            } else {
                req.edit.context("Нет редактируемой схемы")?
            };
            if let Some(offer) = offer {
                if let Some(examples) = offer.expect {
                    edit.expect = project::decode(&examples)
                        .context("Не удалось прочитать примеры из --expect")?;
                    ensure!(
                        !edit.expect.is_empty(),
                        "Укажите хотя бы один пример в --expect"
                    );
                }
                if edit.selected.is_none()
                    && edit.from == sync::FromSide::Schema
                    && let Some(schema) = &edit.schema
                {
                    edit.selected = Some(
                        schema
                            .nodes
                            .iter()
                            .filter(|n| {
                                w.view.schema.node(&n.id) != Some(*n) || edit.adopt.contains(&n.id)
                            })
                            .map(|n| n.id.clone())
                            .collect(),
                    );
                }
            }
            let base = if req.base.is_empty() {
                None
            } else if app.demo {
                Some(Workspace::new(example(&selected)?, entry)?)
            } else {
                Some(Workspace::new(
                    project::git_files(&root, &req.base)?,
                    entry,
                )?)
            };
            let p = sync::preview(&w, base.as_ref(), &edit, remaining())?;
            let id = token()?;
            let probes = if action == "incoming" {
                probes(&w.view.schema, &p, Instant::now().checked_add(remaining()))
            } else {
                vec![]
            };
            let request_case = requested_case(&p);
            let plan = if p.preview.ready && !app.read_only {
                Some(Patch {
                    offer: req.id,
                    project: selected,
                    id: id.clone(),
                    plan: p.plan,
                })
            } else {
                None
            };
            *app.pending.lock().unwrap() = plan;
            Ok(json!({"preview":p.preview,"id":id,"probes":probes,"requestCase":request_case}))
        }
        "import" => {
            let mut import = Workspace::from(w.files, None, &req.node)?;
            circuit_lift::pack_paths(&mut import.view.expressions);
            Ok(json!(import.view))
        }
        _ => bail!("Неизвестная команда"),
    }
}
fn allowed(h: &HeaderMap, app: &App) -> bool {
    h.get(header::HOST).and_then(|v| v.to_str().ok())
        == Some(app.origin.trim_start_matches("http://"))
        && h.get(header::ORIGIN)
            .is_none_or(|v| v == app.origin.as_str())
}

async fn index(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    if !allowed(&headers, &app) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let data = json!({"token":app.token,"demo":app.demo,"entry":app.entry,"readOnly":app.read_only,"offline":false,"budgetMs":verify::time_ms(app.budget)});
    let html = match bundle(data) {
        Ok(h) => h,
        Err(e) => return (StatusCode::SERVICE_UNAVAILABLE, e.to_string()).into_response(),
    };
    ([(header::CACHE_CONTROL,"no-store"),(header::X_FRAME_OPTIONS,"DENY"),(header::REFERRER_POLICY,"no-referrer"),
      (header::CONTENT_SECURITY_POLICY,"default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src 'self'; font-src 'self' data:; img-src 'self' data:; base-uri 'none'; frame-ancestors 'none'; object-src 'none'")],Html(html)).into_response()
}

async fn api(
    State(app): State<Arc<App>>,
    Route(action): Route<String>,
    req: HttpRequest,
) -> Response {
    let headers = req.headers();
    if !allowed(headers, &app)
        || headers
            .get("x-circuit-key")
            .is_none_or(|v| v != app.token.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    // Leave space for the deserialized request, the current model and the candidate.
    let limit = circuit_model::memory::available_memory()
        .map(|bytes| bytes / 4)
        .unwrap_or(usize::MAX);
    let body=match axum::body::to_bytes(req.into_body(),limit).await{
        Ok(bytes)=>bytes,
        Err(_)=>return (StatusCode::PAYLOAD_TOO_LARGE,Json(json!({"error":format!("Память для тела запроса ограничена доступной ОЗУ · {limit} байт")}))).into_response(),
    };
    let res = tokio::task::spawn_blocking(move || {
        let request = project::decode(std::str::from_utf8(&body)?)?;
        handle(&app, &action, request)
    })
    .await;
    match res {
        Ok(Ok(data)) => Json(data).into_response(),
        Ok(Err(e)) => (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":format!("{e:#}")})),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error":"Внутренняя ошибка приложения"})),
        )
            .into_response(),
    }
}

pub fn launch(root: PathBuf, ui: Ui) -> Result<()> {
    let Ui {
        entry,
        port,
        no_open,
        demo,
        read_only,
        editor,
        changes,
        expect,
        budget,
    } = ui;
    let watch = changes.map(|changes| Watch { changes, expect });
    ensure!(
        !UI.trim().is_empty(),
        "Для интерфейса соберите web (npm ci && npm run build), затем пересоберите circuit."
    );
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(6)
        .thread_stack_size(16 * 1024 * 1024)
        .enable_all()
        .build()?
        .block_on(async move {
            let socket = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
            let origin = format!("http://{}", socket.local_addr()?);
            let app = Arc::new(App {
                watch,
                budget,
                root,
                entry,
                origin: origin.clone(),
                token: token()?,
                demo,
                read_only,
                editor: editor.then(|| Mutex::new(Editor::new())),
                job: Mutex::default(),
                cache: Mutex::default(),
                pending: Mutex::default(),
                undo: Mutex::default(),
            });
            let router = Router::new()
                .route("/", get(index))
                .route("/api/{action}", post(api))
                .with_state(app);
            println!("CIRCUIT_URL={origin}/");
            std::io::stdout().flush()?;
            if !no_open && let Err(e) = open::that(format!("{origin}/")) {
                eprintln!("{e}");
            }
            axum::serve(socket, router)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
            Ok(())
        })
}
