use crate::{
    generate, play,
    project::{self, Workspace, at, json_text},
    review,
    sync::{self, Edit, FromSide},
    verify::{self, Check, Settings, Verification},
    web,
};
use anyhow::{Context, Result, bail, ensure};
use circuit_model::{FileMap, Schema};
use circuit_prove::Status;
use clap::{Parser, Subcommand};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Parser)]
#[command(
    name = "circuit",
    version,
    about = "CircuitPR · редактируемая схема и проверка реализации на Rust"
)]
struct Args {
    #[arg(long, short = 'C', global = true, default_value = ".")]
    root: PathBuf,
    #[command(subcommand)]
    op: Cmd,
}
#[derive(Clone, Copy, clap::ValueEnum)]
enum Overflow {
    Profile,
    Checked,
    Wrapping,
}

#[derive(clap::Args)]
struct CargoArgs {
    /// Собрать выбранную библиотеку Cargo.
    #[arg(long)]
    package: Option<String>,
    #[arg(long)]
    release: bool,
    #[arg(long, value_enum, default_value = "profile")]
    overflow: Overflow,
    #[arg(long, value_delimiter = ',')]
    features: Vec<String>,
    #[arg(long)]
    no_default_features: bool,
}
#[derive(clap::Args)]
struct BuildArgs {
    #[command(flatten)]
    cargo: CargoArgs,
    /// Собрать и выполнить КОД ДОВЕРЕННОГО ПРОЕКТА на примерах и различающих входах.
    #[arg(long)]
    native: bool,
}
impl CargoArgs {
    fn config(&self) -> circuit_mir::Configuration {
        circuit_mir::Configuration {
            release: self.release,
            overflow_checks: match self.overflow {
                Overflow::Checked => Some(true),
                Overflow::Wrapping => Some(false),
                Overflow::Profile => None,
            },
            features: self.features.clone(),
            no_default_features: self.no_default_features,
        }
    }
    fn compile(
        &self,
        root: &Path,
        files: &FileMap,
        to: &Path,
        deadline: Instant,
    ) -> Result<circuit_mir::Build> {
        let package = self
            .package
            .clone()
            .or_else(|| project::package(files))
            .context("Укажите пакет Cargo через --package")?;
        let built = circuit_mir::compile_until(root, &package, to, &self.config(), Some(deadline))?;
        ensure!(
            &project::read_files(root)? == files,
            "Файлы изменились во время сборки"
        );
        Ok(built)
    }
    fn compile_in_budget(
        &self,
        root: &Path,
        files: &FileMap,
        to: &Path,
        deadline: Instant,
    ) -> Result<Option<circuit_mir::Build>> {
        if Instant::now() >= deadline {
            return Ok(None);
        }
        match self.compile(root, files, to, deadline) {
            Ok(build) => Ok(Some(build)),
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::TimedOut) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
    fn ensure_default(&self) -> Result<()> {
        ensure!(
            self.package.is_none() && self.config() == Default::default(),
            "Параметры Cargo требуют явного --mir или --native"
        );
        Ok(())
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// Открыть локальную студию. Сервер слушает только 127.0.0.1.
    Ui(web::Ui),
    /// Автоматически прочитать изменения Rust без подготовки схемы.
    Review(crate::auto::Args),
    /// Показать ветвления функций Rust, включая методы, циклы и замыкания.
    Flow(crate::reading::Args),
    /// Извлечь редактируемую схему, не меняя Rust.
    Lift {
        /// Схема явных действий, --entry 'src/lib.rs#Type::method'.
        #[arg(long)]
        trace: bool,
        /// Извлечь правила из MIR доверенной библиотеки. Cargo может запустить build.rs.
        #[arg(long, conflicts_with = "trace", requires = "entry")]
        mir: bool,
        #[command(flatten)]
        build: CargoArgs,
        #[arg(long,default_value="15s",value_parser=duration)]
        budget: Duration,
        #[arg(long)]
        entry: Vec<String>,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Исходники, правила, пробелы в покрытии.
    Inspect {
        #[arg(long, default_value = "")]
        entry: String,
        #[arg(long)]
        json: bool,
        /// Входы, формулы и сценарии без исходников.
        #[arg(long, conflicts_with = "json")]
        agent: bool,
    },
    /// Создать новый проект Rust из схемы.
    Compile {
        #[arg(long)]
        schema: Option<PathBuf>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Сравнить схему и реализацию. По умолчанию отчёт информационный.
    Verify {
        #[arg(long, default_value = "")]
        entry: String,
        #[arg(long,default_value="15s",value_parser=duration)]
        budget: Duration,
        #[arg(long)]
        report: Option<PathBuf>,
        /// Продолжить открытые задачи из локального JSON-отчёта.
        #[arg(long)]
        resume: Option<PathBuf>,
        /// Компиляция доверенного проекта через cargo rustc --locked (может запускать build.rs).
        #[arg(long)]
        mir: bool,
        #[command(flatten)]
        build: BuildArgs,
        #[arg(long)]
        json: bool,
        /// Требовать соответствия всех блоков.
        #[arg(long)]
        strict: bool,
        /// Проверять обязательные утверждения circuit.json.
        #[arg(long)]
        required: bool,
        /// Сохранить одиночный HTML-отчёт для ревью.
        #[arg(long)]
        html: Option<PathBuf>,
    },
    /// Подготовить проверяемый патч или применить сохранённое предложение.
    #[command(after_long_help = r#"Для агента
  Получите блоки, формулы и revision через circuit inspect --agent.
  Передайте revision и changes в JSON через --changes FILE или --changes -.
  Сначала покажите результат --brief или --html. Запись требует отдельного --apply.

Изменение правила
  {"changes":[{"op":"set","node":"fees::quote","binding":"upper","formula":"amount > 5000000"}]}

Новый блок с несколькими входами
  {"changes":[{"op":"define","node":"allows",
    "inputs":[{"id":"need","type":"u32"},{"id":"left","type":"u32"}],
    "outputs":[{"id":"ok","type":"bool"}],
    "rules":[{"id":"ok","formula":"need <= left"}]}]}
  Вызов другого блока в формуле записывается как call("allows", need, left).
  Несколько выходов доступны по номеру, например decision.0 и decision.1.

Сценарий с входами для схемы
  {"changes":[{"op":"scenario","case":{"node":"allows","name":"Граница",
    "rows":[{"need":{"u32":2},"left":{"u32":2}}]}}]}
  Чтобы перенести результат между шагами, задайте в case поле feedback с парами вход → выход.

Независимые примеры для --expect FILE
  [{"node":"allows","inputs":{"need":{"u32":2},"left":{"u32":2}},"outputs":{"ok":{"bool":true}}}]
  Значения i64 и u64 передавайте десятичными строками.
  Если смысла запроса недостаточно, верните {"question":"..."}."#)]
    Sync {
        #[arg(long, default_value = "")]
        entry: String,
        #[arg(long)]
        base: Option<String>,
        #[arg(long, value_enum, default_value = "schema")]
        from: FromSide,
        #[arg(long)]
        schema: Option<PathBuf>,
        /// JSON с изменениями правил, «-» для stdin. Подготовка без записи в проект.
        #[arg(long,conflicts_with_all=["schema","apply","undo","recover","adopt","resolve"])]
        changes: Option<PathBuf>,
        /// Входы и ожидаемые выходы из запроса. Проверить на схеме и на модели Rust.
        #[arg(long,conflicts_with_all=["apply","undo","recover"])]
        expect: Option<PathBuf>,
        /// Коротко показать изменения поведения, примеры и открытые проверки.
        #[arg(long,conflicts_with_all=["json","apply","undo","recover"])]
        brief: bool,
        /// Сохранить интерактивный просмотр готового предложения.
        #[arg(long,conflicts_with_all=["apply","undo","recover"])]
        html: Option<PathBuf>,
        #[arg(long)]
        preview: bool,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long,conflicts_with_all=["preview","out","schema","base","undo","recover"])]
        apply: Option<PathBuf>,
        #[arg(long,conflicts_with_all=["preview","out","schema","base","apply","recover"])]
        undo: Option<PathBuf>,
        #[arg(long,conflicts_with_all=["preview","out","schema","base","undo","apply"])]
        recover: bool,
        /// Подтвердить применение после просмотра в пакетном режиме.
        #[arg(long)]
        yes: bool,
        /// Принять правило для конкретного ручного узла.
        #[arg(long)]
        adopt: Vec<String>,
        /// Выбрать NODE#RULE=linked или NODE#RULE=independent.
        #[arg(long)]
        choice: Vec<String>,
        /// Выбрать NODE=code или NODE=schema в конфликте.
        #[arg(long)]
        resolve: Vec<String>,
        #[arg(long)]
        json: bool,
        #[arg(long,default_value="15s",value_parser=duration)]
        budget: Duration,
    },
    /// Сравнить обе пары схема/код и поведение между версиями Git.
    Diff {
        #[arg(long)]
        base: String,
        #[arg(long, default_value = "WORKTREE")]
        head: String,
        #[arg(long, default_value = "")]
        entry: String,
        #[arg(long,default_value="30s",value_parser=duration)]
        budget: Duration,
        #[arg(long)]
        report: Option<PathBuf>,
        #[arg(long)]
        html: Option<PathBuf>,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        required: bool,
        #[arg(long, value_parser=crate::auto::pr_url)]
        pr: Option<String>,
        #[arg(long, requires="pr", value_parser=crate::auto::review_event)]
        review_event: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        context: Option<String>,
        #[arg(long)]
        scope_note: Option<String>,
        #[arg(long)]
        since: Option<String>,
        #[arg(long)]
        observations: Option<PathBuf>,
        #[arg(long)]
        mir: bool,
        #[arg(long)]
        base_dir: Option<PathBuf>,
        #[arg(long)]
        head_dir: Option<PathBuf>,
        #[command(flatten)]
        build: CargoArgs,
    },
    /// Исполнить одно вычисление или все сохранённые сценарии.
    Run {
        #[arg(long,default_value="15s",value_parser=duration)]
        budget: Duration,
        #[arg(long, default_value = "")]
        entry: String,
        #[arg(long, conflicts_with = "scenario")]
        inputs: Option<String>,
        #[arg(long)]
        scenario: Option<String>,
        #[command(flatten)]
        build: BuildArgs,
    },
    /// Сравнить схему с MIR от конструктора Rust для всех последовательностей выбранных действий.
    /// Собирает доверенную библиотеку Cargo и может запускать build.rs.
    Explore {
        /// Конструктор без параметров, возвращающий Self.
        #[arg(long)]
        from: String,
        /// Блок перехода &mut self. Повторяйте для каждого действия. Пример — 'push={"value":3}'.
        #[arg(long, required = true)]
        step: Vec<String>,
        /// Для сравнения обойти все различные состояния без сокращения ключа через Z3.
        #[arg(long)]
        concrete: bool,
        #[arg(long,default_value="15s",value_parser=duration)]
        budget: Duration,
        #[command(flatten)]
        build: CargoArgs,
    },
    /// Повторить различающий вход из отчёта без запуска решателя.
    Replay {
        #[arg(long,default_value="15s",value_parser=duration)]
        budget: Duration,
        #[arg(long)]
        report: PathBuf,
        #[arg(long)]
        case: String,
        /// Выполнить нативный вызов из доверенного проекта в зафиксированной конфигурации.
        #[arg(long)]
        native: bool,
    },
    /// Экспортировать harness Kani для двух извлечённых моделей.
    ExportKani {
        #[arg(long, default_value = "")]
        entry: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Сравнить две системы правил .gitignore и воспроизвести свидетель.
    Globs {
        before: PathBuf,
        after: PathBuf,
        #[arg(long)]
        without_parents: bool,
        #[arg(long)]
        states: Option<usize>,
        #[arg(long,default_value="5s",value_parser=duration)]
        budget: Duration,
    },
    /// Проверить упрощённые модели globset и запустить нативную библиотеку на путях.
    Strategies {
        rules: PathBuf,
        paths: PathBuf,
        #[arg(long,default_value="30s",value_parser=duration)]
        budget: Duration,
    },
    /// Гонка двух воркеров с явными предположениями о провайдере.
    Payment {
        #[arg(long)]
        separate_keys: bool,
        #[arg(long)]
        expire: bool,
        #[arg(long)]
        lose_response: bool,
    },
}

pub(crate) fn duration(input: &str) -> std::result::Result<Duration, String> {
    for (unit, factor) in [
        ("ms", 1),
        ("s", 1000),
        ("m", 60000),
        ("h", 3600000),
        ("", 1000),
    ] {
        if let Some(n) = input.strip_suffix(unit)
            && let Ok(n) = n.parse::<u64>()
            && let Some(ms) = n.checked_mul(factor)
            && std::time::Instant::now()
                .checked_add(Duration::from_millis(ms))
                .is_some()
        {
            return Ok(Duration::from_millis(ms));
        }
    }
    Err("Ожидается неотрицательная длительность, например 500ms, 10s, 3m".into())
}
fn read<T: DeserializeOwned>(p: &Path) -> Result<T> {
    project::decode(&fs::read_to_string(p).with_context(|| format!("Чтение {}", p.display()))?)
        .context("Ошибка формата JSON")
}
fn create(p: &Path, text: &str) -> Result<()> {
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(p)
        .with_context(|| format!("Для вывода нужен новый файл {}", p.display()))?;
    f.write_all(text.as_bytes())?;
    Ok(())
}
fn export(out: &Path, files: &FileMap) -> Result<()> {
    if out.exists() {
        ensure!(
            out.is_dir() && fs::read_dir(out)?.next().is_none(),
            "Требуется пустой каталог {}",
            out.display()
        );
    }
    fs::create_dir_all(out)?;
    circuit_patch::apply(out, &circuit_patch::Plan::between(&FileMap::new(), files)?)?;
    println!("{} · {} файлов", out.display(), files.len());
    Ok(())
}
fn print_json<T: Serialize>(v: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}
fn summary(checks: &[Check]) {
    for c in checks {
        let label = match c.status {
            Status::Proved => "PROVED",
            Status::Refuted => "REFUTED",
            Status::Open => "OPEN",
        };
        println!(
            "  {label:<8} {:<26}  {}  {} мс{}",
            c.node,
            c.reason,
            c.elapsed_ms,
            if c.reused {
                " · повторно использовано"
            } else {
                ""
            }
        );
        for o in &c.observables {
            let status = match o.status {
                Status::Proved => "совпадает на всех входах",
                Status::Refuted => "есть расхождение",
                Status::Open => "не проверено",
            };
            println!("           {} · {status}", o.name);
        }
        if let Some(ref p) = c.proof {
            if let Some(ref e) = c.example {
                println!(
                    "           {}  →  {}  /  {}",
                    serde_json::to_string(&e.inputs).unwrap(),
                    serde_json::to_string(&e.left.outcome).unwrap(),
                    serde_json::to_string(&e.right.outcome).unwrap()
                );
            }
            let label = if p.intervals_complete || p.exact_condition.is_some() {
                "Все отличия"
            } else {
                "Подтверждённая часть"
            };
            let range = |i: &circuit_prove::Interval| {
                if i.start == i.end {
                    i.start.to_string()
                } else {
                    format!("{}…{}", i.start, i.end)
                }
            };
            if let Some(condition) = &p.exact_condition {
                println!(
                    "           {label} {}",
                    circuit_execute::format_formula(&condition.predicate)
                );
            } else if !p.regions.is_empty() {
                println!(
                    "           {label} {}",
                    p.regions
                        .iter()
                        .map(|b| b
                            .iter()
                            .map(|(name, i)| format!("{name} = {}", range(i)))
                            .collect::<Vec<_>>()
                            .join(", "))
                        .collect::<Vec<_>>()
                        .join(" или ")
                );
            } else if !p.intervals.is_empty() {
                println!(
                    "           {label} {}",
                    p.intervals.iter().map(range).collect::<Vec<_>>().join(", ")
                );
            }
            for (side, status, x) in [
                ("схема", p.safety.left, &p.safety.left_witness),
                ("код", p.safety.right, &p.safety.right_witness),
            ] {
                if status == Status::Refuted {
                    println!(
                        "           Возможна паника ({side}) {}",
                        serde_json::to_string(x).unwrap()
                    );
                }
            }
        }
        if let Some(ref e) = c.evidence
            && c.status == Status::Refuted
        {
            println!(
                "           {}",
                e.get("witness").or_else(|| e.get("trace")).unwrap_or(e)
            );
        }
        if let Some(ref native) = c.native {
            println!(
                "           Скомпилированный Rust · {} вызовов · {} различий",
                native.observations.len(),
                native
                    .observations
                    .iter()
                    .filter(|x| x.differs == Some(true))
                    .count()
            );
        }
        if let Some(ref err) = c.native_error {
            println!("           Нативный прогон открыт · {err}");
        }
    }
}
fn describe(v: &Verification) {
    println!(
        "{} · {} · {} · {} мс",
        v.project,
        v.entry,
        &v.revision[..10],
        v.elapsed_ms
    );
    if !v.stored {
        println!("  Схема извлечена из этой же реализации. Отдельная спецификация отсутствует.");
    }
    println!("  {}", v.scope);
    summary(&v.checks);
    println!("  Вне схемы {} функций", v.uncovered.len());
    if !v.required.is_empty() {
        println!(
            "  Обязательные проверки {} · {}",
            v.required.join(", "),
            if v.required_met() {
                "подтверждены"
            } else {
                "не закрыты"
            }
        );
    }
}
fn gate(v: &Verification, strict: bool, required: bool) -> u8 {
    if !strict && !required {
        return 0;
    }
    let active = |id: &str| strict || v.required.iter().any(|s| s == id);
    if v.checks
        .iter()
        .any(|c| active(&c.node) && c.status == Status::Refuted)
    {
        return 1;
    }
    if !v.stored
        || v.checks.is_empty()
        || required && (v.required.is_empty() || !v.required_met())
        || v.checks
            .iter()
            .any(|c| active(&c.node) && (c.status == Status::Open || c.native_error.is_some()))
    {
        return 3;
    }
    0
}

fn execute_patch(root: &Path, path: &Path, undo: bool, yes: bool) -> Result<()> {
    let mut plan: circuit_patch::Plan = read(path)?;
    if undo {
        plan = plan.inverse();
    }
    ensure!(!plan.changes.is_empty(), "Пустой патч");
    plan.check(root)?;
    print!("{}", plan.diff());
    if !yes {
        print!("Применить эти изменения? [y/N] ");
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        ensure!(
            matches!(answer.trim(), "y" | "Y" | "yes" | "да"),
            "Отменено"
        );
    }
    sync::apply(root, &plan)?;
    println!("Готово · {} файлов", plan.changes.len());
    Ok(())
}

pub fn run() -> Result<u8> {
    let args = Args::parse();
    let root = fs::canonicalize(&args.root).context("Каталог проекта не найден")?;
    match args.op {
        Cmd::Ui(ui) => web::launch(root, ui)?,
        Cmd::Review(a) => {
            let r = crate::auto::read(&root, &a)?;
            if let Some(html) = a.html {
                create(
                    &html,
                    &web::bundle(serde_json::json!({"offline":true,"readOnly":true,"reading":r}))?,
                )?;
            }
            if a.json {
                print_json(&r)?;
            } else if a.brief {
                print!("{}", crate::auto::brief(&r));
            } else {
                print!("{}", crate::auto::text(&r));
            }
        }
        Cmd::Flow(a) => {
            let r = crate::reading::read(&root, &a)?;
            if let Some(html) = a.html {
                create(
                    &html,
                    &web::bundle(serde_json::json!({"offline":true,"readOnly":true,"reading":r}))?,
                )?;
            }
            if a.json {
                print_json(&r)?;
            } else {
                print!("{}", crate::reading::text(&r));
            }
        }
        Cmd::Lift {
            entry,
            out,
            trace,
            mir,
            build,
            budget,
        } => {
            let deadline = Instant::now() + budget;
            if !mir {
                build.ensure_default()?;
            }
            let files = project::read_files(&root)?;
            let schema = if mir {
                let scratch = tempfile::tempdir()?;
                let compiled = build.compile(&root, &files, scratch.path(), deadline)?;
                verify::lift_mir(&files, &compiled, &entry, deadline)?
            } else if trace {
                crate::trace::lift(&files, &entry)?
            } else {
                let mut schema = Workspace::from(
                    files.clone(),
                    None,
                    entry.first().map_or("", String::as_str),
                )?
                .view
                .code;
                for id in entry.iter().skip(1) {
                    let extra = Workspace::from(files.clone(), None, id)?.view.code;
                    for n in extra.nodes {
                        if schema.node(&n.id).is_none() {
                            schema.nodes.push(n);
                        }
                    }
                }
                schema
            };
            ensure!(!schema.nodes.is_empty(), "Не найдены функции Rust");
            let json = json_text(&schema)?;
            if let Some(out) = out {
                create(&out, &json)?;
            } else {
                print!("{json}");
            }
        }
        Cmd::Inspect { entry, json, agent } => {
            let w = if json {
                Workspace::open(&root, &entry)?
            } else {
                Workspace::analyze(&root, &entry)?
            };
            if agent {
                print_json(&crate::intent::outline(&w.view))?;
            } else if json {
                print_json(&w.view)?;
            } else {
                println!(
                    "{}  ·  {}  ·  {}",
                    w.view.project,
                    w.view.schema.entry,
                    &w.view.revision[..10]
                );
                for n in &w.view.schema.nodes {
                    println!(
                        "{:24} {:10}  {} правил  {}",
                        n.id,
                        n.kind,
                        n.bindings.len(),
                        n.callees().join(", ")
                    );
                }
                for d in &w.view.diagnostics {
                    println!("  ? {}:{}  {}", d.span.file, d.span.line, d.message);
                }
                println!("Вне схемы {} символов", w.view.uncovered.len());
            }
        }
        Cmd::Compile { schema, out } => {
            let s: Schema = read(&schema.unwrap_or_else(|| root.join(project::MODEL)))?;
            export(
                &out,
                &generate::standalone(&s, &project::read_files(&root)?)?,
            )?;
        }
        Cmd::Run {
            entry,
            inputs,
            scenario,
            build,
            budget,
        } => {
            let deadline = Instant::now() + budget;
            let w = Workspace::analyze(&root, &entry)?;
            let n = if entry.is_empty() {
                w.view.schema.entry_node()
            } else {
                w.view.schema.node(&entry).or_else(|| {
                    w.view
                        .schema
                        .nodes
                        .iter()
                        .find(|n| format!("{}::{}", w.view.project, n.id) == entry)
                })
            }
            .context("Нет точки входа")?;
            if build.native {
                let scratch = tempfile::tempdir()?;
                let b = build
                    .cargo
                    .compile(&root, &w.files, scratch.path(), deadline)?;
                let mut results = std::collections::BTreeMap::new();
                if let Some(text) = inputs {
                    let params = play::inputs(&w.view.schema, &n.id, &text)?;
                    results.insert(
                        n.id.clone(),
                        crate::native::check_until(
                            &root,
                            &w,
                            &b,
                            &n.id,
                            None,
                            Some(&params),
                            deadline,
                        )?,
                    );
                } else {
                    let filter = if entry.is_empty() {
                        None
                    } else {
                        Some(n.id.clone())
                    };
                    let mut work = w;
                    work.view.schema.scenarios.retain(|s| {
                        scenario.as_ref().is_none_or(|x| x == &s.name)
                            && filter.as_ref().is_none_or(|id| id == &s.node)
                    });
                    for s in &work.view.schema.scenarios {
                        if !results.contains_key(&s.node) {
                            results.insert(
                                s.node.clone(),
                                crate::native::check_until(
                                    &root, &work, &b, &s.node, None, None, deadline,
                                )?,
                            );
                        }
                    }
                }
                ensure!(!results.is_empty(), "Нет сценариев. Используйте --inputs");
                print_json(
                    &serde_json::json!({"build":verify::Compiled::from(&b),"results":results}),
                )?;
                return Ok(0);
            }
            build.cargo.ensure_default()?;
            if let Some(text) = inputs {
                if project::scalar(n) {
                    print_json(&play::run_until(
                        &w,
                        &n.id,
                        &play::inputs(&w.view.schema, &n.id, &text)?,
                        Default::default(),
                        Some(deadline),
                    )?)?;
                } else {
                    print_json(&play::specialized(
                        &w,
                        &n.id,
                        &serde_json::from_str(&text)?,
                    )?)?;
                }
            } else {
                let mut contract = w.view.schema.clone();
                contract.scenarios.retain(|s| {
                    scenario.as_ref().is_none_or(|name| &s.name == name)
                        && (entry.is_empty() || s.node == n.id)
                });
                let rows =
                    review::scenarios_until(&w.view.schema, &w.raw, &contract, Some(deadline));
                ensure!(
                    !rows.is_empty(),
                    "Не найден сценарий. Используйте --inputs с данными JSON."
                );
                print_json(&rows)?;
            }
        }
        Cmd::Explore {
            from,
            step,
            concrete,
            budget,
            build,
        } => {
            let deadline = Instant::now() + budget;
            let w = Workspace::analyze(&root, "")?;
            let scratch = tempfile::tempdir()?;
            let compiled = build.compile_in_budget(&root, &w.files, scratch.path(), deadline)?;
            let check = compiled
                .as_ref()
                .context("На сборку не хватило времени.")
                .and_then(|b| verify::explore(&w, b, &from, &step, concrete, deadline))
                .unwrap_or_else(|e| Check::open(&from, "rustc-mir-reachable", format!("{e:#}")));
            print_json(
                &serde_json::json!({"build":compiled.as_ref().map(verify::Compiled::from), "check":check}),
            )?;
            return Ok(match check.status {
                Status::Proved => 0,
                Status::Refuted => 1,
                Status::Open => 3,
            });
        }
        Cmd::Verify {
            entry,
            budget,
            report,
            resume,
            mir,
            build: opts,
            json,
            strict,
            required,
            html,
        } => {
            let deadline = Instant::now() + budget;
            let mir = mir || opts.native;
            if !mir {
                opts.cargo.ensure_default()?;
            }
            let previous = resume.map(|p| read::<Verification>(&p)).transpose()?;
            let selected = if entry.is_empty() {
                previous.as_ref().map_or("", |r| &r.entry)
            } else {
                entry.as_str()
            };
            let mut w = if html.is_some() {
                Workspace::open(&root, selected)?
            } else {
                Workspace::analyze(&root, selected)?
            };
            let priority = previous
                .as_ref()
                .map(|r| {
                    r.checks
                        .iter()
                        .filter(|c| c.status == Status::Open)
                        .map(|c| c.node.clone())
                        .collect()
                })
                .unwrap_or_default();
            let focus = if entry.is_empty() {
                previous.as_ref().and_then(|r| r.focus.clone())
            } else {
                let id = if w.view.schema.node(&entry).is_some() {
                    &entry
                } else {
                    project::normalize_entry(&w.view.project, &entry)
                };
                let chosen = w
                    .view
                    .schema
                    .node(id)
                    .or_else(|| w.view.schema.nodes.iter().find(|n| n.symbol() == id))
                    .context("Указанный узел не входит в схему")?;
                Some(chosen.id.clone())
            };
            let scratch = tempfile::tempdir()?;
            let started = std::time::Instant::now();
            let build = if mir {
                opts.cargo
                    .compile_in_budget(&root, &w.files, scratch.path(), deadline)?
            } else {
                None
            };
            let build_ms = verify::time_ms(started.elapsed());
            if let Some(p) = previous {
                ensure!(
                    (p.engine == "rustc-mir") == mir,
                    "Для продолжения нужна прежняя настройка --mir"
                );
                if let (Some(old), Some(new)) = (p.compiled.as_ref(), build.as_ref()) {
                    ensure!(
                        old.target == new.target,
                        "Цель Cargo не совпала с отчётом. Для этой сборки ({}) начните проверку без --resume.",
                        new.target
                    );
                    ensure!(
                        old.config == new.config && old.package == new.package,
                        "Для продолжения повторите прежние параметры сборки Cargo"
                    );
                }
                if p.revision != w.view.revision {
                    eprintln!("Изменённая ревизия. Перепроверяю все обязательства.");
                }
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            let mut r = verify::run(
                &w,
                &Settings {
                    budget: remaining,
                    mir: build.as_ref(),
                    priority,
                    focus: focus.as_deref(),
                    ..Default::default()
                },
                &mut Default::default(),
                |_, _| {},
            );
            r.budget_ms = verify::time_ms(budget);
            if mir && build.is_none() {
                r.engine = "rustc-mir".into();
                r.scope =
                    "Сборка не завершена в пределах бюджета. Сравнение с MIR не выполнено.".into();
                for c in &mut r.checks {
                    c.method = "rustc-mir".into();
                    c.reason = r.scope.clone();
                }
            }
            r.build_ms = build_ms;
            if opts.native
                && let Some(b) = &build
            {
                verify::run_native(&root, &w, b, &mut r, deadline)?;
            }
            if required && r.required.is_empty() {
                eprintln!("В схеме нет обязательных проверок.");
            }
            if let Some(ref file) = report {
                r.run_id = std::path::absolute(file)?.to_string_lossy().into_owned();
                create(file, &json_text(&r)?)?;
            }
            if let Some(p) = html {
                circuit_lift::pack_paths(&mut w.view.expressions);
                create(&p, &web::offline(&w.view, &r, None, Some(deadline))?)?;
            }
            if json {
                print_json(&r)?;
            } else {
                describe(&r);
                if report.is_some() {
                    println!(
                        "  Продолжить · circuit verify --resume {:?}{}",
                        r.run_id,
                        if mir { " --mir" } else { "" }
                    );
                }
            }
            return Ok(gate(&r, strict, required));
        }
        Cmd::Replay {
            report,
            case,
            native,
            budget,
        } => {
            let deadline = Instant::now() + budget;
            let r: Verification = read(&report)?;
            let check = r
                .checks
                .iter()
                .find(|c| c.node == case)
                .context("Нет такого узла")?;
            let w = Workspace::analyze(&root, &r.entry)?;
            ensure!(
                r.revision == w.view.revision && r.schema_id == verify::fingerprint(&w.view.schema),
                "Ревизия или схема не совпадает с отчётом"
            );
            let proof = check
                .proof
                .as_ref()
                .context("В отчёте нет скалярного вычисления")?;
            let values = proof
                .witness
                .as_ref()
                .or(proof.safety.right_witness.as_ref())
                .or(proof.safety.left_witness.as_ref())
                .context("У узла нет свидетеля")?;
            if native {
                let previous = r
                    .compiled
                    .as_ref()
                    .context("Для нативного повтора нужен отчёт --mir или --native")?;
                let scratch = tempfile::tempdir()?;
                let b = circuit_mir::compile_until(
                    &root,
                    &previous.package,
                    scratch.path(),
                    &previous.config,
                    Some(deadline),
                )?;
                ensure!(
                    project::read_files(&root)? == w.files && previous.matches(&b),
                    "Сборка не совпала с отчётом"
                );
                print_json(&crate::native::check_until(
                    &root,
                    &w,
                    &b,
                    &case,
                    None,
                    Some(values),
                    deadline,
                )?)?;
                return Ok(0);
            }
            if r.engine == "rustc-mir" {
                eprintln!("Повтор на текущем извлечённом Rust без повторной сборки MIR.");
            }
            print_json(&play::run_until(
                &w,
                &case,
                values,
                Default::default(),
                Some(deadline),
            )?)?;
        }
        Cmd::Sync {
            entry,
            base,
            from,
            schema,
            changes,
            expect,
            brief,
            html,
            preview: _,
            out,
            apply,
            undo,
            recover,
            yes,
            adopt,
            choice,
            resolve,
            json,
            budget,
        } => {
            let remaining = verify::remaining(budget);
            if recover {
                circuit_patch::recover(&root)?;
                return Ok(0);
            }
            if let Some(path) = apply {
                execute_patch(&root, &path, false, yes)?;
                return Ok(0);
            }
            if let Some(path) = undo {
                execute_patch(&root, &path, true, yes)?;
                return Ok(0);
            }
            let w = Workspace::open(&root, &entry)?;
            let b = base
                .map(|rev| Workspace::new(project::git_files(&root, &rev)?, &entry))
                .transpose()?;
            let explicit_edit = changes.is_some();
            let mut req = if let Some(path) = changes {
                ensure!(
                    from == FromSide::Schema,
                    "--changes задаёт правки схемы, используйте --from schema"
                );
                let r = if path == Path::new("-") {
                    project::decode(&std::io::read_to_string(std::io::stdin().lock())?)?
                } else {
                    read(&path)?
                };
                crate::intent::prepare(&w.view, r)?
            } else {
                Edit {
                    from,
                    schema: schema.map(|p| read(&p)).transpose()?,
                    adopt,
                    ..Default::default()
                }
            };

            if let Some(path) = expect {
                req.expect = read(&path)?;
                ensure!(
                    !req.expect.is_empty(),
                    "Укажите хотя бы один пример в --expect"
                );
            }
            for x in choice {
                let (node, rest) = x.split_once('#').context("Ожидается NODE#RULE=выбор")?;
                let (key, value) = rest.split_once('=').context("Ожидается RULE=выбор")?;
                ensure!(
                    matches!(value, "linked" | "independent"),
                    "Нужен linked или independent"
                );
                req.schema
                    .get_or_insert_with(|| w.view.schema.clone())
                    .node_mut(node)
                    .context("Не найден узел")?
                    .decisions
                    .insert(key.into(), value.into());
            }
            for x in resolve {
                let (node, side) = x.split_once('=').context("Ожидается NODE=источник")?;
                req.resolve.insert(
                    node.into(),
                    match side {
                        "code" => FromSide::Code,
                        "schema" => FromSide::Schema,
                        _ => bail!("Нужен schema или code"),
                    },
                );
            }
            let mut p = sync::preview(&w, b.as_ref(), &req, remaining())?;
            if explicit_edit
                && p.preview.changed.is_empty()
                && p.preview.conflicts.is_empty()
                && p.preview.ambiguities.is_empty()
            {
                p.preview.conflicts.push(
                    "Предложение не меняет файлы. Проверьте выбранное правило и границу.".into(),
                );
            }
            if brief {
                crate::intent::brief(&w.view.schema, &p.preview);
            } else if json {
                print_json(&p.preview)?;
            } else {
                let v = &p.preview;
                println!("До патча");
                summary(&v.before.checks);
                if v.diff.is_empty() {
                    println!("Файлы не изменятся.");
                } else {
                    print!("{}", v.diff);
                    println!("После патча");
                    summary(&v.after.checks);
                }
                for amb in &v.ambiguities {
                    println!(
                        "Два смысла правки. Укажите --choice '{}#{}=linked' или independent",
                        amb.node, amb.binding
                    );
                    summary(std::slice::from_ref(&amb.difference));
                }
                for warning in &v.warnings {
                    println!("  ? {warning}");
                }
                for conflict in &v.conflicts {
                    println!("  ! {conflict}");
                }
            }
            if !p.preview.conflicts.is_empty() || !p.preview.ambiguities.is_empty() {
                return Ok(3);
            }
            if let Some(path) = html
                && p.preview.ready
            {
                circuit_lift::pack_paths(&mut p.view.expressions);
                create(
                    &path,
                    &web::proposal(&w.view.schema, &p, Instant::now().checked_add(remaining()))?,
                )?;
            }
            if let Some(path) = out
                && p.preview.ready
            {
                create(&path, &json_text(&p.plan)?)?;
            }
        }
        Cmd::Diff {
            entry,
            base,
            head,
            budget,
            report,
            html,
            json,
            required,
            pr,
            review_event,
            title,
            context,
            scope_note,
            since,
            observations,
            mir,
            base_dir,
            head_dir,
            build,
        } => {
            ensure!(
                mir || (base_dir.is_none() && head_dir.is_none()),
                "Materialized directories require --mir"
            );
            if !mir {
                build.ensure_default()?;
            }
            let mut d = if mir {
                let base_dir = base_dir.context("--mir requires --base-dir")?;
                let head_dir = head_dir.context("--mir requires --head-dir")?;
                let old = project::read_files(&base_dir)?;
                let new = project::read_files(&head_dir)?;
                let comparison = since.as_deref().unwrap_or(&base);
                let changes = if head == "WORKTREE" || head.is_empty() {
                    circuit_patch::working_changes(&root, comparison)?
                } else {
                    circuit_patch::changed(&root, comparison, &head)?
                };
                let deadline = Instant::now() + budget;
                let old_scratch = tempfile::tempdir()?;
                let new_scratch = tempfile::tempdir()?;
                let old_build = build.compile(&base_dir, &old, old_scratch.path(), deadline)?;
                let new_build = build.compile(&head_dir, &new, new_scratch.path(), deadline)?;
                let mut report = review::compare_files(
                    old,
                    new,
                    changes,
                    review::CompareScope {
                        base: &base,
                        head: &head,
                        entry: &entry,
                    },
                    deadline.saturating_duration_since(Instant::now()),
                    Some((&old_build, &new_build)),
                )?;
                if let Some(since) = since {
                    report.since = Some(circuit_patch::resolve_revision(&root, &since)?);
                    report.full_changes = Some(if head == "WORKTREE" {
                        circuit_patch::working_changes(&root, &base)?
                    } else {
                        circuit_patch::changed(&root, &base, &head)?
                    });
                }
                report
            } else {
                review::compare_with_since(&root, &base, &head, since.as_deref(), &entry, budget)?
            };
            d.pr = pr;
            d.review_event = review_event;
            d.title = title;
            d.context = context;
            d.scope_note = scope_note;
            if let Some(path) = observations {
                let comparison = d.since.as_deref().unwrap_or(&d.base);
                let table = crate::reading::table(&path, Some(comparison), &d.head)?;
                d.observations = Some(table);
            }
            if let Some(p) = report {
                create(&p, &json_text(&d)?)?;
            }
            if json {
                print_json(&d)?;
            } else {
                println!(
                    "{} → {} · {} файлов",
                    d.since.as_ref().unwrap_or(&d.base),
                    d.head,
                    d.changes.len()
                );
                if let Some(scope) = &d.scope_note {
                    println!("{scope}");
                }
                for warning in &d.implementation.warnings {
                    println!("  ! {warning}");
                }
                println!("Сравнение реализаций");
                summary(&d.implementation.checks);
                println!("Сравнение схем");
                summary(&d.specification.checks);
                for s in &d.implementation.scenarios {
                    if !s.changed.is_empty() {
                        println!(
                            "  {} · изменились шаги {:?}",
                            s.name,
                            s.changed.iter().map(|i| i + 1).collect::<Vec<_>>()
                        );
                    }
                }
                for msg in d
                    .implementation
                    .warnings
                    .iter()
                    .chain(&d.specification.warnings)
                {
                    println!("  ! {msg}");
                }
                for path in &d.uncovered_files {
                    println!("  Вне схемы · {path}");
                }
                println!("Соответствие после изменения");
                describe(&d.after);
            }
            if let Some(p) = html {
                circuit_lift::pack_paths(&mut d.view.expressions);
                create(&p, &web::offline(&d.view, &d.after, Some(&d), None)?)?;
            }
            if required
                && d.before
                    .required
                    .iter()
                    .any(|id| !d.after.required.contains(id))
            {
                return Ok(3);
            }
            return Ok(gate(&d.after, false, required));
        }
        Cmd::ExportKani { entry, out } => {
            let w = Workspace::analyze(&root, &entry)?;
            let id = if entry.is_empty() {
                w.view.schema.entry.clone()
            } else {
                entry
                    .strip_prefix(&format!("{}::", w.view.project))
                    .unwrap_or(&entry)
                    .to_string()
            };
            let mut spec = at(&w.view.schema, &id);
            let code = project::raw_for(spec.entry_node().context("Нет точки входа")?, &w.raw);
            for n in &mut spec.nodes {
                ensure!(
                    project::scalar(n) && n.has_rule(),
                    "Для {} нет скалярного правила Kani",
                    n.id
                );
                n.implementation = None;
            }
            let harness = circuit_execute::kani_equivalence(&spec, &code)?;
            let files = FileMap::from([
                ("Cargo.toml".into(), generate::MANIFEST.into()),
                ("src/lib.rs".into(), harness),
                (
                    "README.md".into(),
                    format!(
                        "# Проверка Kani для {id}\n\nЗапуск в этом каталоге через `cargo kani`. Сопоставлены результаты двух моделей, извлечённых на ревизии `{}`. Паника останавливает проверку. Среда, внешние эффекты, MIR и невыбранные корни остаются вне этой проверки. Экспорт не запускает Kani. Каталог можно архивировать после проверки этой ревизии.\n",
                        w.view.revision
                    ),
                ),
            ]);
            export(&out, &files)?;
        }
        Cmd::Globs {
            before,
            after,
            without_parents,
            states,
            budget,
        } => {
            let a = circuit_globs::Rules::import(&fs::read_to_string(before)?)?;
            let b = circuit_globs::Rules::import(&fs::read_to_string(after)?)?;
            let bgt = circuit_globs::Budget {
                states: states.unwrap_or(usize::MAX),
                milliseconds: verify::time_ms(budget),
                ..Default::default()
            };
            print_json(&circuit_globs::compare(&a, &b, &bgt, !without_parents))?;
        }
        Cmd::Strategies {
            rules,
            paths,
            budget,
        } => {
            let r = circuit_globs::Rules::import(&fs::read_to_string(rules)?)?;
            let data = fs::read_to_string(paths)?
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            print_json(&circuit_globs::strategies(
                &r,
                &data,
                &circuit_globs::Budget {
                    milliseconds: verify::time_ms(budget),
                    ..Default::default()
                },
            )?)?;
        }
        Cmd::Payment {
            separate_keys,
            expire,
            lose_response,
        } => {
            print_json(&play::payment(circuit_effects::PaymentOptions {
                shared_key: !separate_keys,
                expire_between_sends: expire,
                lose_response,
            })?)?;
        }
    }
    Ok(0)
}
