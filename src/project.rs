use crate::projection::{self, Choice};
use anyhow::{Context, Result, ensure};
use circuit_lift::{Diagnostic, ExprLocation, Index, Lifted, Location, Symbol};
use circuit_model::{Expr, FileMap, Node, Schema, SourceSpan};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use walkdir::WalkDir;

pub const MODEL: &str = "circuit.json";
pub const LOCK: &str = "Circuit.lock";

pub fn relevant(path: &str) -> bool {
    path == MODEL
        || path == LOCK
        || matches!(
            path.split('/').next_back(),
            Some(
                "Cargo.toml"
                    | "Cargo.lock"
                    | "rust-toolchain.toml"
                    | "rust-toolchain"
                    | "config.toml"
                    | ".gitignore"
            )
        )
        || path.ends_with(".rs")
}

pub fn read_files(root: &Path) -> Result<FileMap> {
    ensure!(root.is_dir(), "Нет каталога проекта {}", root.display());
    let mut files = FileMap::new();
    for entry in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || !e.file_type().is_dir()
                || !matches!(
                    e.file_name().to_str(),
                    Some(
                        ".git"
                            | "node_modules"
                            | "target"
                            | ".circuit-cache"
                            | ".tools"
                            | ".idea"
                            | ".venv"
                            | "dist"
                    )
                )
        })
    {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .strip_prefix(root)?
            .to_str()
            .context("Некорректное имя файла")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        if relevant(&path) {
            let text = fs::read_to_string(entry.path())
                .with_context(|| format!("Ошибка чтения {path}"))?;
            files.insert(path, text);
        }
    }
    Ok(files)
}

pub fn git_files(root: &Path, rev: &str) -> Result<FileMap> {
    let mut files = circuit_patch::snapshot(root, rev)?;
    files.retain(|k, _| relevant(k));
    Ok(files)
}

pub fn digest(files: &FileMap) -> String {
    let mut hash = blake3::Hasher::new();
    for (key, value) in files {
        for s in [key, value] {
            hash.update(&(s.len() as u64).to_le_bytes());
            hash.update(s.as_bytes());
        }
    }
    hash.finalize().to_hex().to_string()
}

pub fn package(files: &FileMap) -> Option<String> {
    let t = files.get("Cargo.toml")?.parse::<toml::Table>().ok()?;
    t.get("package")?.get("name")?.as_str().map(String::from)
}

pub(crate) fn with_stack<T>(size: usize, f: impl FnOnce() -> T) -> Result<T> {
    if stacker::remaining_stack().is_some_and(|remaining| remaining >= size) {
        return Ok(f());
    }
    if let Some(bytes) = circuit_model::memory::available_memory() {
        ensure!(
            size <= bytes,
            "Для вложенности выражений требуется оценочно {size} байт стека. Доступно {bytes} байт."
        );
    }
    Ok(stacker::grow(size, f))
}

pub(crate) fn decode<T: serde::de::DeserializeOwned>(s: &str) -> Result<T> {
    let parse = || -> serde_json::Result<T> {
        let mut json = serde_json::Deserializer::from_str(s);
        json.disable_recursion_limit();
        let value = T::deserialize(&mut json)?;
        json.end()?;
        Ok(value)
    };
    Ok(with_stack(circuit_model::stack::source_stack(s), parse)??)
}

pub fn schema_from(files: &FileMap) -> Result<Option<Schema>> {
    let Some(s) = files.get(MODEL) else {
        return Ok(None);
    };
    let schema: Schema = decode(s).context("Ошибка в circuit.json")?;
    ensure!(
        schema.format == 6,
        "Нужна версия схемы 6, получена {}",
        schema.format
    );
    Ok(Some(schema))
}

pub fn json_text<T: Serialize>(value: &T) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

pub fn save_schema(files: &mut FileMap, schema: &Schema) -> Result<()> {
    if schema_from(files)?.as_ref() != Some(schema) {
        files.insert(MODEL.into(), json_text(schema)?);
    }
    Ok(())
}

pub fn scalar(n: &Node) -> bool {
    !matches!(n.kind.as_str(), "protocol" | "reduction" | "glob" | "trace")
}
pub fn at(schema: &Schema, id: &str) -> Schema {
    let mut seen = BTreeSet::new();
    let mut queue = vec![id];
    while let Some(i) = queue.pop() {
        if seen.insert(i)
            && let Some(n) = schema.node(i)
        {
            queue.extend(n.callees());
        }
    }
    let mut nodes: Vec<_> = schema
        .nodes
        .iter()
        .filter(|n| seen.contains(n.id.as_str()))
        .cloned()
        .collect();
    nodes.sort_by_key(|n| n.id != id);
    Schema {
        entry: id.into(),
        nodes,
        ..Schema::default()
    }
}

