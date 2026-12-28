use crate::project::{Workspace, at, scalar};
use anyhow::{Context, Result, bail, ensure};
pub use circuit_execute::outcome_difference as difference;
use circuit_execute::{Execution, Outcome, same_result_kind};
use circuit_model::{Binding, Expr, FileMap, Node, Schema, Value};
use circuit_prove::{Options, Report, Status, compare};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

pub type Inputs = BTreeMap<String, Value>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Example {
    pub inputs: Inputs,
    pub left: Execution,
    pub right: Execution,
    pub differs: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Observable {
    pub name: String,
    pub status: Status,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub witness: Option<Inputs>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smt: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub node: String,
    pub status: Status,
    pub method: String,
    pub reason: String,
    pub elapsed_ms: u64,
    pub reused: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<Report>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observables: Vec<Observable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<Example>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opposite: Option<Example>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Json>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<crate::native::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Verification {
    pub project: String,
    pub entry: String,
    pub revision: String,
    pub schema_id: String,
    pub run_id: String,
    pub stored: bool,
    pub scope: String,
    pub engine: String,
    pub build: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compiled: Option<Compiled>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    pub checks: Vec<Check>,
    pub required: Vec<String>,
    pub uncovered: Vec<String>,
    pub elapsed_ms: u64,
    pub budget_ms: u64,
    #[serde(default)]
    pub build_ms: u64,
    #[serde(default)]
    pub native_ms: u64,
    pub stopped: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Compiled {
    pub package: String,
    #[serde(default)]
    pub target: String,
    pub config: circuit_mir::Configuration,
    pub rustc: String,
    pub mir_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rustc_definitions: Option<usize>,
}

impl Compiled {
    fn from_build(m: &circuit_mir::Build, with_facts: bool) -> Self {
        let mir_id = if with_facts && m.facts_fingerprint.is_some() {
            fingerprint(&(
                &m.lib_file,
                &m.target_name,
                &m.target,
                &m.mir,
                &m.definitions,
                &m.facts_fingerprint,
            ))
        } else {
            fingerprint(&(
                &m.lib_file,
                &m.target_name,
                &m.target,
                &m.mir,
                &m.definitions,
            ))
        };
        Self {
            package: m.package.clone(),
            target: m.target.clone(),
            config: m.config.clone(),
            rustc: m.rustc.trim().into(),
            rustc_definitions: m.definitions.as_ref().map(Vec::len),
            mir_id,
        }
    }

    pub fn matches(&self, m: &circuit_mir::Build) -> bool {
        if !m.facts_complete {
            return false;
        }
        if m.facts_fingerprint.is_some() {
            self == &Self::from_build(m, true)
        } else {
            self == &Self::from_build(m, false)
        }
    }
}

impl From<&circuit_mir::Build> for Compiled {
    fn from(m: &circuit_mir::Build) -> Self {
        Self::from_build(m, true)
    }
}

impl Verification {
    pub fn required_met(&self) -> bool {
        self.required.iter().all(|id| {
            self.checks
                .iter()
                .any(|c| c.node == *id && c.status == Status::Proved)
        })
    }
}

#[derive(Default)]
pub struct Cache(HashMap<String, (String, Check)>);

pub struct Settings<'a> {
    pub budget: Duration,
    pub mir: Option<&'a circuit_mir::Build>,
    pub cancel: Arc<AtomicBool>,
    pub priority: Vec<String>,
    pub focus: Option<&'a str>,
}
impl Default for Settings<'_> {
    fn default() -> Self {
        Self {
            budget: Duration::from_secs(15),
            mir: None,
            cancel: Arc::default(),
            priority: vec![],
            focus: None,
        }
    }
}
pub fn solver() -> String {
    if let Ok(path) = std::env::var("CIRCUIT_Z3") {
        return path;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for base in [
            Some(dir),
            dir.ancestors()
                .find(|p| p.ends_with("target"))
                .and_then(Path::parent),
        ]
        .into_iter()
        .flatten()
        {
            let path = base.join(if base == dir { "z3" } else { ".tools/bin/z3" });
            if path.is_file() {
                return path.to_string_lossy().into_owned();
            }
        }
    }
    "z3".to_owned()
}

pub fn remaining(budget: Duration) -> impl Fn() -> Duration {
    let start = Instant::now();
    move || budget.saturating_sub(start.elapsed())
}

pub fn time_ms(d: Duration) -> u64 {
    d.as_millis().min(u64::MAX as u128) as u64
}

pub fn positional(a: &Node, b: &Node, x: &Inputs) -> Inputs {
    a.inputs
        .iter()
        .zip(&b.inputs)
        .filter_map(|(p, q)| x.get(&p.id).map(|v| (q.id.clone(), v.clone())))
        .collect()
}

pub fn replay(left: &Schema, right: &Schema, inputs: &Inputs) -> Example {
    replay_until(left, right, inputs, None)
}
pub fn replay_until(
    left: &Schema,
    right: &Schema,
    inputs: &Inputs,
    end: Option<Instant>,
) -> Example {
    let remapped = match (left.entry_node(), right.entry_node()) {
        (Some(a), Some(b)) => positional(a, b, inputs),
        _ => inputs.clone(),
    };
    let a = circuit_execute::execute_until(left, &left.entry, inputs, &Default::default(), end);
    let b =
        circuit_execute::execute_until(right, &right.entry, &remapped, &Default::default(), end);
    let differs = difference(&a.outcome, &b.outcome);
    Example {
        inputs: inputs.clone(),
        left: a,
        right: b,
        differs,
    }
}

impl Check {
    pub fn open(node: &str, method: &str, reason: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            status: Status::Open,
            method: method.into(),
            reason: reason.into(),
            elapsed_ms: 0,
            reused: false,
            proof: None,
            observables: vec![],
            example: None,
            opposite: None,
            evidence: None,
            native: None,
            native_error: None,
        }
    }
}

fn normalize_units(left: &Schema, right: &mut Schema) {
    if let Some(a) = left.entry_node()
        && let Some(b) = right.nodes.iter_mut().find(|n| n.id == right.entry)
    {
        for (p, q) in a
            .inputs
            .iter()
            .zip(&mut b.inputs)
            .chain(a.outputs.iter().zip(&mut b.outputs))
        {
            if q.unit.is_none() {
                q.unit.clone_from(&p.unit);
            }
        }
    }
}