pub fn raw_for(n: &Node, code: &Schema) -> Schema {
    at(code, n.symbol())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct View {
    pub project: String,
    pub revision: String,
    pub stored: bool,
    pub schema: Schema,
    pub code: Schema,
    pub sources: FileMap,
    pub symbols: Vec<Symbol>,
    pub locations: Vec<Location>,
    pub expressions: Vec<ExprLocation>,
    pub diagnostics: Vec<Diagnostic>,
    pub choices: Vec<Choice>,
    pub validation: Vec<circuit_execute::Diagnostic>,
    pub uncovered: Vec<String>,
}

pub struct Workspace {
    pub files: FileMap,
    pub raw: Schema,
    pub view: View,
    pub(crate) projected_groups: Vec<(String, [String; 3])>,
}
pub(crate) fn check_input_fields(item: &Symbol, node: &Node) -> Result<()> {
    let symbol = &item.id;
    if node.outputs.iter().any(|p| p.id.starts_with("next.")) {
        ensure!(
            item.receiver.as_ref().is_some_and(|r| r.mutable),
            "Для {symbol} не подтверждена привязка полей next к &mut self"
        );
    }
    if let Some(receiver) = &item.receiver {
        ensure!(
            node.inputs.len() >= receiver.fields.len()
                && node
                    .inputs
                    .iter()
                    .zip(&receiver.fields)
                    .all(|(p, f)| p.id == f.port && p.ty == f.ty),
            "Изменился порядок, имя или тип входов self для {symbol}"
        );
        if receiver.mutable {
            let prefix = node.outputs.len().saturating_sub(receiver.fields.len());
            ensure!(
                (prefix == 1
                    || prefix == 2 && node.outputs[1].id == "result"
                    || prefix > 1
                        && circuit_mir::Variant::from_ports(&node.outputs[1..prefix]).is_some())
                    && node.outputs[0].id == "panicked"
                    && node.outputs[0].ty == "bool"
                    && node.outputs[prefix..]
                        .iter()
                        .zip(&receiver.fields)
                        .all(
                            |(port, f)| port.id.strip_prefix("next.") == Some(f.name.as_str())
                                && port.ty == f.ty
                        ),
                "Для &mut self нужны panicked, результат при наличии и все поля next в порядке объявления"
            );
        }
    } else {
        ensure!(
            !node.inputs.iter().any(|p| p.id.starts_with("self.")),
            "Для {symbol} не подтверждена привязка полей self"
        );
    }
    for (start, arg) in item.record_inputs() {
        ensure!(
            node.inputs
                .get(start..start + arg.fields.len())
                .is_some_and(|inputs| {
                    inputs
                        .iter()
                        .zip(&arg.fields)
                        .all(|(p, f)| p.id == format!("{}.{}", arg.name, f.id) && p.ty == f.ty)
                }),
            "Изменился порядок, имя или тип полей аргумента {} для {symbol}",
            arg.name
        );
    }
    if item.owner.is_some() {
        let declared = item.receiver.as_ref().map_or(0, |r| r.fields.len())
            + item.records.iter().map(|a| a.fields.len()).sum::<usize>();
        ensure!(
            node.inputs.iter().filter(|p| p.id.contains('.')).count() == declared,
            "Изменилась структура входов {symbol}"
        );
    }
    Ok(())
}

pub(crate) fn normalize_entry<'a>(package: &str, s: &'a str) -> &'a str {
    s.strip_prefix(&format!("{}::", package.replace('-', "_")))
        .unwrap_or(s)
}
fn merge(l: &mut Lifted, mut extra: Lifted) {
    let new: BTreeSet<_> = extra
        .schema
        .nodes
        .iter()
        .filter(|n| l.schema.node(&n.id).is_none())
        .map(|n| n.id.clone())
        .collect();
    l.schema
        .nodes
        .extend(extra.schema.nodes.drain(..).filter(|n| new.contains(&n.id)));
    l.locations.extend(
        extra
            .locations
            .into_iter()
            .filter(|x| new.contains(&x.node)),
    );
    l.expressions.extend(
        extra
            .expressions
            .into_iter()
            .filter(|x| new.contains(&x.node)),
    );
    l.diagnostics.extend(
        extra
            .diagnostics
            .into_iter()
            .filter(|x| new.contains(&x.node)),
    );
    if l.symbols.is_empty() {
        l.symbols = extra.symbols;
    }
}