// Try simpler values, retaining only confirmed replays. No monotonicity or
// minimum is assumed. The solver's formula and the scope of the proof stay fixed.
fn simplify(inputs: &mut Inputs, until: Instant, accept: impl Fn(&Inputs) -> bool) {
    if inputs.is_empty() || Instant::now() >= until || !accept(inputs) {
        return;
    }
    let mut zero = inputs.clone();
    for v in zero.values_mut() {
        if let Some(x) = Value::integer(&v.ty(), 0) {
            *v = x;
        }
    }
    if zero != *inputs && Instant::now() < until && accept(&zero) {
        *inputs = zero;
        return;
    }
    let keys: Vec<_> = inputs.keys().cloned().collect();
    for pass in 0..2 {
        for k in &keys {
            let v = &inputs[k];
            let Some(old) = v.as_int() else { continue };
            if old == 0 {
                continue;
            }
            let ty = v.ty();
            let mut low = 0;
            let mut high = old.abs();
            loop {
                if Instant::now() >= until {
                    return;
                }
                let middle = if pass == 0 { 0 } else { (high + low) / 2 };
                let Some(value) = Value::integer(&ty, middle * old.signum()) else {
                    break;
                };
                let prev = inputs.insert(k.clone(), value).unwrap();
                if accept(inputs) {
                    high = middle;
                } else {
                    inputs.insert(k.clone(), prev);
                    low = middle + 1;
                }
                if pass == 0 || low >= high {
                    break;
                }
            }
        }
    }
}

pub fn pair(left: &Schema, right: &Schema, id: &str, method: &str, opt: Options) -> Check {
    let begin = Instant::now();
    let mut c = Check::open(id, method, "");
    if opt.timeout.is_zero()
        || opt
            .cancel
            .as_ref()
            .is_some_and(|x| x.load(Ordering::Relaxed))
    {
        c.reason = "Остановлено или исчерпан бюджет".into();
        return c;
    }
    let deadline = begin.checked_add(opt.timeout);
    let replay = |left, right, x: &Inputs| replay_until(left, right, x, deadline);
    let mut proof = compare(left, right, &opt);
    if let Some(end) = begin.checked_add(opt.timeout) {
        let until = end.min(Instant::now() + Duration::from_millis(20));
        if let Some(inputs) = proof.witness.as_mut()
            && Instant::now() < until
        {
            let start = replay(left, right, inputs);
            simplify(inputs, until, |x| {
                let v = replay(left, right, x);
                v.differs == Some(true)
                    && same_result_kind(&start.left.outcome, &v.left.outcome)
                    && same_result_kind(&start.right.outcome, &v.right.outcome)
            });
        }
        if let Some(inputs) = proof.safety.right_witness.as_mut() {
            simplify(inputs, until, |x| {
                matches!(replay(left, right, x).right.outcome, Outcome::Panic { .. })
            });
        }
        if let Some(inputs) = proof.safety.left_witness.as_mut() {
            simplify(inputs, until, |x| {
                matches!(
                    circuit_execute::execute_until(
                        left,
                        &left.entry,
                        x,
                        &Default::default(),
                        Some(until)
                    )
                    .outcome,
                    Outcome::Panic { .. }
                )
            });
        }
    }
    c.status = proof.status;
    c.reason=match c.status{
        Status::Proved if proof.reason==circuit_prove::PRODUCTS_MATCH=>"Множители совпадают с точностью до перестановки либо у обоих произведений есть нулевой множитель. Паника исключена.".into(),
        Status::Proved if proof.reason==circuit_prove::CUTS_MATCH=>"Совпадают промежуточные значения и итог. Каждый шаг проверен при любых общих значениях с предыдущих шагов. Паника исключена.".into(),
        Status::Proved if proof.queries==0=>"Обе стороны дают одно и то же выражение без паники на всех входах. Обращение к решателю не потребовалось.".into(),
        Status::Proved=>"Результаты и возможность паники совпадают на всех входах.".into(),
        Status::Refuted=>"Воспроизведено различие в вычислениях.".into(),
        Status::Open=>proof.reason.clone(),
    };
    c.example = proof.witness.as_ref().map(|x| replay(left, right, x));
    if c.status == Status::Refuted && c.example.as_ref().is_none_or(|e| e.differs != Some(true)) {
        c.status = Status::Open;
        c.reason = "Модель решателя не удалось подтвердить повторным исполнением.".into();
    }
    if c.status == Status::Refuted
        && let Some(first) = &c.example
        && let Some(mut directions) = proof.directions.take()
        && let Outcome::Returned { values } = &first.right.outcome
        && let [Value::Bool(after)] = values.as_slice()
    {
        let row = &mut directions[usize::from(!after)];
        let flipped = |e: &Example| {
            e.differs == Some(true)
                && same_result_kind(&e.left.outcome, &first.right.outcome)
                && same_result_kind(&e.right.outcome, &first.left.outcome)
        };
        if let Some(end) = begin.checked_add(opt.timeout) {
            simplify(
                row,
                end.min(Instant::now() + Duration::from_millis(20)),
                |x| flipped(&replay(left, right, x)),
            );
        }
        let another = replay(left, right, row);
        if flipped(&another) {
            c.opposite = Some(another);
        }
    }
    c.proof = Some(proof);
    c.elapsed_ms = time_ms(begin.elapsed());
    c
}

pub fn options(duration: Duration) -> Options {
    Options {
        timeout: duration,
        solver: Some(solver()),
        ..Default::default()
    }
}

fn replace_refs(e: &Expr, lookup: &mut dyn FnMut(&str) -> Option<Expr>) -> Option<Expr> {
    stacker::maybe_grow(256 * 1024, 2 * 1024 * 1024, || match e {
        Expr::Ref(name) => lookup(name),
        Expr::Val(_) => Some(e.clone()),
        Expr::Op { op, args } => Some(Expr::op(
            op.clone(),
            args.iter()
                .map(|a| replace_refs(a, lookup))
                .collect::<Option<Vec<_>>>()?,
        )),
    })
}