pub fn rename_calls(op: &mut String, args: &mut [Expr], mapping: &BTreeMap<String, String>) {
    if let Some(target) = op.strip_prefix("call:")
        && let Some(id) = mapping.get(target)
    {
        *op = format!("call:{id}");
    }
    for arg in args {
        if let Expr::Op { op, args } = arg {
            rename_calls(op, args, mapping);
        }
    }
}

impl Workspace {
    pub(crate) fn resolve(&self, name: &str) -> Result<&Symbol> {
        let local = normalize_entry(&self.view.project, name);
        let mut symbols = self
            .view
            .symbols
            .iter()
            .filter(|s| s.id == name || s.id == local);
        let symbol = symbols
            .next()
            .with_context(|| format!("Не найдена реализация {name}"))?;
        ensure!(symbols.next().is_none(), "Неоднозначная привязка {name}");
        Ok(symbol)
    }
    pub fn open(root: &Path, entry: &str) -> Result<Self> {
        Self::new(read_files(root)?, entry)
    }
    pub fn new(files: FileMap, entry: &str) -> Result<Self> {
        let model = schema_from(&files)?;
        Self::from(files, model, entry)
    }
    pub fn from(files: FileMap, declared: Option<Schema>, entry: &str) -> Result<Self> {
        Self::build(files, declared, entry, true)
    }
    pub(crate) fn analyze(root: &Path, entry: &str) -> Result<Self> {
        let files = read_files(root)?;
        let model = schema_from(&files)?;
        Self::build(files, model, entry, false)
    }
    pub(crate) fn build(
        files: FileMap,
        declared: Option<Schema>,
        entry: &str,
        record_expressions: bool,
    ) -> Result<Self> {
        let project = package(&files).unwrap_or_else(|| "workspace".into());
        let stored = files.contains_key(MODEL);
        let index = files
            .keys()
            .any(|k| k.ends_with(".rs"))
            .then(|| Index::new(&files));
        let local = |name: &str| {
            let short = normalize_entry(&project, name);
            if name != short
                && index
                    .as_ref()
                    .is_some_and(|i| i.symbols().iter().any(|s| s.id == name))
            {
                name.to_owned()
            } else {
                short.to_owned()
            }
        };
        let id = local(entry);
        let mut chosen = if declared.as_ref().is_some_and(|s| s.node(entry).is_some()) {
            entry
        } else {
            id.as_str()
        };
        if chosen.is_empty()
            && let Some(s) = &declared
        {
            chosen = &s.entry;
        }
        let original = declared
            .as_ref()
            .and_then(|s| s.node(chosen))
            .map(Node::symbol)
            .unwrap_or(chosen);
        let original = local(original);
        let original = original.as_str();
        let mut lifted = Lifted {
            schema: Schema {
                entry: original.into(),
                ..Schema::default()
            },
            symbols: vec![],
            locations: vec![],
            expressions: vec![],
            diagnostics: vec![],
        };
        if let Some(index) = &index {
            if declared
                .as_ref()
                .is_some_and(|s| s.node(chosen).is_some_and(|n| n.kind == "trace"))
            {
                lifted.symbols = index.symbols().to_vec();
            } else {
                match index.lift_with_spans(original, record_expressions) {
                    Ok(l) => lifted = l,
                    Err(e) if declared.is_none() && !chosen.is_empty() => return Err(e),
                    Err(e) => {
                        lifted.diagnostics.push(Diagnostic {
                            node: chosen.into(),
                            message: e.to_string(),
                            span: SourceSpan::default(),
                        });
                        lifted.symbols = index.symbols().to_vec();
                    }
                }
            }
            if let Some(model) = &declared {
                for node in &model.nodes {
                    if node.kind == "trace" {
                        continue;
                    }
                    let symbol = local(node.symbol());
                    let symbol = symbol.as_str();
                    if lifted.schema.node(symbol).is_some() {
                        continue;
                    }
                    match index.lift_with_spans(symbol, record_expressions) {
                        Ok(p) => merge(&mut lifted, p),
                        Err(e) => lifted.diagnostics.push(Diagnostic {
                            node: node.id.clone(),
                            message: e.to_string(),
                            span: SourceSpan {
                                file: node
                                    .implementation
                                    .as_ref()
                                    .and_then(|i| i.file.clone())
                                    .unwrap_or_default(),
                                ..Default::default()
                            },
                        }),
                    }
                }
            }
        }
        let mut projection = projection::project(&mut lifted, declared.as_ref());
        // A saved node can retain its own ID across a Rust symbol rename.
        if let Some(d) = &declared {
            let mapping: BTreeMap<_, _> = d
                .nodes
                .iter()
                .map(|n| (local(n.symbol()), n.id.clone()))
                .collect();
            let rename = |id: &mut String| {
                if let Some(s) = mapping.get(id) {
                    id.clone_from(s);
                }
            };
            for n in &mut projection.schema.nodes {
                rename(&mut n.id);
                for b in &mut n.bindings {
                    rename_calls(&mut b.op, &mut b.args, &mapping);
                }
            }
            rename(&mut projection.schema.entry);
            for e in &mut projection.expressions {
                rename(&mut e.node);
            }
            for l in &mut lifted.locations {
                rename(&mut l.node);
            }
            for c in &mut projection.choices {
                rename(&mut c.node);
            }
            for (id, _) in &mut projection.groups {
                rename(id);
            }
            for e in &mut lifted.diagnostics {
                rename(&mut e.node);
            }
            crate::align::rebind(&mut projection, d);
        }
        drop(index);
        let schema = declared.unwrap_or_else(|| projection.schema.clone());
        let mut validation = circuit_execute::validate(&schema);
        validation.retain(|d| schema.node(&d.node).is_none_or(scalar));
        let mut locations = lifted.locations;
        let mut sources: FileMap = locations
            .iter()
            .filter_map(|l| files.get_key_value(&l.function.file))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for n in schema.nodes.iter().filter(|n| !scalar(n)) {
            if let Some(path) = n.implementation.as_ref().and_then(|i| i.file.as_ref())
                && let Some(src) = files.get(path)
            {
                sources.insert(path.clone(), src.clone());
                if n.kind == "trace" {
                    locations.retain(|l| l.node != n.id);
                    projection.schema.nodes.retain(|node| node.id != n.id);
                    lifted.diagnostics.retain(|d| d.node != n.id);
                    match crate::trace::located(src, n.symbol()) {
                        Err(e) => lifted.diagnostics.push(Diagnostic {
                            node: n.id.clone(),
                            message: e.to_string(),
                            span: SourceSpan {
                                file: path.clone(),
                                ..Default::default()
                            },
                        }),
                        Ok((machine, range)) => {
                            let mut offsets = vec![0];
                            offsets.extend(src.match_indices('\n').map(|(i, _)| i + 1));
                            let span = |line: usize, end_line: usize| SourceSpan {
                                file: path.clone(),
                                line,
                                end_line,
                                column: 1,
                                start: offsets.get(line.saturating_sub(1)).copied().unwrap_or(0),
                                end: offsets.get(end_line).map_or(src.len(), |i| i - 1),
                            };
                            let function = span(*range.start(), *range.end());
                            locations.push(Location {
                                node: n.id.clone(),
                                body: function.clone(),
                                function,
                                parameters: vec![],
                            });
                            if record_expressions {
                                projection.expressions.extend(
                                    machine
                                        .states
                                        .iter()
                                        .enumerate()
                                        .map(|(i, s)| ExprLocation {
                                            node: n.id.clone(),
                                            binding: format!("trace:{i}"),
                                            whole: span(s.line, s.line),
                                            path: Default::default(),
                                            operator: None,
                                            parent: None,
                                        }),
                                );
                            }
                            projection.schema.nodes.push(Node {
                                id: n.id.clone(),
                                kind: "trace".into(),
                                implementation: n.implementation.clone(),
                                behavior: Some(serde_json::to_value(machine)?),
                                ..Default::default()
                            });
                        }
                    }
                    continue;
                }
                if !locations.iter().any(|l| l.node == n.id) {
                    let span = SourceSpan {
                        file: path.clone(),
                        start: 0,
                        end: src.len(),
                        line: 1,
                        column: 1,
                        end_line: src.lines().count().max(1),
                    };
                    locations.push(Location {
                        node: n.id.clone(),
                        function: span.clone(),
                        body: span,
                        parameters: vec![],
                    });
                }
                lifted.diagnostics.retain(|d| d.node != n.id);
            }
        }
        let covered: BTreeSet<_> = schema.nodes.iter().map(Node::symbol).collect();
        let uncovered = lifted
            .symbols
            .iter()
            .filter(|s| !covered.contains(s.id.as_str()))
            .map(|s| s.id.clone())
            .collect();
        let view = View {
            project,
            revision: digest(&files),
            stored,
            schema,
            code: projection.schema,
            sources,
            symbols: lifted.symbols,
            locations,
            expressions: projection.expressions,
            diagnostics: lifted.diagnostics,
            choices: projection.choices,
            validation,
            uncovered,
        };
        Ok(Self {
            files,
            raw: lifted.schema,
            view,
            projected_groups: projection.groups,
        })
    }
}