// Keep all original bindings. A panic in an unobserved output still prevents
// the function from returning a value for the selected observation.
fn observe(s: &Schema, node: &Node, expr: &Expr) -> Option<Schema> {
    let mut result = s.clone();
    let n = result.nodes.iter_mut().find(|n| n.id == result.entry)?;
    let e = replace_refs(expr, &mut |id| {
        let i = node.outputs.iter().position(|p| p.id == id)?;
        if n.results.len() == node.outputs.len() {
            return Some(Expr::var(&n.results[i].r#ref));
        }
        if let [tuple] = n.results.as_slice() {
            return Some(Expr::op(format!("field:{i}"), [Expr::var(&tuple.r#ref)]));
        }
        None
    })?;
    let mut name = "$observe".to_owned();
    while n.binding(&name).is_some() || n.inputs.iter().any(|p| p.id == name) {
        name.push('_')
    }
    n.bindings.push(Binding::new(&name, e));
    n.results = vec![circuit_model::Output::new(name)];
    n.outputs.clear();
    n.observe.clear();
    Some(result)
}

// Compose a proved child condition with the actual arguments. Avoid
// duplicating shared definitions into a tree. These are only suggestions:
// the solver must prove that the whole caller differs on exactly this set.
pub(crate) fn call_candidates(schema: &Schema, checks: &[Check]) -> Vec<Expr> {
    fn expand(e: &Expr, n: &Node, bindings: &mut HashMap<&str, &Binding>) -> Option<Expr> {
        replace_refs(e, &mut |name| {
            if n.inputs.iter().any(|p| p.id == name) {
                return Some(Expr::var(name));
            }
            let binding = bindings.remove(name)?;
            expand(&binding.expr(), n, bindings)
        })
    }
    let Some(n) = schema.entry_node() else {
        return vec![];
    };
    if n.inputs.len() < 2 {
        return vec![];
    }
    n.bindings
        .iter()
        .filter_map(|binding| {
            let id = binding.op.strip_prefix("call:")?;
            let check = checks
                .iter()
                .find(|c| c.node == id && c.status == Status::Refuted)?;
            let condition = &check.proof.as_ref()?.exact_condition.as_ref()?.predicate;
            let callee = schema.node(id)?;
            let actual = replace_refs(condition, &mut |name| {
                let index = callee.inputs.iter().position(|p| p.id == name)?;
                binding.args.get(index).cloned()
            })?;
            let mut locals = n.bindings.iter().map(|b| (b.id.as_str(), b)).collect();
            expand(&actual, n, &mut locals)
        })
        .collect()
}

fn other(n: &Node, files: &FileMap, budget: Duration) -> Result<Check> {
    let file = n
        .implementation
        .as_ref()
        .and_then(|i| i.file.as_ref())
        .context("Нет пути к реализации")?;
    let source = files
        .get(file)
        .with_context(|| format!("Не найден {file}"))?;
    let behavior = n.behavior.as_ref().context("Не задано поведение")?;
    let mut c = Check::open(&n.id, &n.kind, "");
    match n.kind.as_str() {
        "trace" => {
            let deadline = Instant::now().checked_add(budget);
            ensure!(
                n.inputs.is_empty()
                    && n.outputs.is_empty()
                    && n.bindings.is_empty()
                    && n.results.is_empty(),
                "Схема действий не проверяет скалярные правила"
            );
            let spec: crate::trace::Machine = serde_json::from_value(behavior.clone())?;
            let actual = crate::trace::extract(source, n.symbol())?;
            let result = crate::trace::compare(&spec, &actual, deadline);
            c.method = "source-trace".into();
            c.status = result.status;
            c.reason = format!("{} {}", result.reason, crate::trace::SCOPE);
            c.evidence = Some(json!(result));
        }
        "reduction" => {
            use circuit_loops::{Options, Status as L, check_source, from_node};
            let opts = Options {
                solver: PathBuf::from(solver()),
                timeout_ms: time_ms(budget),
                ..Default::default()
            };
            let result = check_source(
                source,
                n.symbol().rsplit("::").next().unwrap(),
                &from_node(n)?,
                &opts,
            );
            c.method = "induction".into();
            c.status = match result.status {
                L::Open => Status::Open,
                L::Proved => Status::Proved,
                L::Refuted => Status::Refuted,
            };
            c.reason = result.reason.clone();
            c.evidence = Some(json!(result));
        }
        "protocol" => {
            use circuit_effects::{Outcome as P, Protocol, check_rust_for};
            ensure!(
                n.symbol().rsplit("::").next() == Some("step"),
                "Поддержана форма перехода step"
            );
            let spec: Protocol = serde_json::from_value(behavior.clone())?;
            let result = check_rust_for(source, &spec, budget)?;
            c.method = "transition-table".into();
            (c.status,c.reason)=match &result{
                P::Proved{..}=>(Status::Proved,"Таблица step совпадает для всех пар (состояние, событие), включая недостижимые. Начало и завершение задаёт модель.".into()),
                P::Refuted{reason,..}=>(Status::Refuted,reason.clone()),
                P::Open{reason,..}=>(Status::Open,reason.clone()),
            };
            c.evidence = Some(json!(result));
        }
        "glob" => {
            use circuit_globs::{Budget, Rules, compare};
            let spec = Rules::import(
                behavior["source"]
                    .as_str()
                    .context("Нужны правила source")?,
            )?;
            let parents = behavior["parents"].as_bool().unwrap_or(true);
            let result = compare(
                &spec,
                &Rules::import(source)?,
                &Budget {
                    milliseconds: time_ms(budget),
                    ..Default::default()
                },
                parents,
            );
            c.method = "automata".into();
            c.status = match result.status.as_str() {
                "PROVED" => Status::Proved,
                "REFUTED" if result.witness.as_ref().is_some_and(|w| w.native_confirmed) => {
                    Status::Refuted
                }
                _ => Status::Open,
            };
            c.reason = result
                .reason
                .clone()
                .unwrap_or_else(|| result.scope.clone());
            c.evidence = Some(json!(result));
        }
        _ => bail!("Неизвестный вид узла {}", n.kind),
    }
    Ok(c)
}

struct Library<'a> {
    build: &'a circuit_mir::Build,
    index: Result<circuit_mir::Index, String>,
}

impl<'a> Library<'a> {
    fn new(build: &'a circuit_mir::Build, deadline: Option<Instant>) -> Self {
        Self {
            build,
            index: circuit_mir::Index::new_for_target(&build.mir, &build.target, deadline)
                .map(|index| index.with_definitions(build.definitions.as_deref())),
        }
    }
    fn extract(
        &self,
        files: &FileMap,
        symbols: &[circuit_lift::Symbol],
        item: &circuit_lift::Symbol,
        deadline: Option<Instant>,
    ) -> Result<Schema> {
        let index = self.index.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
        let build = self.build;
        let symbol = item.id.as_str();
        ensure!(
            item.crate_root == build.lib_file,
            "Выбранная библиотека {} ({}) не соответствует корню {} для {symbol}",
            build.package,
            build.lib_file,
            item.crate_root
        );
        let local = item.in_crate();
        let identity = if let Some(definitions) = &build.definitions {
            let mut matches = definitions.iter().filter(|d| {
                !d.expanded
                    && d.file == Path::new(&item.file)
                    && d.name == item.name
                    && (item.span.start..item.span.end).contains(&d.offset)
                    && (item.owner.is_some() || d.path == local)
            });
            let first = matches.next();
            ensure!(
                first.is_some() && matches.next().is_none(),
                "rustc не подтвердил единственное определение {symbol} в выбранной конфигурации"
            );
            first.map(|d| d.offset)
        } else {
            None
        };
        let parsed = if item.owner.is_some() {
            index.method_with_records(
                local,
                &item.file,
                &files[&item.file],
                &item.records,
                deadline,
            )
        } else {
            ensure!(
                !item.conditional || identity.is_some(),
                "Условное объявление {symbol} требует подтверждения по месту определения в сборке"
            );
            let source = files[&item.file]
                .get(item.span.start..item.span.end)
                .context("Не найден исходный текст функции")?;
            let names = index.for_source(local, source, deadline);
            let reachable = names.schema.as_ref().map(|s| &s.nodes);
            let mut sources = FileMap::new();
            for s in symbols {
                if s.crate_root == build.lib_file
                    && s.owner.is_none()
                    && (reachable.is_some_and(|nodes| {
                        nodes.iter().any(|n| n.id == s.in_crate() || n.id == s.name)
                    }) || s.id == symbol)
                {
                    ensure!(
                        sources
                            .insert(s.in_crate().to_owned(), files[&s.file].clone())
                            .is_none(),
                        "Неоднозначный символ {}",
                        s.id
                    );
                }
            }
            circuit_mir::bind_at(names, local, &sources, identity)
        };
        let code = parsed.schema.with_context(|| {
            parsed
                .diagnostics
                .iter()
                .map(|d| format!("{}: {}", d.symbol, d.message))
                .collect::<Vec<_>>()
                .join(" · ")
        })?;
        let function = code.entry_node().context("Нет входа MIR")?;
        if let Some(receiver) = &item.receiver {
            ensure!(
                function.inputs.len() >= receiver.fields.len()
                    && function.inputs.iter().zip(&receiver.fields).all(|(p, f)| p
                        .id
                        .strip_prefix("arg0.")
                        == Some(f.name.as_str())
                        && p.ty == f.ty),
                "Поля self в MIR не соответствуют исходным входам {symbol}"
            );
        }
        for (start, arg) in item.record_inputs() {
            ensure!(
                function
                    .inputs
                    .get(start..start + arg.fields.len())
                    .is_some_and(|inputs| {
                        inputs.iter().zip(&arg.fields).all(|(p, f)| {
                            p.id == format!("arg{}.{}", arg.index, f.id) && p.ty == f.ty
                        })
                    }),
                "Поля аргумента {} в MIR не соответствуют исходной сигнатуре {symbol}",
                arg.name
            );
        }
        Ok(code)
    }
}

pub(crate) fn lift_mir(
    files: &FileMap,
    build: &circuit_mir::Build,
    entries: &[String],
    deadline: Instant,
) -> Result<Schema> {
    use circuit_model::{Implementation, Mode};
    fn rename(expr: &mut Expr, names: &BTreeMap<String, String>) {
        match expr {
            Expr::Ref(id) => {
                if let Some(name) = names.get(id) {
                    id.clone_from(name)
                }
            }
            Expr::Op { args, .. } => {
                for e in args {
                    rename(e, names)
                }
            }
            Expr::Val(_) => {}
        }
    }
    let sources = circuit_lift::Index::new(files);
    let lib = Library::new(build, Some(deadline));
    let symbols = sources.symbols();
    let mut schema = Schema::default();
    let mut members = BTreeMap::new();
    for s in symbols.iter().filter(|s| s.crate_root == build.lib_file) {
        members
            .entry(s.in_crate())
            .and_modify(|item| *item = None)
            .or_insert(Some(s));
    }
    let lookup = |id: &str| {
        members.get(id).copied().flatten().with_context(|| {
            format!(
                "Не найден однозначный символ {id} в библиотеке {}",
                build.package
            )
        })
    };
    for entry in entries {
        ensure!(Instant::now() < deadline, "Бюджет извлечения MIR исчерпан");
        let local = entry
            .strip_prefix(&format!("{}::", build.target_name))
            .unwrap_or(entry);
        ensure!(
            entry == local || !members.contains_key(entry.as_str()) || !members.contains_key(local),
            "Неоднозначный путь {entry} внутри библиотеки {}",
            build.package
        );
        let item = if members.contains_key(entry.as_str()) {
            lookup(entry)?
        } else {
            lookup(local)?
        };
        if schema.entry.is_empty() {
            schema.entry.clone_from(&item.id)
        }
        if schema.node(&item.id).is_some() {
            continue;
        }
        let model = match lib.extract(files, symbols, item, Some(deadline)) {
            Ok(m) => m,
            Err(e) => {
                schema.nodes.push(Node {
                    id: item.id.clone(),
                    kind: "opaque".into(),
                    note: Some(format!("MIR · {e}")),
                    effects: Some(json!("unknown")),
                    implementation: Some(Implementation {
                        mode: Mode::Manual,
                        symbol: item.id.clone(),
                        file: Some(item.file.clone()),
                    }),
                    ..Default::default()
                });
                continue;
            }
        };
        let mapping: BTreeMap<_, _> = model
            .nodes
            .iter()
            .map(|n| Ok((n.id.clone(), lookup(&n.id)?.id.clone())))
            .collect::<Result<_>>()?;
        for mut node in model.nodes {
            let source = lookup(&node.id)?;
            if schema.node(&source.id).is_some() {
                continue;
            }
            node.id.clone_from(&source.id);
            node.implementation = Some(Implementation {
                mode: Mode::Manual,
                symbol: source.id.clone(),
                file: Some(source.file.clone()),
            });
            node.note = Some(format!(
                "Извлечено из MIR библиотеки {}. Проверьте правило независимо.",
                build.package
            ));
            let definition = sources.lift_with_spans(&source.id, false)?.schema;
            let signature = definition
                .entry_node()
                .context("Не найдена сигнатура Rust")?;
            let mut names = BTreeMap::new();
            if signature
                .inputs
                .iter()
                .map(|p| &p.ty)
                .eq(node.inputs.iter().map(|p| &p.ty))
                && signature
                    .inputs
                    .iter()
                    .all(|p| node.binding(&p.id).is_none())
            {
                for (arg, p) in node.inputs.iter_mut().zip(&signature.inputs) {
                    names.insert(std::mem::replace(&mut arg.id, p.id.clone()), p.id.clone());
                }
            } else if let Some(receiver) = &source.receiver {
                for (arg, f) in node.inputs.iter_mut().zip(&receiver.fields) {
                    names.insert(
                        std::mem::replace(&mut arg.id, f.port.clone()),
                        f.port.clone(),
                    );
                }
            }
            for (start, record) in source.record_inputs() {
                for (arg, field) in node.inputs[start..].iter_mut().zip(&record.fields) {
                    let port = format!("{}.{}", record.name, field.id);
                    names.insert(std::mem::replace(&mut arg.id, port.clone()), port);
                }
            }
            for b in &mut node.bindings {
                crate::project::rename_calls(&mut b.op, &mut b.args, &mapping);
                for e in &mut b.args {
                    rename(e, &names)
                }
            }
            schema.nodes.push(node);
        }
    }
    if let Some(error) = circuit_execute::validate(&schema).first() {
        bail!("{} · {}", error.node, error.message)
    }
    Ok(schema)
}

fn program(
    w: &Workspace,
    node: &Node,
    mir: Option<&Library<'_>>,
    deadline: Option<Instant>,
) -> Result<Schema> {
    let item = w.resolve(node.symbol())?;
    let symbol = item.id.as_str();
    if let Some(bound) = node.implementation.as_ref().and_then(|i| i.file.as_ref()) {
        ensure!(
            bound == &item.file,
            "Привязка {symbol} указывает на {bound}, фактически найден {}",
            item.file
        );
    }
    crate::project::check_input_fields(item, node)?;
    if let Some(lib) = mir {
        let code = lib.extract(&w.files, &w.view.symbols, item, deadline)?;
        let function = code.entry_node().context("Нет входа MIR")?;
        if function.outputs.iter().chain(&node.outputs).any(|p| {
            p.id.starts_with("variant.")
                || item.owner.is_some()
                    && (p.id.starts_with("result.") || p.id.starts_with("next."))
        }) {
            ensure!(
                function
                    .outputs
                    .iter()
                    .map(|p| (&p.id, &p.ty))
                    .eq(node.outputs.iter().map(|p| (&p.id, &p.ty))),
                "Выходы должны совпадать с полями результата MIR по имени, порядку и типу"
            );
        }
        return Ok(code);
    }
    let code = at(&w.raw, symbol);
    ensure!(
        code.entry_node().is_some(),
        "Не найдена реализация {symbol}"
    );
    if let Some(n) = code.nodes.iter().find(|n| !n.has_rule()) {
        let diagnostic = w
            .view
            .diagnostics
            .iter()
            .find(|d| d.node == n.id || d.node == node.id)
            .map_or("Не удалось извлечь тело функции", |d| &d.message);
        bail!("{} · {diagnostic}", n.id);
    }
    Ok(code)
}

pub fn run_native(
    root: &Path,
    w: &Workspace,
    b: &circuit_mir::Build,
    report: &mut Verification,
    deadline: Instant,
) -> Result<()> {
    crate::native::require_host(b)?;
    let start = Instant::now();
    let mut disputed = Vec::new();
    let mut library = None;
    for c in &mut report.checks {
        let n = w.view.schema.node(&c.node).context("Нет выбранного узла")?;
        if !scalar(n) || n.has_effects() {
            continue;
        }
        match crate::native::check_until(root, w, b, &c.node, c.proof.as_ref(), None, deadline) {
            Ok(samples) if !samples.observations.is_empty() => {
                let ir = program(
                    w,
                    n,
                    Some(library.get_or_insert_with(|| Library::new(b, Some(deadline)))),
                    Some(deadline),
                )
                .ok();
                for ex in &samples.observations {
                    if let Outcome::Open { message } = &ex.actual {
                        c.native_error = Some(message.clone());
                    }
                    if ex.differs == Some(true) && c.status == Status::Proved {
                        disputed.push(c.node.clone());
                        break;
                    }
                    if let Some(s) = &ir
                        && let Some(entry) = s.entry_node()
                    {
                        let params = positional(n, entry, &ex.inputs);
                        let prediction = circuit_execute::execute_until(
                            s,
                            &s.entry,
                            &params,
                            &Default::default(),
                            Some(deadline),
                        )
                        .outcome;
                        if difference(&prediction, &ex.actual) == Some(true) {
                            disputed.push(c.node.clone());
                            break;
                        }
                    }
                }
                c.native = Some(samples);
            }
            Err(e) => c.native_error = Some(format!("{e:#}")),
            _ => {}
        }
    }
    // Contradictions invalidate the link to the build, including callers of a disputed node.
    for c in &mut report.checks {
        let deps = at(&w.view.schema, &c.node);
        if let Some(id) = disputed.iter().find(|id| deps.node(id).is_some()) {
            c.status = Status::Open;
            c.reason =
                format!("Нативный результат расходится с извлечённым MIR в {id}. Вывод снят.");
            c.proof = None;
            c.observables.clear();
            c.example = None;
        }
    }
    report.native_ms = time_ms(start.elapsed());
    ensure!(
        crate::project::read_files(root)? == w.files,
        "Файлы изменились при нативном прогоне"
    );
    Ok(())
}

pub fn fingerprint<T: Serialize>(value: &T) -> String {
    blake3::hash(&serde_json::to_vec(value).expect("serializable model"))
        .to_hex()
        .to_string()
}

fn semantics(s: &Schema) -> Schema {
    let mut stripped = s.clone();
    for n in &mut stripped.nodes {
        n.position = None;
        n.note = None;
        n.label = None;
        n.group = None;
    }
    stripped
}

/// Both sides start in the state returned by the Rust constructor. After each
/// matching edge all fields agree, so a single state key suffices for the pair.
pub(crate) fn explore(
    w: &Workspace,
    build: &circuit_mir::Build,
    from: &str,
    steps: &[String],
    concrete: bool,
    deadline: Instant,
) -> Result<Check> {
    use std::collections::{HashSet, VecDeque};
    let begin = Instant::now();
    let lib = Library::new(build, Some(deadline));
    let init = w.resolve(from)?;
    let owner = init
        .id
        .rsplit_once("::")
        .context("Нужен метод-конструктор")?
        .0;
    let ctor = lib.extract(&w.files, &w.view.symbols, init, Some(deadline))?;
    let n = ctor.entry_node().context("Нет конструктора в MIR")?;
    ensure!(
        init.owner.is_some() && n.inputs.is_empty() && !n.outputs.is_empty(),
        "Нужен конструктор без аргументов, возвращающий Self"
    );
    let mut fields = Vec::new();
    for port in &n.outputs {
        fields.push(format!(
            "self.{}",
            port.id
                .strip_prefix("result.")
                .context("Ожидались поля Self")?
        ));
    }
    let Outcome::Returned { values: initial } = circuit_execute::execute_until(
        &ctor,
        &ctor.entry,
        &Inputs::new(),
        &Default::default(),
        Some(deadline),
    )
    .outcome
    else {
        bail!("Не получено начальное состояние из MIR")
    };
    ensure!(
        initial.len() == fields.len() && !steps.is_empty(),
        "Нужны все начальные поля и хотя бы одно действие"
    );

    let mut actions = Vec::new();
    for step in steps {
        let (id, args) = step.split_once('=').unwrap_or((step, "{}"));
        let schema = &w.view.schema;
        let node = schema
            .node(id)
            .with_context(|| format!("Не найден блок {id}"))?;
        let symbol = w.resolve(node.symbol())?;
        ensure!(
            symbol
                .id
                .rsplit_once("::")
                .is_some_and(|(path, _)| path == owner)
                && symbol
                    .receiver
                    .as_ref()
                    .is_some_and(|r| r.mutable && r.fields.len() == fields.len())
                && node
                    .inputs
                    .iter()
                    .take(fields.len())
                    .map(|p| &p.id)
                    .eq(&fields),
            "Для {id} нужен переход &mut self той же структуры"
        );
        let left = at(schema, id);
        ensure!(
            left.nodes
                .iter()
                .all(|n| !n.has_effects() && n.has_rule() && scalar(n)),
            "Для {id} нужны определённые правила без внешних эффектов"
        );
        if let Some(d) = w
            .view
            .validation
            .iter()
            .find(|d| d.node.is_empty() || left.node(&d.node).is_some())
        {
            bail!("{} · {}", d.node, d.message);
        }
        let right = program(w, node, Some(&lib), Some(deadline))?;
        ensure!(
            right.entry_node().is_some_and(|n| n
                .inputs
                .iter()
                .map(|p| &p.ty)
                .eq(node.inputs.iter().map(|p| &p.ty))),
            "Входы {id} не соответствуют MIR"
        );
        let mut given: BTreeMap<String, Json> =
            serde_json::from_str(args).context("После = ожидается объект JSON с аргументами")?;
        for (field, value) in fields.iter().zip(&initial) {
            ensure!(
                given.insert(field.clone(), json!(value)).is_none(),
                "Поле {field} задаётся переходом"
            );
        }
        let inputs = crate::play::inputs(schema, id, &serde_json::to_string(&given)?)?;
        actions.push((step, left, right, inputs));
    }

    let mut c = Check::open(
        from,
        "rustc-mir-reachable",
        "Исчерпан бюджет до завершения обхода.",
    );
    let mut omit = vec![!concrete; fields.len()];
    for (_, left, right, _) in &actions {
        if !omit.iter().any(|&v| v) {
            break;
        }
        let opts = options(deadline.saturating_duration_since(Instant::now()));
        let Ok(independent) =
            circuit_prove::independent_state_fields(left, right, fields.len(), &opts)
        else {
            omit.fill(false);
            break;
        };
        for (skip, proved) in omit.iter_mut().zip(independent) {
            *skip &= proved;
        }
    }
    let key = |state: &[Value]| {
        state
            .iter()
            .zip(&omit)
            .filter(|(_, skip)| !**skip)
            .map(|(v, _)| v.clone())
            .collect::<Vec<_>>()
    };
    let mut seen = HashSet::from([key(&initial)]);
    let memory = circuit_model::memory::available_memory().map(|n| n / 4);
    let key_bytes = omit.iter().filter(|skip| !**skip).count() * size_of::<Value>();
    let mut todo = VecDeque::from([(initial.clone(), None)]);
    let mut parents = Vec::<(Option<usize>, &str)>::new();
    let mut transitions = 0usize;
    let mut panics = 0usize;
    let mut path = Vec::new();
    'search: loop {
        let Some((state, previous)) = todo.pop_front() else {
            c.status = Status::Proved;
            c.reason = "Результат, паника и все поля совпадают для всех последовательностей выбранных действий от конструктора Rust. Паника завершает путь.".into();
            break;
        };
        for (step, left, right, inputs) in &mut actions {
            if Instant::now() >= deadline {
                break 'search;
            }
            for (field, value) in fields.iter().zip(&state) {
                inputs.get_mut(field).unwrap().clone_from(value);
            }
            let example = replay_until(left, right, inputs, Some(deadline));
            let (Outcome::Returned { values: a }, Outcome::Returned { values: b }) =
                (&example.left.outcome, &example.right.outcome)
            else {
                if Instant::now() < deadline {
                    c.reason = "Не удалось получить полный переход обеих сторон.".into();
                }
                c.example = Some(example);
                break 'search;
            };
            transitions += 1;
            if a != b {
                path.push(step.as_str());
                let mut cursor = previous;
                while let Some(i) = cursor {
                    let (parent, edge) = parents[i];
                    path.push(edge);
                    cursor = parent;
                }
                path.reverse();
                c.status = Status::Refuted;
                c.node.clone_from(&left.entry);
                c.reason="Расхождение достижимо от конструктора Rust. Показан кратчайший путь в выбранном наборе действий.".into();
                c.example = Some(example);
                break 'search;
            }
            ensure!(
                b.len() > fields.len() && matches!(b.first(), Some(Value::Bool(_))),
                "Неверный формат перехода"
            );
            if b[0] == Value::Bool(true) {
                panics += 1;
                continue;
            }
            let next = &b[b.len() - fields.len()..];
            if seen.insert(key(next)) {
                todo.push_back((next.to_vec(), Some(parents.len())));
                parents.push((previous, step.as_str()));
                if memory.is_some_and(|bytes| {
                    let used = seen.capacity() * size_of::<Vec<Value>>()
                        + seen.len() * key_bytes
                        + todo.capacity() * size_of::<(Vec<Value>, Option<usize>)>()
                        + todo.len() * size_of_val(initial.as_slice())
                        + parents.capacity() * size_of::<(Option<usize>, &str)>();
                    used >= bytes
                }) {
                    c.reason = "Исчерпан расчётный бюджет памяти на обход графа.".into();
                    break 'search;
                }
            }
        }
    }
    c.elapsed_ms = time_ms(begin.elapsed());
    let skipped: Vec<_> = fields
        .iter()
        .zip(&omit)
        .filter(|(_, o)| **o)
        .map(|(name, _)| name.clone())
        .collect();
    let start: Inputs = fields.into_iter().zip(initial).collect();
    c.evidence = Some(
        json!({"from":from,"initial":start,"actions":steps,"states":seen.len(),
        "omitted_from_key":skipped,"transitions":transitions,"panics":panics,"path":path}),
    );
    Ok(c)
}

fn run_node(
    w: &Workspace,
    library: Option<&Library<'_>>,
    node: &Node,
    opt: &Settings<'_>,
    cache: &mut Cache,
    checks: &[Check],
    remaining: Duration,
) -> Result<Check> {
    if node.has_effects() {
        bail!("Узел объявляет внешние эффекты. Требуется отдельная модель наблюдений.");
    }
    if !scalar(node) {
        ensure!(
            opt.mir.is_none(),
            "Этот узел требует специализированной проверки исходного кода"
        );
        return other(node, &w.files, remaining);
    }
    let mut left = at(&w.view.schema, &node.id);
    if let Some(d) = w
        .view
        .validation
        .iter()
        .find(|d| d.node.is_empty() || left.node(&d.node).is_some())
    {
        bail!("{} · {}", d.node, d.message);
    }
    if let Some(block) = left.nodes.iter().find(|n| !n.has_rule()) {
        bail!(
            "У блока «{}» нет правила. Зависимые вычисления остаются открытыми.",
            block.id
        );
    }
    let remaining = crate::verify::remaining(remaining);
    let mut right = program(w, node, library, Instant::now().checked_add(remaining()))?;
    if opt.mir.is_some()
        && node.results.len() > 1
        && right
            .entry_node()
            .is_some_and(|n| n.results.len() == 1 && n.outputs.is_empty())
    {
        // MIR returns one tuple. Pack the complete interface so arity changes remain observable.
        let n = left.node_mut(&node.id).unwrap();
        let args = n
            .results
            .iter()
            .map(|r| circuit_model::Expr::var(&r.r#ref))
            .collect::<Vec<_>>();
        n.bindings.push(circuit_model::Binding::new(
            "$mir_result",
            circuit_model::Expr::op("tuple", args),
        ));
        n.results = vec![circuit_model::Output::new("$mir_result")];
        n.outputs.clear();
    }
    normalize_units(&left, &mut right);
    let fields = right.nodes.iter().any(|n| {
        w.view.symbols.iter().any(|s| {
            (s.id == n.id || (s.id == node.symbol() && s.in_crate() == n.id))
                && (s.receiver.is_some() || !s.records.is_empty())
        })
    });
    let method = if opt.mir.is_some()
        && right
            .entry_node()
            .is_some_and(|n| n.outputs.iter().any(|p| p.id.starts_with("next.")))
    {
        "rustc-mir-state"
    } else if opt.mir.is_some() {
        "rustc-mir"
    } else if fields {
        "source-fields"
    } else {
        "source"
    };
    let key = fingerprint(&(
        method,
        semantics(&left),
        semantics(&right),
        opt.mir.map(|m| {
            (
                &m.rustc,
                &m.package_id,
                &m.config,
                &m.target_name,
                &m.target,
            )
        }),
    ));
    if let Some((previous, check)) = cache.0.get(&node.id)
        && previous == &key
    {
        let mut c = check.clone();
        c.reused = true;
        return Ok(c);
    }
    let candidates = call_candidates(&left, checks);
    let mut opts = options(remaining());
    opts.candidates = candidates;
    opts.cancel = Some(opt.cancel.clone());
    let mut c = pair(&left, &right, &node.id, method, opts);
    if method == "rustc-mir-state"
        && c.status == Status::Proved
        && !c
            .proof
            .as_ref()
            .is_some_and(|p| p.safety.left == Status::Proved && p.safety.right == Status::Proved)
    {
        c.status = Status::Open;
        c.reason = "Не подтверждено, что на каждом выходе получено полное состояние self.".into();
    }
    for (name, expr) in &node.observe {
        let mut observation = Observable {
            name: name.clone(),
            status: Status::Open,
            reason: "Не удалось проверить все входы".into(),
            witness: None,
            smt: None,
        };
        if c.status != Status::Open
            && !remaining().is_zero()
            && let (Some(l), Some(r)) = (observe(&left, node, expr), observe(&right, node, expr))
        {
            let mut opts = options(remaining());
            opts.intervals = false;
            opts.cancel = Some(opt.cancel.clone());
            let comparison = pair(&l, &r, &node.id, method, opts);
            c.elapsed_ms += comparison.elapsed_ms;
            if let Some(proof) = comparison.proof {
                if proof.safety.left == Status::Proved && proof.safety.right == Status::Proved {
                    observation.status = comparison.status;
                    observation.reason = if method == "rustc-mir-state"
                        && comparison.status == Status::Proved
                    {
                        "Наблюдение совпадает на всех входах. Паника Rust представлена выходом panicked.".into()
                    } else {
                        comparison.reason
                    };
                    observation.witness = proof.witness;
                    if comparison.status != Status::Open {
                        let mut smt = proof.smt;
                        if comparison.status == Status::Proved
                            && let Some(i) = smt.find("(get-value")
                        {
                            smt.truncate(i)
                        }
                        observation.smt = Some(smt);
                    }
                } else {
                    observation.reason =
                        "Не подтверждено получение значения без паники на всех входах".into();
                }
            }
        }
        c.observables.push(observation);
    }
    if method == "rustc-mir-state" {
        if c.status == Status::Proved {
            c.reason =
                "Совпадают признак паники, возвращённое значение и все поля self после вызова."
                    .into();
        }
        c.reason.push_str(" Выход panicked обозначает панику Rust. При панике место ответа занимает ноль или false. Поля next включают записи до паники.");
    } else if fields {
        c.reason.push_str(if opt.mir.is_some() {" Сопоставлены поля входных структур в выбранной сборке."} else {" Поля &self заданы как скалярные входы. Компоновка структуры и разрешение имён в сборке не проверены."});
    }
    if c.status != Status::Open
        && c.observables.iter().all(|o| o.status != Status::Open)
        && c.proof.as_ref().is_some_and(|p| {
            p.safety.left != Status::Open
                && p.safety.right != Status::Open
                && (p.intervals_complete || p.exact_condition.is_some())
        })
    {
        cache.0.insert(node.id.clone(), (key, c.clone()));
    }
    Ok(c)
}

// Stable dependency order lets a parent use conditions from every level
// of its call chain. Cycles still reach the normal unsupported-code check.
pub(crate) fn dependency_order(schema: &Schema) -> HashMap<&str, usize> {
    let mut users: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut pending = HashMap::new();
    let mut queue = std::collections::VecDeque::new();
    for node in &schema.nodes {
        let callees = node.callees();
        if callees.is_empty() {
            queue.push_back(node.id.as_str())
        }
        pending.insert(node.id.as_str(), callees.len());
        for id in callees {
            users.entry(id).or_default().push(&node.id);
        }
    }
    let mut order = HashMap::new();
    while let Some(id) = queue.pop_front() {
        order.insert(id, order.len());
        for &caller in users.get(id).into_iter().flatten() {
            let count = pending.get_mut(caller).unwrap();
            *count = count.saturating_sub(1);
            if *count == 0 && !order.contains_key(caller) {
                queue.push_back(caller);
            }
        }
    }
    order
}

pub fn run(
    w: &Workspace,
    opt: &Settings<'_>,
    cache: &mut Cache,
    mut progress: impl FnMut(&str, &[Check]),
) -> Verification {
    let begin = Instant::now();
    let library = opt
        .mir
        .map(|b| Library::new(b, begin.checked_add(opt.budget)));
    let schema = &w.view.schema;
    let live = schema
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    cache.0.retain(|id, _| live.contains(id.as_str()));
    let mut checks = Vec::new();
    let slice = opt.focus.map(|id| at(schema, id));
    let mut nodes: Vec<_> = schema
        .nodes
        .iter()
        .filter(|n| slice.as_ref().is_none_or(|s| s.node(&n.id).is_some()))
        .collect();
    let priorities = opt
        .priority
        .iter()
        .enumerate()
        .rev()
        .map(|(i, k)| (k.as_str(), i))
        .collect::<HashMap<_, _>>();
    let order = dependency_order(schema);
    nodes.sort_by_cached_key(|n| {
        (
            priorities.get(n.id.as_str()).copied().unwrap_or(usize::MAX),
            order.get(n.id.as_str()).copied().unwrap_or(usize::MAX),
        )
    });
    let priority_count = nodes
        .iter()
        .take_while(|n| priorities.contains_key(n.id.as_str()))
        .count();
    let mut unfinished = vec![];
    let method = if opt.mir.is_some() {
        "rustc-mir"
    } else {
        "source"
    };
    for (i, n) in nodes.iter().enumerate() {
        progress(&n.id, &checks);
        let remaining = opt.budget.saturating_sub(begin.elapsed());
        let mark = Instant::now();
        let mut check = if opt.cancel.load(Ordering::Relaxed) {
            Check::open(&n.id, method, "Остановлено")
        } else if remaining.is_zero() {
            Check::open(&n.id, method, "Бюджет исчерпан")
        } else {
            let group_end = if i < priority_count {
                priority_count
            } else {
                nodes.len()
            };
            let share = remaining / (group_end - i) as u32;
            let check = run_node(w, library.as_ref(), n, opt, cache, &checks, share)
                .unwrap_or_else(|e| Check::open(&n.id, method, format!("{e:#}")));
            if check.status == Status::Open && mark.elapsed() >= share {
                unfinished.push((i, share));
            }
            check
        };
        check.elapsed_ms = time_ms(mark.elapsed());
        checks.push(check);
    }
    // Reclaim time left by cheap blocks for work interrupted by its first slice.
    // Do not rerun unsupported code or spend more on a job with the same allocation.
    for (i, previous) in unfinished {
        let remaining = opt.budget.saturating_sub(begin.elapsed());
        if opt.cancel.load(Ordering::Relaxed) || remaining.is_zero() {
            break;
        }
        if remaining <= previous {
            continue;
        }
        let n = nodes[i];
        progress(&n.id, &checks);
        let mark = Instant::now();
        if let Ok(mut c) = run_node(w, library.as_ref(), n, opt, cache, &checks, remaining) {
            c.elapsed_ms = checks[i].elapsed_ms.saturating_add(time_ms(mark.elapsed()));
            checks[i] = c;
        }
    }
    let schema_id = fingerprint(schema);
    let compiled = opt.mir.map(Compiled::from);
    let scope = if let Some(m) = opt.mir {
        let c = &m.config;
        format!(
            "MIR · cargo rustc --lib · пакет {} · {} · {} · переполнение {} · {}. Сравниваются значения и факт паники для этой сборки.",
            m.package,
            m.target,
            if c.release { "release" } else { "dev" },
            match c.overflow_checks {
                Some(true) => "проверяется",
                Some(false) => "без проверок",
                None => "по профилю Cargo",
            },
            [if c.no_default_features {
                "без default"
            } else {
                "default"
            }
            .to_owned()]
            .into_iter()
            .chain(c.features.clone())
            .collect::<Vec<_>>()
            .join(", ")
        )
    } else if !nodes.is_empty() && nodes.iter().all(|n| n.kind == "trace") {
        crate::trace::SCOPE.into()
    } else {
        "Семантика извлечённых выражений Rust при включённых проверках переполнения. Сравниваются значения и факт паники. Разрешение имён и типы требуют подтверждения сборкой. Для графов действий, циклов, протоколов и масок действует область проверки узла.".into()
    };
    let run_id = fingerprint(&(&w.view.revision, &schema_id, method, opt.focus, &compiled));
    Verification {
        project: w.view.project.clone(),
        entry: opt.focus.unwrap_or(&schema.entry).to_owned(),
        revision: w.view.revision.clone(),
        schema_id,
        run_id,
        stored: w.view.stored,
        scope,
        engine: method.into(),
        build: opt.mir.map(|m| {
            format!(
                "{}\n{} · {} · {} · {}\n{}",
                m.rustc.trim(),
                m.package_id,
                m.target_name,
                m.target,
                m.lib_file,
                serde_json::to_string(&m.config).unwrap()
            )
        }),
        compiled,
        focus: opt.focus.map(str::to_owned),
        checks,
        required: schema.required.clone(),
        uncovered: w.view.uncovered.clone(),
        elapsed_ms: time_ms(begin.elapsed()),
        budget_ms: time_ms(opt.budget),
        build_ms: 0,
        native_ms: 0,
        stopped: opt.cancel.load(Ordering::Relaxed),
    }
}
