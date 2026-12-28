//! Conservative reader of rustc's unstable human-readable MIR.
//! Unsupported constructs produce diagnostics and no schema.
use circuit_model::{Binding, Expr, Node, Output, Port, RecordArgument, Schema, Value};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::Command,
};
use syn::spanned::Spanned;
mod variants;
pub use variants::Variant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub symbol: String,
    pub block: Option<usize>,
    pub message: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extraction {
    pub schema: Option<Schema>,
    pub diagnostics: Vec<Diagnostic>,
    pub symbols: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configuration {
    pub release: bool,
    /// None delegates to the selected Cargo profile.
    pub overflow_checks: Option<bool>,
    pub features: Vec<String>,
    pub no_default_features: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Definition {
    pub file: PathBuf,
    pub offset: usize,
    pub name: String,
    pub path: String,
    pub expanded: bool,
    pub def: String,
    pub body: String,
    pub calls: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Build {
    #[serde(default)]
    pub definitions: Option<Vec<Definition>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts_fingerprint: Option<String>,
    #[serde(default = "default_facts_complete", skip_serializing_if = "is_true")]
    pub facts_complete: bool,
    pub mir: String,
    pub rustc: String,
    pub package: String,
    pub package_id: String,
    /// Canonical library source path relative to the supplied project directory.
    pub lib_file: String,
    pub target_name: String,
    /// Platform of the selected Cargo artifact, which may differ from rustc's host.
    #[serde(default)]
    pub target: String,
    pub target_dir: PathBuf,
    #[serde(default)]
    pub dependency_dirs: BTreeSet<PathBuf>,
    #[serde(default)]
    pub config: Configuration,
    /// Snapshot of the rlib reported by Cargo for this library compilation.
    pub rlib: Option<PathBuf>,
}

fn default_facts_complete() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

pub mod process;

pub fn fingerprint_facts(facts: &[serde_json::Value]) -> anyhow::Result<String> {
    let mut facts = facts.to_vec();
    facts.sort_by_key(|value| serde_json::to_string(value).unwrap());
    Ok(blake3::hash(&serde_json::to_vec(&facts)?).to_string())
}

fn rustc_host(version: &str) -> Option<&str> {
    version.lines().find_map(|line| line.strip_prefix("host: "))
}

impl Build {
    pub fn is_host(&self) -> bool {
        rustc_host(&self.rustc) == Some(self.target.as_str())
    }
}

// Cargo's final outputs use <profile>/ for a default build and
// <target>/<profile>/ for an explicit platform, including build.target in config.
fn artifact_platform<'a>(file: &'a Path, profile: &str, version: &'a str) -> Option<&'a str> {
    let dir = file.parent()?;
    if dir.file_name()? != profile {
        return None;
    }
    let prefix = dir.parent()?;
    match prefix.components().count() {
        0 => rustc_host(version),
        1 => prefix.file_name()?.to_str(),
        _ => None,
    }
}

/// Explicitly invokes Cargo, which can execute build scripts and procedural macros.
/// The caller must authorize building the project and supply a separate target directory.
pub fn compile(project: &Path, package: &str, target_dir: &Path) -> anyhow::Result<Build> {
    compile_with(
        project,
        package,
        target_dir,
        &Configuration {
            overflow_checks: Some(true),
            ..Configuration::default()
        },
    )
}

/// Build the selected library and capture MIR and the linked artifact from one
/// Cargo invocation. The library is copied into a per-run directory before
/// returning so a later build in the same target directory cannot replace it.
pub fn compile_with(
    project: &Path,
    package: &str,
    target_dir: &Path,
    config: &Configuration,
) -> anyhow::Result<Build> {
    compile_until(project, package, target_dir, config, None)
}

pub fn compile_until(
    project: &Path,
    package: &str,
    target_dir: &Path,
    config: &Configuration,
    deadline: Option<std::time::Instant>,
) -> anyhow::Result<Build> {
    anyhow::ensure!(
        target_dir.is_absolute(),
        "target directory must be absolute"
    );
    #[derive(Deserialize)]
    struct Metadata {
        packages: Vec<Package>,
        workspace_members: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Package {
        id: String,
        name: String,
        targets: Vec<Target>,
    }
    #[derive(Deserialize)]
    struct Target {
        name: String,
        kind: Vec<String>,
        src_path: PathBuf,
    }

    let project = project.canonicalize()?;
    let metadata = process::output_until(
        Command::new("cargo").current_dir(&project).args([
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--no-deps",
        ]),
        deadline,
    )?;
    anyhow::ensure!(
        metadata.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&metadata.stderr)
    );
    let metadata: Metadata = serde_json::from_slice(&metadata.stdout)?;
    let packages: Vec<_> = metadata
        .packages
        .iter()
        .filter(|p| p.name == package && metadata.workspace_members.contains(&p.id))
        .collect();
    anyhow::ensure!(
        packages.len() == 1,
        "expected one workspace package named {package}, found {}",
        packages.len()
    );
    let selected = packages[0];
    let libraries: Vec<_> = selected
        .targets
        .iter()
        .filter(|t| {
            t.kind.iter().any(|k| {
                matches!(
                    k.as_str(),
                    "lib" | "rlib" | "dylib" | "cdylib" | "staticlib"
                )
            })
        })
        .collect();
    anyhow::ensure!(
        libraries.len() == 1,
        "expected one library target for {package}, found {}",
        libraries.len()
    );
    let library = libraries[0];
    let source = library.src_path.canonicalize()?;
    let relative = source
        .strip_prefix(&project)
        .map_err(|_| anyhow::anyhow!("library source is outside project: {}", source.display()))?;
    let lib_file = relative
        .components()
        .map(|c| {
            c.as_os_str()
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("non-UTF-8 library path"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?
        .join("/");
    let rustc = process::output_until(
        Command::new("rustc").current_dir(&project).arg("-Vv"),
        deadline,
    )?;
    anyhow::ensure!(rustc.status.success(), "rustc version failed");
    std::fs::create_dir_all(target_dir)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let run_dir = target_dir.join(format!("circuit-{nonce}"));
    std::fs::create_dir(&run_dir)?;
    let mir_path = run_dir.join("library.mir");
    let emit = format!("--emit=mir={},link", mir_path.display());
    let mut command = Command::new("cargo");
    command
        .current_dir(&project)
        .args([
            "rustc",
            "--locked",
            "-p",
            &selected.id,
            "--lib",
            "--message-format=json-render-diagnostics",
            "--target-dir",
        ])
        .arg(target_dir);
    if config.release {
        command.arg("--release");
    }
    if config.no_default_features {
        command.arg("--no-default-features");
    }
    if !config.features.is_empty() {
        command.arg("--features").arg(config.features.join(","));
    }
    let driver = std::env::var_os("CIRCUIT_RUSTC");
    if let Some(path) = &driver {
        command
            .env("RUSTC_WORKSPACE_WRAPPER", Path::new(path).canonicalize()?)
            .env("CIRCUIT_FACTS", &run_dir);
    }
    command.args(["--", &emit]);
    if let Some(checks) = config.overflow_checks {
        command.args([
            "-C",
            if checks {
                "overflow-checks=yes"
            } else {
                "overflow-checks=no"
            },
        ]);
    }
    let out = process::output_until(&mut command, deadline)?;
    let messages: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let diagnostics = messages
        .iter()
        .filter_map(|m| m.get("message")?.get("rendered")?.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    anyhow::ensure!(
        out.status.success(),
        "cargo rustc failed: {}\n{}",
        String::from_utf8_lossy(&out.stderr),
        diagnostics
    );
    let artifacts: Vec<_> = messages
        .iter()
        .filter(|m| {
            m["reason"] == "compiler-artifact"
                && m["package_id"] == selected.id
                && m["target"]["name"] == library.name
                && m["target"]["src_path"]
                    .as_str()
                    .is_some_and(|p| Path::new(p).canonicalize().ok().as_ref() == Some(&source))
        })
        .collect();
    anyhow::ensure!(
        artifacts.len() == 1,
        "expected one Cargo artifact for {}::{}, found {}",
        selected.id,
        library.name,
        artifacts.len()
    );
    let files = artifacts[0]["filenames"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("missing Cargo artifact filenames"))?;
    let rustc = String::from_utf8(rustc.stdout)?;
    let base = target_dir.canonicalize()?;
    let profile = if config.release { "release" } else { "debug" };
    let target = files
        .iter()
        .filter_map(|v| v.as_str())
        .find_map(|file| {
            let file = Path::new(file).canonicalize().ok()?;
            artifact_platform(file.strip_prefix(&base).ok()?, profile, &rustc).map(str::to_owned)
        })
        .ok_or_else(|| anyhow::anyhow!("cannot identify the platform of the Cargo artifact"))?;
    let rlibs: Vec<_> = files
        .iter()
        .filter_map(|v| v.as_str())
        .map(PathBuf::from)
        .filter(|p| p.extension().is_some_and(|e| e == "rlib"))
        .collect();
    anyhow::ensure!(rlibs.len() <= 1, "ambiguous rlib artifacts");
    let rlib = if let Some(path) = rlibs.first() {
        let name = path
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("invalid rlib path"))?;
        let snapshot = run_dir.join(name);
        std::fs::copy(path, &snapshot)?;
        Some(snapshot)
    } else {
        None
    };
    let dependency_dirs = messages
        .iter()
        .filter(|m| m["reason"] == "compiler-artifact" && m["package_id"] != selected.id)
        .filter_map(|m| m["filenames"].as_array())
        .flatten()
        .filter_map(|file| file.as_str().map(Path::new))
        .filter(|p| {
            matches!(
                p.extension().and_then(|e| e.to_str()),
                Some("rlib" | "rmeta" | "dylib" | "dll" | "so")
            )
        })
        .filter_map(|p| p.parent().map(Path::to_owned))
        .collect();
    let mut facts_fingerprint = None;
    let mut facts_complete = true;
    let definitions = if driver.is_some() {
        let mut definitions = None;
        let mut facts = Vec::new();
        for entry in std::fs::read_dir(&run_dir)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "jsonl") {
                let selected = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.rsplit_once('-'))
                    .is_some_and(|(name, _)| name == library.name);
                if selected {
                    anyhow::ensure!(definitions.is_none(), "ambiguous rustc output");
                }
                let mut rows = Vec::new();
                for line in std::fs::read_to_string(path)?.lines() {
                    let value: serde_json::Value = serde_json::from_str(line)?;
                    facts.push(value.clone());
                    if !selected || value.get("external").is_some() {
                        continue;
                    }
                    let mut row: Definition = serde_json::from_value(value)?;
                    if let Ok(relative) = row.file.strip_prefix(&project) {
                        row.file = relative.to_owned();
                        rows.push(row);
                    }
                }
                if selected {
                    definitions = Some(rows);
                }
            }
        }
        let defined: BTreeSet<String> = facts
            .iter()
            .filter_map(|row| row.get("def")?.as_str().map(str::to_owned))
            .collect();
        facts_complete = facts.iter().all(|row| {
            row.get("def").and_then(|value| value.as_str()).is_some()
                && row
                    .get("calls")
                    .and_then(|value| value.as_array())
                    .is_some_and(|calls| {
                        calls.iter().all(|call| {
                            call.get("id")
                                .and_then(|value| value.as_str())
                                .is_some_and(|id| defined.contains(id))
                        })
                    })
        });
        facts_fingerprint = Some(fingerprint_facts(&facts)?);
        Some(
            definitions
                .ok_or_else(|| anyhow::anyhow!("missing rustc definitions for {}", library.name))?,
        )
    } else {
        None
    };
    Ok(Build {
        definitions,
        facts_fingerprint,
        facts_complete,
        dependency_dirs,
        mir: std::fs::read_to_string(&mir_path)?,
        rustc,
        target,
        package: package.into(),
        package_id: selected.id.clone(),
        lib_file,
        target_name: library.name.clone(),
        target_dir: target_dir.into(),
        config: config.clone(),
        rlib,
    })
}

#[derive(Clone)]
struct Function {
    name: String,
    standard_ord: BTreeMap<usize, String>,
    error: Option<String>,
    inlined: BTreeSet<String>,
    params: Vec<(String, String)>,
    ret: String,
    locals: BTreeMap<String, String>,
    blocks: BTreeMap<usize, Vec<String>>,
    cleanup: BTreeSet<usize>,
}
// MIR prints function pointer types inside the argument list and source paths
// inside impl names. Find the signature boundary at balanced parentheses.
fn signature(line: &str) -> Option<(&str, &str, &str)> {
    let line = line.strip_prefix("fn ")?;
    for (start, _) in line.match_indices('(') {
        let mut depth = 0usize;
        for (offset, ch) in line[start..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        if let Some(ret) = line[start + offset + 1..].strip_prefix(" -> ") {
                            return Some((&line[..start], &line[start + 1..start + offset], ret));
                        }
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    None
}
fn functions(text: &str, deadline: Option<std::time::Instant>) -> Result<Index, String> {
    let mut index = Index::default();
    let lines = text.lines().collect::<Vec<_>>();
    let mut i = 0;
    let mut ctfe = false;
    while i < lines.len() {
        if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
            return Err("MIR extraction wall-time budget exhausted".into());
        }
        let l = lines[i];
        if l == "// MIR FOR CTFE" {
            ctfe = true;
            i += 1;
            continue;
        }
        let constant = l
            .strip_prefix("const ")
            .and_then(|s| s.strip_suffix(" = {"))
            .and_then(|s| s.rsplit_once(": "))
            .filter(|(name, _)| name.contains("<impl at "));
        if !l.starts_with("fn ") && constant.is_none() {
            i += 1;
            continue;
        }
        if ctfe && l.starts_with("fn ") {
            i += 1;
            while i < lines.len() && lines[i] != "}" {
                i += 1;
            }
            if i == lines.len() {
                return Err("unterminated CTFE function".into());
            }
            ctfe = false;
            i += 1;
            continue;
        }
        let Some((name, args, ret)) = constant
            .map(|(id, ty)| (id, "", ty))
            .or_else(|| signature(l))
        else {
            // A header we cannot interpret is not evidence about any other
            // function. An entry/call to it will fail symbol resolution.
            i += 1;
            while i < lines.len() && lines[i] != "}" {
                i += 1;
            }
            i += 1;
            continue;
        };
        let mut error = None;
        let mut params = Vec::new();
        for arg in split_args(args).into_iter().filter(|s| !s.is_empty()) {
            if let Some((id, ty)) = arg.split_once(": ") {
                params.push((id.into(), ty.into()));
            } else {
                error = Some("invalid argument".into());
            }
        }
        let mut blocks = BTreeMap::new();
        let mut cleanup = BTreeSet::new();
        let mut inlined = BTreeSet::new();
        let mut locals: BTreeMap<String, String> = params.iter().cloned().collect();
        i += 1;
        while i < lines.len() && lines[i] != "}" {
            if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
                return Err("MIR extraction wall-time budget exhausted".into());
            }
            let line = lines[i].trim();
            if line.starts_with("scope ")
                && let Some((_, target)) = line.split_once(" (inlined ")
                && let Some(target) = target.strip_suffix(") {")
            {
                inlined.insert(target.to_owned());
            }
            if let Some(decl) = line.strip_prefix("let ")
                && let Some(decl) = decl.strip_suffix(';')
                && let Some((local, ty)) = decl.trim_start_matches("mut ").split_once(": ")
                && local.starts_with('_')
                && let Some(previous) = locals.insert(local.into(), ty.into())
                && previous != ty
            {
                error = Some(format!("conflicting types for local {local}"));
            }
            let block = line.strip_prefix("bb").and_then(|s| {
                let n = s.strip_suffix(": {")?;
                let (n, is_cleanup) = match n.strip_suffix(" (cleanup)") {
                    Some(n) => (n, true),
                    None => (n, false),
                };
                Some((n.parse::<usize>().ok()?, is_cleanup))
            });
            if let Some((n, is_cleanup)) = block {
                if is_cleanup {
                    cleanup.insert(n);
                }
                let mut body = Vec::new();
                i += 1;
                while i < lines.len() && lines[i].trim() != "}" {
                    if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
                        return Err("MIR extraction wall-time budget exhausted".into());
                    }
                    let s = lines[i].trim();
                    if !s.is_empty() {
                        body.push(s.to_string());
                    }
                    i += 1;
                }
                if blocks.insert(n, body).is_some() {
                    error = Some(format!("duplicate block bb{n}"));
                }
            } else if line.starts_with("bb") {
                error = Some(format!("unsupported block: {line}"));
            }
            i += 1;
        }
        locals
            .entry("_0".into())
            .or_insert_with(|| ret.strip_suffix(" {").unwrap_or(ret).into());
        let function = Function {
            name: name.into(),
            standard_ord: BTreeMap::new(),
            error,
            inlined,
            params,
            ret: ret.strip_suffix(" {").unwrap_or(ret).into(),
            locals,
            blocks,
            cleanup,
        };
        if constant.is_some() {
            index
                .constants
                .entry(name.to_owned())
                .and_modify(|c| *c = None)
                .or_insert(Some(function));
        } else {
            index.functions.push(function);
        }
        i += 1;
    }
    Ok(index)
}
fn split_args(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < s.len() {
        out.push(s[start..].trim())
    }
    out
}
fn op(name: &str, args: Vec<Expr>) -> Expr {
    Expr::op(name, args)
}
fn scalar_type(ty: &str) -> bool {
    matches!(
        ty,
        "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64"
    )
}
fn operand_type<'a>(s: &'a str, f: &'a Function) -> Option<&'a str> {
    let s = s
        .trim()
        .trim_start_matches("copy ")
        .trim_start_matches("move ");
    if let Some(local) = f.locals.get(s) {
        return Some(local);
    }
    if let Some(value) = s.strip_prefix("const ") {
        if matches!(value, "true" | "false") {
            return Some("bool");
        }
        let (number, ty) = value.rsplit_once('_')?;
        number.parse::<i128>().ok()?;
        return Some(ty);
    }
    let field = s.strip_prefix('(')?.strip_suffix(')')?;
    let (place, ty) = field.rsplit_once(": ")?;
    let (base, index) = place.rsplit_once('.')?;
    index.parse::<usize>().ok()?;
    let tuple = f.locals.get(base)?.strip_prefix('(')?.strip_suffix(')')?;
    (split_args(tuple).get(index.parse::<usize>().ok()?) == Some(&ty)).then_some(ty)
}
/// Recognize only rustc's qualified primitive methods and optimized intrinsics.
/// A user function with the same final name must still be resolved as a local call.
fn scalar_method(
    name: &str,
    args: &[&str],
    dst: &str,
    f: &Function,
) -> Result<Option<&'static str>, String> {
    let method = if let Some(rest) = name.strip_prefix("core::num::<impl ") {
        let (ty, method) = rest.split_once(">::").ok_or("invalid primitive method")?;
        let op = match method {
            "saturating_add" => "add_saturating",
            "saturating_sub" => "sub_saturating",
            "saturating_mul" => "mul_saturating",
            "wrapping_add" => "add_wrapping",
            "wrapping_sub" => "sub_wrapping",
            "wrapping_mul" => "mul_wrapping",
            "div_ceil" if !ty.starts_with('i') => "div_ceil",
            _ => return Ok(None),
        };
        (ty, op)
    } else if let Some(rest) = name
        .strip_prefix("std::intrinsics::")
        .or_else(|| name.strip_prefix("core::intrinsics::"))
    {
        let Some((method, ty)) = rest.split_once("::<") else {
            return Ok(None);
        };
        let Some(ty) = ty.strip_suffix('>') else {
            return Ok(None);
        };
        let op = match method {
            "saturating_add" => "add_saturating",
            "saturating_sub" => "sub_saturating",
            _ => return Ok(None),
        };
        (ty, op)
    } else {
        return Ok(None);
    };
    let (ty, op) = method;
    if !scalar_type(ty)
        || args.len() != 2
        || f.locals.get(dst).map(String::as_str) != Some(ty)
        || args.iter().any(|arg| operand_type(arg, f) != Some(ty))
    {
        return Err(format!(
            "inconsistent or unsupported scalar method types for {name}"
        ));
    }
    Ok(Some(op))
}

fn checked_method(
    name: &str,
    args: &[&str],
    dst: &str,
    f: &Function,
) -> Result<Option<(&'static str, String)>, String> {
    let Some(rest) = name.strip_prefix("core::num::<impl ") else {
        return Ok(None);
    };
    let (ty, method) = rest.split_once(">::").ok_or("invalid primitive method")?;
    let operation = match method {
        "checked_add" => "add_exact",
        "checked_sub" => "sub_exact",
        "checked_mul" => "mul_exact",
        "checked_div" => "div",
        "checked_rem" => "rem",
        _ => return Ok(None),
    };
    if !scalar_type(ty)
        || args.len() != 2
        || !f
            .locals
            .get(dst)
            .is_some_and(|t| variants::standard(t, &format!("option::Option<{ty}>")))
        || args.iter().any(|arg| operand_type(arg, f) != Some(ty))
    {
        return Err(format!(
            "inconsistent or unsupported checked method types for {name}"
        ));
    }
    Ok(Some((operation, ty.into())))
}

fn checked_option_parts(value: &Expr, ty: &str) -> Result<(Expr, Expr), String> {
    let Expr::Op { op: name, args } = value else {
        return Err("unknown Option value".into());
    };
    if name == "__then_some" && args.len() == 2 && (scalar_type(ty) || ty == "bool") {
        return Ok((args[0].clone(), args[1].clone()));
    }
    if name == &format!("__some:{ty}") && args.len() == 1 {
        return Ok((Expr::Val(Value::Bool(true)), args[0].clone()));
    }
    if name == &format!("__none:{ty}") && args.is_empty() {
        return Ok((Expr::Val(Value::Bool(false)), scalar_default(ty)?));
    }
    let method = name
        .strip_prefix("__checked:")
        .and_then(|s| s.split_once(':'))
        .filter(|(_, payload)| *payload == ty)
        .map(|(method, _)| method)
        .ok_or("unknown checked Option")?;
    if args.len() != 2 || !scalar_type(ty) {
        return Err("invalid checked Option operands".into());
    }
    let bits: u32 = ty[1..].parse().map_err(|_| "invalid integer type")?;
    let signed = ty.starts_with('i');
    let min = if signed { -(1i128 << (bits - 1)) } else { 0 };
    let max = if signed {
        (1i128 << (bits - 1)) - 1
    } else {
        (1i128 << bits) - 1
    };
    let constant = |n| Expr::Val(Value::integer(ty, n).unwrap());
    let a = args[0].clone();
    let b = args[1].clone();
    let zero = constant(0);
    let lo = constant(min);
    let hi = constant(max);
    let yes = Expr::Val(Value::Bool(true));
    let choose = |condition, then_, else_| op("if", vec![condition, then_, else_]);
    let bin = |name, x, y| op(name, vec![x, y]);
    let positive = bin("gt", b.clone(), zero.clone());
    let negative = bin("lt", b.clone(), zero.clone());
    let (valid, wrapping) = match (method, signed) {
        ("add_exact", false) => (
            bin("le", a.clone(), bin("sub_exact", hi, b.clone())),
            "add_wrapping",
        ),
        ("sub_exact", false) => (bin("ge", a.clone(), b.clone()), "sub_wrapping"),
        ("mul_exact", false) => (
            choose(
                bin("eq", b.clone(), zero),
                yes,
                bin("le", a.clone(), bin("div", hi, b.clone())),
            ),
            "mul_wrapping",
        ),
        ("add_exact", true) => (
            choose(
                positive,
                bin("le", a.clone(), bin("sub_exact", hi, b.clone())),
                choose(
                    negative,
                    bin("ge", a.clone(), bin("sub_exact", lo, b.clone())),
                    yes,
                ),
            ),
            "add_wrapping",
        ),
        ("sub_exact", true) => (
            choose(
                positive,
                bin("ge", a.clone(), bin("add_exact", lo, b.clone())),
                choose(
                    negative,
                    bin("le", a.clone(), bin("add_exact", hi, b.clone())),
                    yes,
                ),
            ),
            "sub_wrapping",
        ),
        ("mul_exact", true) => {
            let zero_case = bin(
                "or",
                bin("eq", a.clone(), zero.clone()),
                bin("eq", b.clone(), zero.clone()),
            );
            let by_a = choose(
                positive.clone(),
                bin("le", a.clone(), bin("div", hi.clone(), b.clone())),
                bin("ge", b.clone(), bin("div", lo.clone(), a.clone())),
            );
            let by_negative_a = choose(
                positive,
                bin("ge", a.clone(), bin("div", lo, b.clone())),
                bin("ge", a.clone(), bin("div", hi, b.clone())),
            );
            (
                choose(
                    zero_case,
                    yes,
                    choose(bin("gt", a.clone(), zero), by_a, by_negative_a),
                ),
                "mul_wrapping",
            )
        }
        _ => return Err("unsupported checked Option operation".into()),
    };
    Ok((valid, bin(wrapping, a, b)))
}

fn option_method_collision(fs: &[Function], method: &str, ty: &str, argument: &str) -> bool {
    let parameter = |s: &str| {
        !s.is_empty() && !scalar_type(s) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    fs.iter().any(|g| {
        if !g.name.starts_with("<impl at ")
            || !g.name.ends_with(&format!("::{method}"))
            || g.params.len() != 2
        {
            return false;
        }
        let receiver = &g.params[0].1;
        let exact = format!("std::option::Option<{ty}>");
        let generic = receiver
            .strip_prefix("std::option::Option<")
            .and_then(|s| s.strip_suffix('>'))
            .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        (receiver == &exact
            && (g.params[1].1 == argument || parameter(&g.params[1].1))
            && (g.ret == ty || parameter(&g.ret)))
            || generic.is_some_and(|receiver_parameter| {
                parameter(receiver_parameter)
                    && (g.ret == ty || parameter(&g.ret))
                    && (g.params[1].1 == argument || parameter(&g.params[1].1))
            })
    })
}
fn operand(s: &str, env: &BTreeMap<String, Expr>) -> Result<Expr, String> {
    let s = s
        .trim()
        .trim_start_matches("copy ")
        .trim_start_matches("move ");
    if let Some(v) = env.get(s) {
        return Ok(v.clone());
    }
    if let Some(v) = s.strip_prefix("const ") {
        if v == "true" || v == "false" {
            return Ok(Expr::Val(Value::Bool(v == "true")));
        }
        if let Some((ty, bound)) = v.split_once("::")
            && scalar_type(ty)
            && matches!(bound, "MIN" | "MAX")
        {
            let n = match (ty, bound) {
                ("u8", "MAX") => u8::MAX as i128,
                ("u16", "MAX") => u16::MAX as i128,
                ("u32", "MAX") => u32::MAX as i128,
                ("u64", "MAX") => u64::MAX as i128,
                ("i8", "MAX") => i8::MAX as i128,
                ("i16", "MAX") => i16::MAX as i128,
                ("i32", "MAX") => i32::MAX as i128,
                ("i64", "MAX") => i64::MAX as i128,
                ("i8", "MIN") => i8::MIN as i128,
                ("i16", "MIN") => i16::MIN as i128,
                ("i32", "MIN") => i32::MIN as i128,
                ("i64", "MIN") => i64::MIN as i128,
                _ => 0,
            };
            return Value::integer(ty, n)
                .map(Expr::Val)
                .ok_or_else(|| format!("unsupported constant {v}"));
        }
        if let Some((n, ty)) = v.rsplit_once('_')
            && let Ok(n) = n.parse::<i128>()
        {
            return Value::integer(ty, n)
                .map(Expr::Val)
                .ok_or_else(|| format!("unsupported literal {v}"));
        }
    }
    if let Some(inner) = s.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        if let Some((local, ty)) = inner
            .strip_prefix('(')
            .and_then(|s| s.split_once(" as Continue).0: "))
        {
            return match env.get(local) {
                Some(Expr::Op { op: name, args })
                    if name == &format!("__continue:{ty}") && args.len() == 1 =>
                {
                    Ok(args[0].clone())
                }
                _ => Err("cannot prove Continue variant for projection".into()),
            };
        }
        if let Some(base) = inner.strip_suffix(" as Some") {
            return match operand(base, env)? {
                Expr::Op { op: name, args } if name.starts_with("__some:") && args.len() == 1 => {
                    Ok(op(&name.replacen("__some:", "__variant_some:", 1), args))
                }
                _ => Err("cannot prove Some variant for projection".into()),
            };
        }
        if let Some((field, ty)) = inner.rsplit_once(": ")
            && let Some((base, index)) = field.rsplit_once('.')
        {
            let base = operand(base, env)?;
            if let Expr::Op { op: name, args } = &base
                && let Some(payload_ty) = name.strip_prefix("__variant_some:")
            {
                if index != "0" || ty != payload_ty || args.len() != 1 {
                    return Err("Option payload projection type or index mismatch".into());
                }
                return Ok(args[0].clone());
            }
            if let Expr::Op { op: name, args } = &base
                && let Some(metadata) = name.strip_prefix("__struct:")
            {
                let index = index
                    .parse::<usize>()
                    .map_err(|_| "invalid struct field index")?;
                let field_ty = metadata
                    .split('|')
                    .nth(index + 1)
                    .and_then(|field| field.split_once('=').map(|(_, ty)| ty));
                if field_ty != Some(ty) {
                    return Err("struct field type or index mismatch".into());
                }
                return args
                    .get(index)
                    .cloned()
                    .ok_or_else(|| "missing struct field".into());
            }
            if let Expr::Op { op: name, args } = &base
                && name == "tuple"
                && let Ok(index) = index.parse::<usize>()
                && let Some(value) = args.get(index)
            {
                return Ok(value.clone());
            }
            return Ok(op(&format!("field:{index}"), vec![base]));
        }
        let args = split_args(inner)
            .into_iter()
            .map(|a| operand(a, env))
            .collect::<Result<Vec<_>, _>>()?;
        if args.len() > 1 {
            return Ok(op("tuple", args));
        }
    }
    Err(format!("unsupported operand {s}"))
}
fn rhs(s: &str, env: &BTreeMap<String, Expr>) -> Result<Expr, String> {
    if let Some((name, args)) = s.split_once('(')
        && !name.is_empty()
        && !name.contains(' ')
        && s.ends_with(')')
    {
        let name = match name {
            "Lt" => "lt",
            "Le" => "le",
            "Gt" => "gt",
            "Ge" => "ge",
            "Eq" => "eq",
            "Ne" => "ne",
            "BitAnd" => "bitand",
            "BitOr" => "bitor",
            "BitXor" => "bitxor",
            "AddWithOverflow" => "checked_add",
            "SubWithOverflow" => "checked_sub",
            "MulWithOverflow" => "checked_mul",
            "Add" => "add_wrapping",
            "Sub" => "sub_wrapping",
            "Mul" => "mul_wrapping",
            "Div" => return Err("division requires explicit panic semantics".into()),
            "Rem" => return Err("remainder requires explicit panic semantics".into()),
            "Shl" => return Err("shift requires explicit bounds semantics".into()),
            "Shr" => return Err("shift requires explicit bounds semantics".into()),
            "Not" => "not",
            _ => return Err(format!("unsupported MIR operation {name}")),
        };
        return Ok(op(
            name,
            split_args(&args[..args.len() - 1])
                .into_iter()
                .map(|a| operand(a, env))
                .collect::<Result<_, _>>()?,
        ));
    }
    operand(s, env)
}

fn bb(s: &str) -> Result<usize, String> {
    s.trim()
        .strip_prefix("bb")
        .and_then(|x| x.parse().ok())
        .ok_or_else(|| format!("invalid target {s}"))
}
fn is_bool(e: &Expr, f: &Function, fs: &[Function]) -> bool {
    match e {
        Expr::Val(Value::Bool(_)) => true,
        Expr::Ref(id) => id
            .strip_prefix("arg")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|i| f.params.get(i))
            .is_some_and(|(_, ty)| ty == "bool"),
        Expr::Op { op, args } => match op.as_str() {
            "lt" | "le" | "gt" | "ge" | "eq" | "ne" => true,
            "not" => args.first().is_some_and(|a| is_bool(a, f, fs)),
            "if" => args.len() == 3 && is_bool(&args[1], f, fs) && is_bool(&args[2], f, fs),
            name if name.starts_with("call:") => {
                fs.iter().any(|g| g.name == name[5..] && g.ret == "bool")
            }
            name if name.starts_with("field:") => {
                let index = name[6..].parse::<usize>().ok();
                let tuple = args.first();
                match (index, tuple) {
                    (Some(i), Some(Expr::Op { op, args })) if op == "tuple" => {
                        args.get(i).is_some_and(|a| is_bool(a, f, fs))
                    }
                    (Some(i), Some(Expr::Op { op, .. })) if op.starts_with("call:") => fs
                        .iter()
                        .find(|g| g.name == op[5..])
                        .and_then(|g| g.ret.strip_prefix('('))
                        .and_then(|s| s.strip_suffix(')'))
                        .and_then(|s| split_args(s).get(i).copied())
                        .is_some_and(|t| t == "bool"),
                    _ => false,
                }
            }
            _ => false,
        },
        _ => false,
    }
}
// Name scalar computations before copying environments across branches.
struct Context {
    bindings: Vec<Binding>,
    result_shape: Option<String>,
    variant_result: bool,
    option_try: bool,
    methods: BTreeMap<String, String>,
    state: Option<String>,
    deadline: Option<std::time::Instant>,
}
fn scalar_default(ty: &str) -> Result<Expr, String> {
    if ty == "bool" {
        return Ok(Expr::Val(Value::Bool(false)));
    }
    Value::integer(ty, 0)
        .map(Expr::Val)
        .ok_or_else(|| format!("unsupported state result {ty}"))
}
fn state_fields<'a>(place: &str, env: &'a BTreeMap<String, Expr>) -> Result<&'a [Expr], String> {
    match env.get(place) {
        Some(Expr::Op { op, args }) if op.starts_with("__struct:") => Ok(args),
        _ => Err("missing state of exclusive receiver".into()),
    }
}
fn state_result(
    place: &str,
    env: &BTreeMap<String, Expr>,
    f: &Function,
    panic: bool,
) -> Result<Expr, String> {
    let mut values = vec![Expr::Val(Value::Bool(panic))];
    if let Some(shape) = Variant::returned(f) {
        values.extend(if panic {
            shape
                .ports()
                .iter()
                .map(|p| scalar_default(&p.ty))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            shape.project(env.get("_0").ok_or("uninitialized return")?)?
        });
    } else if f.ret != "()" {
        values.push(if panic {
            scalar_default(&f.ret)?
        } else {
            env.get("_0").cloned().ok_or("uninitialized return")?
        });
    }
    values.extend_from_slice(state_fields(place, env)?);
    Ok(op("tuple", values))
}
fn written_field<'a>(dst: &'a str, place: &str) -> Option<(usize, &'a str)> {
    let field = dst
        .strip_prefix('(')?
        .strip_prefix(place)?
        .strip_prefix('.')?
        .strip_suffix(')')?;
    let (index, ty) = field.split_once(": ")?;
    Some((index.parse().ok()?, ty))
}
impl Context {
    fn check_time(&self) -> Result<(), String> {
        if self
            .deadline
            .is_some_and(|d| std::time::Instant::now() >= d)
        {
            Err("MIR extraction wall-time budget exhausted".into())
        } else {
            Ok(())
        }
    }
    fn excludes(&self, path: Option<&Expr>, test: &Expr) -> bool {
        let resolve = |expr: &Expr| -> Option<Expr> {
            if let Expr::Ref(id) = expr {
                let i = id.strip_prefix("__mir")?.parse::<usize>().ok()?;
                self.bindings
                    .get(i)
                    .filter(|b| &b.id == id)
                    .map(Binding::expr)
            } else {
                Some(expr.clone())
            }
        };
        let Some(expr) = path.and_then(resolve) else {
            return false;
        };
        // In a chain of checked operations rustc can emit another unchecked
        // operation under p && !flag, with flag itself only computed under p.
        let (prefix, last) = match &expr {
            Expr::Op { op, args } if op == "and" && args.len() == 2 => {
                (Some(&args[0]), resolve(&args[1]))
            }
            _ => (None, Some(expr.clone())),
        };
        let Some(Expr::Op { op, args }) = last else {
            return false;
        };
        if op != "not" || args.len() != 1 {
            return false;
        }
        let flag = resolve(&args[0]);
        flag.as_ref() == Some(test)
            || matches!(flag,Some(Expr::Op{op,args}) if op=="if" && args.len()==3 && prefix==Some(&args[0]) && &args[1]==test && args[2]==Expr::Val(Value::Bool(false)))
    }
    fn bind(&mut self, expr: Expr, ty: &str, path: Option<&Expr>) -> Expr {
        if matches!(expr, Expr::Ref(_) | Expr::Val(_)) {
            return expr;
        }
        let expr = if let Some(path) = path {
            let default = if ty == "bool" {
                Value::Bool(false)
            } else {
                Value::integer(ty, 0).expect("supported scalar type")
            };
            op("if", vec![path.clone(), expr, Expr::Val(default)])
        } else {
            expr
        };
        let id = format!("__mir{}", self.bindings.len());
        self.bindings.push(Binding::new(&id, expr));
        Expr::var(id)
    }
}
#[derive(Clone)]
struct Frame {
    block: usize,
    env: BTreeMap<String, Expr>,
    guards: Vec<Expr>,
    seen: BTreeSet<usize>,
    path: Option<Expr>,
}
#[derive(Clone)]
struct OptionSplit {
    local: String,
    ty: String,
    payload: Expr,
    case_some: bool,
    flow: bool,
}
impl OptionSplit {
    fn refine(&self, frame: &mut Frame, some: bool) {
        let (active, inactive) = if self.flow {
            ("__continue", "__break")
        } else {
            ("__some", "__none")
        };
        let value = if some {
            op(&format!("{active}:{}", self.ty), vec![self.payload.clone()])
        } else {
            op(&format!("{inactive}:{}", self.ty), vec![])
        };
        frame.env.insert(self.local.clone(), value);
    }
}
enum BlockResult {
    Return(Expr),
    Next(Frame),
    ExitIf {
        test: Expr,
        value: Expr,
        next: Frame,
    },
    Fork {
        cases: Vec<(Expr, usize)>,
        other: usize,
        frame: Frame,
        option: Option<OptionSplit>,
    },
}
fn path_and(ctx: &mut Context, path: Option<&Expr>, condition: Expr) -> Expr {
    let expression = match path {
        Some(path) => op("and", vec![path.clone(), condition]),
        None => condition,
    };
    ctx.bind(expression, "bool", None)
}
fn unsigned_flag(kind: &str, args: &[Expr]) -> Option<Expr> {
    let [a, b] = args else { return None };
    match kind {
        "add_wrapping" => Some(op("lt", vec![op(kind, args.to_vec()), a.clone()])),
        "sub_wrapping" => Some(op("lt", vec![a.clone(), b.clone()])),
        _ => None,
    }
}
fn has_internal_value(e: &Expr) -> bool {
    match e {
        Expr::Op { op, args } => op.starts_with("__") || args.iter().any(has_internal_value),
        _ => false,
    }
}
fn run_block(
    f: &Function,
    fs: &[Function],
    frame: Frame,
    ctx: &mut Context,
) -> Result<BlockResult, (usize, String)> {
    let Frame {
        mut block,
        mut env,
        mut guards,
        mut seen,
        mut path,
    } = frame;
    {
        let err = move |s: String| (block, s);
        ctx.check_time().map_err(err)?;
        if !seen.insert(block) {
            return Err(err("loop requires an invariant".into()));
        }
        if f.cleanup.contains(&block) {
            return Err(err("cleanup requires an effect model".into()));
        }
        let body = f
            .blocks
            .get(&block)
            .ok_or_else(|| err("missing block".into()))?;
        for line in body {
            if line.contains("unwind: ") || line.contains("unwind terminate") {
                return Err(err("unwind cleanup requires an effect model".into()));
            }
            if let Some(local) = line
                .strip_prefix("StorageLive(")
                .or_else(|| line.strip_prefix("StorageDead("))
                .and_then(|s| s.strip_suffix(");"))
                && local.starts_with('_')
                && local[1..].chars().all(|c| c.is_ascii_digit())
            {
                // Storage markers carry no observable effect for our scalar/tuple subset.
                // Forget the old value so malformed MIR cannot read a dead local.
                env.remove(local);
                continue;
            }
            if line == "return;" {
                if let Some(place) = &ctx.state {
                    if !guards.is_empty() {
                        return Err(err("unmodelled effect before return".into()));
                    }
                    return Ok(BlockResult::Return(
                        state_result(place, &env, f, false).map_err(err)?,
                    ));
                }
                let result = env
                    .get("_0")
                    .cloned()
                    .ok_or_else(|| err("uninitialized return".into()))?;
                let result = if ctx.variant_result
                    && let Some(shape) = Variant::returned(f)
                {
                    op("tuple", shape.project(&result).map_err(err)?)
                } else if let Some(shape) = &ctx.result_shape {
                    match result {
                        Expr::Op { op: tag, args } if tag == *shape => op("tuple", args),
                        _ => {
                            return Err(err(
                                "returned structure does not match its declared fields".into(),
                            ));
                        }
                    }
                } else {
                    result
                };
                if guards.is_empty() {
                    return Ok(BlockResult::Return(result));
                }
                let mut args = vec![result];
                args.extend(guards);
                return Ok(BlockResult::Return(op("field:0", vec![op("tuple", args)])));
            }
            if let Some(target) = line
                .strip_prefix("goto -> ")
                .and_then(|s| s.strip_suffix(';'))
            {
                block = bb(target).map_err(err)?;
                return Ok(BlockResult::Next(Frame {
                    block,
                    env,
                    guards,
                    seen,
                    path,
                }));
            }
            if let Some(rest) = line.strip_prefix("switchInt(") {
                let (cond, targets) = rest
                    .split_once(") -> [")
                    .ok_or_else(|| err("invalid switch".into()))?;
                let targets = targets
                    .strip_suffix("];")
                    .ok_or_else(|| err("invalid switch targets".into()))?;
                let ty = operand_type(cond, f);
                let mut cases = Vec::new();
                let mut other = None;
                for item in targets.split(", ") {
                    let (key, dst) = item
                        .split_once(": ")
                        .ok_or_else(|| err("invalid switch target".into()))?;
                    if key == "otherwise" {
                        if other.replace(bb(dst).map_err(err)?).is_some() {
                            return Err(err("duplicate switch default".into()));
                        }
                    } else {
                        let key = key
                            .parse::<u128>()
                            .map_err(|_| err("invalid switch value".into()))?;
                        if cases.iter().any(|(n, _)| *n == key) {
                            return Err(err("duplicate switch value".into()));
                        }
                        cases.push((key, bb(dst).map_err(err)?));
                    }
                }
                let expr = operand(cond, &env).map_err(err)?;
                if let Expr::Op { op: name, args } = &expr
                    && let Some(metadata) = name.strip_prefix("__discriminant:")
                {
                    let (ty, local) = metadata
                        .split_once(':')
                        .ok_or_else(|| err("invalid Option discriminant".into()))?;
                    if operand_type(cond, f) != Some("isize")
                        || args.len() != 3
                        || env.get(local) != Some(&args[2])
                        || cases.is_empty()
                        || cases.len() > 2
                        || cases.iter().any(|(key, _)| *key > 1)
                    {
                        return Err(err("invalid or stale Option discriminant".into()));
                    }
                    let (key, dst) = cases[0];
                    let default = if cases.len() == 2 {
                        if cases[1].0 == key
                            || !f
                                .blocks
                                .get(&other.ok_or_else(|| err("missing otherwise".into()))?)
                                .is_some_and(|lines| lines.len() == 1 && lines[0] == "unreachable;")
                        {
                            return Err(err("invalid Option discriminant default".into()));
                        }
                        cases[1].1
                    } else {
                        other.ok_or_else(|| err("missing otherwise".into()))?
                    };
                    // Option::Some is 1, ControlFlow::Continue is 0.
                    let flow = matches!(&args[2],Expr::Op{op,..} if op.starts_with("__flow:"));
                    let case_some = (key == 1) != flow;
                    let test = if case_some {
                        args[0].clone()
                    } else {
                        op("not", vec![args[0].clone()])
                    };
                    return Ok(BlockResult::Fork {
                        cases: vec![(ctx.bind(test, "bool", None), dst)],
                        other: default,
                        frame: Frame {
                            block,
                            env,
                            guards,
                            seen,
                            path,
                        },
                        option: Some(OptionSplit {
                            local: local.into(),
                            ty: ty.into(),
                            payload: args[1].clone(),
                            case_some,
                            flow,
                        }),
                    });
                }
                let mut branches = Vec::new();
                for (key, dst) in cases {
                    let test = if ty == Some("bool") || is_bool(&expr, f, fs) {
                        match key {
                            0 => op("not", vec![expr.clone()]),
                            1 => expr.clone(),
                            _ => return Err(err("invalid boolean switch value".into())),
                        }
                    } else {
                        let ty = ty
                            .filter(|t| scalar_type(t))
                            .ok_or_else(|| err("unsupported switch type".into()))?;
                        let bits = ty[1..]
                            .parse::<u32>()
                            .map_err(|_| err("invalid switch type".into()))?;
                        let limit = 1u128 << bits;
                        if key >= limit {
                            return Err(err("switch value out of range".into()));
                        }
                        let value = if ty.starts_with('i') && key >= limit / 2 {
                            key as i128 - limit as i128
                        } else {
                            key as i128
                        };
                        let value = Value::integer(ty, value)
                            .ok_or_else(|| err("invalid switch value".into()))?;
                        op("eq", vec![expr.clone(), Expr::Val(value)])
                    };
                    branches.push((ctx.bind(test, "bool", None), dst));
                }
                let frame = Frame {
                    block,
                    env,
                    guards,
                    seen,
                    path,
                };
                return Ok(BlockResult::Fork {
                    cases: branches,
                    other: other.ok_or_else(|| err("missing otherwise".into()))?,
                    frame,
                    option: None,
                });
            }
            if line.starts_with("assert(") {
                // Only compiler-generated overflow checks paired with WithOverflow.
                let (head, tail) = line
                    .split_once(" -> [success: ")
                    .ok_or_else(|| err("unsupported assertion".into()))?;
                let cond = head
                    .strip_prefix("assert(!")
                    .and_then(|x| x.split_once(", \"").map(|p| p.0))
                    .ok_or_else(|| err("unsupported assertion condition".into()))?;
                let field = cond
                    .trim()
                    .trim_start_matches("move ")
                    .trim_start_matches("copy ");
                let inner = field
                    .strip_prefix('(')
                    .and_then(|s| s.strip_suffix(')'))
                    .ok_or_else(|| err("expected overflow flag".into()))?;
                let (local, ty) = inner
                    .split_once(": ")
                    .ok_or_else(|| err("invalid flag".into()))?;
                if ty != "bool" || !local.ends_with(".1") {
                    return Err(err("expected overflow flag .1".into()));
                }
                let local = local.trim_end_matches(".1");
                let checked = env
                    .remove(local)
                    .ok_or_else(|| err("unknown overflow temporary".into()))?;
                let Expr::Op { op: kind, args } = checked else {
                    return Err(err("unrecognized overflow check".into()));
                };
                let value = if kind == "tuple" {
                    let Some(Expr::Op {
                        op: mul,
                        args: operands,
                    }) = args.first()
                    else {
                        return Err(err("unrecognized overflow tuple".into()));
                    };
                    let exact = match mul.as_str() {
                        "mul_wrapping" => "mul_exact",
                        "add_wrapping" if unsigned_flag(mul, operands).as_ref() == args.get(1) => {
                            "add_exact"
                        }
                        "sub_wrapping" if unsigned_flag(mul, operands).as_ref() == args.get(1) => {
                            "sub_exact"
                        }
                        _ => return Err(err("unrecognized overflow tuple".into())),
                    };
                    if args.len() != 2 || operands.len() != 2 {
                        return Err(err("invalid overflow tuple".into()));
                    }
                    op(exact, operands.clone())
                } else {
                    let exact = match kind.as_str() {
                        "checked_add" => "add_exact",
                        "checked_sub" => "sub_exact",
                        "checked_mul" => "mul_exact",
                        _ => return Err(err("unrecognized overflow check".into())),
                    };
                    op(exact, args)
                };
                let ty = f
                    .locals
                    .get(local)
                    .and_then(|s| s.strip_prefix('('))
                    .and_then(|s| s.strip_suffix(", bool)"))
                    .filter(|s| scalar_type(s))
                    .ok_or_else(|| err("unsupported checked result type".into()))?;
                if let Some(place) = &ctx.state {
                    let panic = state_result(place, &env, f, true).map_err(err)?;
                    let Expr::Op { op: kind, args } = value else {
                        unreachable!()
                    };
                    let (valid, payload) =
                        checked_option_parts(&op(&format!("__checked:{kind}:{ty}"), args), ty)
                            .map_err(err)?;
                    let valid = ctx.bind(valid, "bool", path.as_ref());
                    env.insert(
                        local.into(),
                        op("tuple", vec![payload, Expr::Val(Value::Bool(false))]),
                    );
                    let block = bb(tail.split(',').next().unwrap_or("")).map_err(err)?;
                    return Ok(BlockResult::ExitIf {
                        test: op("not", vec![valid]),
                        value: panic,
                        next: Frame {
                            block,
                            env,
                            guards,
                            seen,
                            path,
                        },
                    });
                }
                let value = ctx.bind(value, ty, path.as_ref());
                env.insert(
                    local.into(),
                    op("tuple", vec![value, Expr::Val(Value::Bool(false))]),
                );
                let target = tail
                    .split(',')
                    .next()
                    .ok_or_else(|| err("invalid assertion target".into()))?;
                block = bb(target).map_err(err)?;
                return Ok(BlockResult::Next(Frame {
                    block,
                    env,
                    guards,
                    seen,
                    path,
                }));
            }
            if let Some(raw) = line
                .strip_prefix("assume(")
                .and_then(|s| s.strip_suffix(");"))
            {
                if operand(raw, &env).map_err(err)? == Expr::Val(Value::Bool(true)) {
                    continue;
                }
                return Err(err("unproven MIR assumption".into()));
            }
            let (dst, value) = line
                .split_once(" = ")
                .ok_or_else(|| err(format!("unsupported statement {line}")))?;
            if let Some(place) = &ctx.state
                && let Some((index, ty)) = written_field(dst, place)
            {
                let rhs = rhs(
                    value
                        .strip_suffix(';')
                        .ok_or_else(|| err("invalid field write".into()))?,
                    &env,
                )
                .map_err(err)?;
                let place = place.clone();
                let v = ctx.bind(rhs, ty, path.as_ref());
                let Some(Expr::Op { args, .. }) = env.get_mut(&place) else {
                    return Err(err("missing state on write".into()));
                };
                *args
                    .get_mut(index)
                    .ok_or_else(|| err("invalid field write".into()))? = v;
                continue;
            }
            if !dst.starts_with('_') || !dst[1..].chars().all(|c| c.is_ascii_digit()) {
                return Err(err(format!("unsupported place {dst}")));
            }
            if let Some(place) = &ctx.state
                && f.locals.get(dst).is_some_and(|ty| ty == "!")
                && value
                    .strip_prefix("core::panicking::panic(const ")
                    .and_then(|s| s.strip_suffix(") -> unwind continue;"))
                    .is_some_and(|s| syn::parse_str::<syn::LitStr>(s).is_ok())
            {
                return Ok(BlockResult::Return(
                    state_result(place, &env, f, true).map_err(err)?,
                ));
            }
            if let Some((call, targets)) = value.split_once(" -> [return: ") {
                let (name, args) = call
                    .split_once('(')
                    .ok_or_else(|| err("invalid call".into()))?;
                let args = args
                    .strip_suffix(')')
                    .ok_or_else(|| err("invalid call arguments".into()))?;
                let raw_args = split_args(args);
                if let Some(place) = &ctx.state
                    && let Some(target) = ctx.methods.get(name)
                {
                    let place = place.clone();
                    let fields = state_fields(&place, &env).map_err(err)?;
                    let call = op(&format!("call:{target}"), fields.to_vec());
                    let get = |i: usize| op(&format!("field:{i}"), vec![call.clone()]);
                    let panic = ctx.bind(get(0), "bool", path.as_ref());
                    let ty = f
                        .locals
                        .get(dst)
                        .ok_or_else(|| err("unknown method result".into()))?;
                    env.insert(dst.into(), ctx.bind(get(1), ty, path.as_ref()));
                    let Some(Expr::Op { op: tag, args }) = env.get_mut(&place) else {
                        return Err(err("missing state after call".into()));
                    };
                    for (i, (v, field)) in args.iter_mut().zip(tag.split('|').skip(1)).enumerate() {
                        let ty = field
                            .split_once('=')
                            .ok_or_else(|| err("invalid field metadata".into()))?
                            .1;
                        *v = ctx.bind(get(i + 2), ty, path.as_ref());
                    }
                    let value = state_result(&place, &env, f, true).map_err(err)?;
                    block = bb(targets.split(',').next().unwrap_or("")).map_err(err)?;
                    return Ok(BlockResult::ExitIf {
                        test: panic,
                        value,
                        next: Frame {
                            block,
                            env,
                            guards,
                            seen,
                            path,
                        },
                    });
                }
                if matches!(
                    name,
                    "std::intrinsics::cold_path" | "core::intrinsics::cold_path"
                ) && !fs.iter().any(|g| g.name == name)
                    && raw_args.is_empty()
                    && f.locals.get(dst).map(String::as_str) == Some("()")
                    && targets.ends_with("unwind unreachable];")
                {
                    // This intrinsic is solely a branch prediction hint.
                    env.remove(dst);
                    block = bb(targets.split(',').next().unwrap_or("")).map_err(err)?;
                    return Ok(BlockResult::Next(Frame {
                        block,
                        env,
                        guards,
                        seen,
                        path,
                    }));
                }
                let primitive_method = scalar_method(name, &raw_args, dst, f).map_err(err)?;
                let checked_method = checked_method(name, &raw_args, dst, f).map_err(err)?;
                let then_some = name
                    .strip_prefix("core::bool::<impl bool>::then_some::<")
                    .and_then(|s| s.strip_suffix('>'));
                let option_expect = name
                    .strip_prefix("Option::<")
                    .and_then(|s| s.strip_suffix(">::expect"));
                let option_unwrap_or = name
                    .strip_prefix("Option::<")
                    .and_then(|s| s.strip_suffix(">::unwrap_or"));
                let propagation = ctx.option_try && variants::try_call(name);
                if (propagation
                    || checked_method.is_some()
                    || then_some.is_some()
                    || option_expect.is_some()
                    || option_unwrap_or.is_some())
                    && !targets
                        .strip_suffix(", unwind continue];")
                        .or_else(|| targets.strip_suffix(", unwind unreachable];"))
                        .is_some_and(|target| bb(target).is_ok())
                {
                    return Err(err(
                        "unsupported checked arithmetic call target or unwind".into()
                    ));
                }
                if propagation {
                    env.insert(
                        dst.into(),
                        variants::propagate(f, dst, name, &raw_args, &env).map_err(err)?,
                    );
                    block = bb(targets.split(',').next().unwrap_or("")).map_err(err)?;
                    return Ok(BlockResult::Next(Frame {
                        block,
                        env,
                        guards,
                        seen,
                        path,
                    }));
                }
                let args = raw_args
                    .iter()
                    .map(|a| operand(a, &env))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(err)?;
                let primitive_ord = name
                    .strip_prefix('<')
                    .and_then(|s| {
                        [
                            " as Ord>::",
                            " as std::cmp::Ord>::",
                            " as core::cmp::Ord>::",
                        ]
                        .into_iter()
                        .find_map(|separator| s.split_once(separator))
                    })
                    .or_else(|| {
                        ["std::cmp::", "core::cmp::"]
                            .into_iter()
                            .find_map(|prefix| {
                                let rest = name.strip_prefix(prefix)?;
                                let (method, ty) = rest.split_once("::<")?;
                                let ty = ty.strip_suffix('>')?;
                                (method == "min" || method == "max").then_some((ty, method))
                            })
                    })
                    .filter(|(ty, method)| scalar_type(ty) && matches!(*method, "min" | "max"));
                if let Some((ty, _)) = primitive_ord
                    && (raw_args.len() != 2
                        || f.locals.get(dst).map(String::as_str) != Some(ty)
                        || raw_args.iter().any(|arg| operand_type(arg, f) != Some(ty)))
                {
                    return Err(err("inconsistent or unsupported Ord call".into()));
                }
                if let Some((_, method)) = primitive_ord
                    && f.standard_ord.get(&block).map(String::as_str) != Some(method)
                {
                    return Err(err("missing compiler identity for Ord call".into()));
                }
                let expr = if let Some(ty) = then_some {
                    if raw_args.len() != 2
                        || operand_type(raw_args[0], f) != Some("bool")
                        || operand_type(raw_args[1], f) != Some(ty)
                        || !f.locals.get(dst).is_some_and(|t| {
                            variants::standard(t, &format!("option::Option<{ty}>"))
                        })
                    {
                        return Err(err("inconsistent bool::then_some call".into()));
                    }
                    op("__then_some", args)
                } else if let Some((method, ty)) = &checked_method {
                    // An overflowing checked operation returns None. Keep it
                    // symbolic until a consumer establishes what happens to it.
                    op(&format!("__checked:{method}:{ty}"), args)
                } else if let Some(ty) = option_unwrap_or {
                    if !scalar_type(ty)
                        || option_method_collision(fs, "unwrap_or", ty, ty)
                        || raw_args.len() != 2
                        || operand_type(raw_args[0], f)
                            != Some(&format!("std::option::Option<{ty}>"))
                        || operand_type(raw_args[1], f) != Some(ty)
                        || f.locals.get(dst).map(String::as_str) != Some(ty)
                    {
                        return Err(err("ambiguous or unsupported Option::unwrap_or".into()));
                    }
                    let (valid, payload) = checked_option_parts(&args[0], ty).map_err(err)?;
                    op("if", vec![valid, payload, args[1].clone()])
                } else if let Some(ty) = option_expect {
                    // MIR abbreviates Option::expect. Only a local inherent
                    // method with the same receiver and signature can collide.
                    if !scalar_type(ty)
                        || option_method_collision(fs, "expect", ty, "&str")
                        || raw_args.len() != 2
                        || operand_type(raw_args[0], f)
                            != Some(&format!("std::option::Option<{ty}>"))
                        || operand_type(raw_args[1], f) != Some("&str")
                        || f.locals.get(dst).map(String::as_str) != Some(ty)
                        || !matches!(&args[1], Expr::Op { op, args } if op == "__str" && args.is_empty())
                    {
                        return Err(err("ambiguous or unsupported Option::expect".into()));
                    }
                    match &args[0] {
                        Expr::Op { op: name, args }
                            if name == &format!("__checked:add_exact:{ty}")
                                || name == &format!("__checked:sub_exact:{ty}")
                                || name == &format!("__checked:mul_exact:{ty}")
                                || name == &format!("__checked:div:{ty}")
                                || name == &format!("__checked:rem:{ty}") =>
                        {
                            let operation = name.split(':').nth(1).unwrap();
                            op(operation, args.clone())
                        }
                        Expr::Op { op: name, args } if name == &format!("__some:{ty}") => args
                            .first()
                            .cloned()
                            .ok_or_else(|| err("missing Some payload".into()))?,
                        _ => return Err(err("cannot prove Option::expect receiver".into())),
                    }
                } else if let Some(target) = ctx.methods.get(name) {
                    let [
                        Expr::Op {
                            op: record,
                            args: fields,
                        },
                    ] = args.as_slice()
                    else {
                        return Err(err("missing method receiver".into()));
                    };
                    if !record.starts_with("__struct:") {
                        return Err(err("invalid method receiver".into()));
                    }
                    op(&format!("call:{target}"), fields.clone())
                } else if let Some(method) = primitive_method {
                    op(method, args)
                } else if primitive_ord.is_some_and(|(_, m)| m == "min") {
                    op("min", args)
                } else if primitive_ord.is_some_and(|(_, m)| m == "max") {
                    op("max", args)
                } else if fs.iter().any(|x| x.name == name) {
                    if fs.iter().filter(|x| x.name == name).count() != 1 {
                        return Err(err(format!("ambiguous MIR call {name}")));
                    }
                    op(&format!("call:{name}"), args)
                } else {
                    return Err(err(format!("opaque call {name}")));
                };
                // Calls are eager, even if the result is unused.
                let expr = if let Some(ty) = f
                    .locals
                    .get(dst)
                    .filter(|ty| scalar_type(ty) || ty.as_str() == "bool")
                    && checked_method.is_none()
                {
                    ctx.bind(expr, ty, path.as_ref())
                } else {
                    if checked_method.is_none() && then_some.is_none() {
                        guards.push(expr.clone());
                    }
                    expr
                };
                env.insert(dst.into(), expr);
                block = bb(targets.split(',').next().unwrap_or("")).map_err(err)?;
                return Ok(BlockResult::Next(Frame {
                    block,
                    env,
                    guards,
                    seen,
                    path,
                }));
            }
            let value = value
                .strip_suffix(';')
                .ok_or_else(|| err("invalid assignment".into()))?;
            if ctx.option_try && value.starts_with("ControlFlow::<") {
                env.insert(
                    dst.into(),
                    variants::continued(f, dst, value, &env).map_err(err)?,
                );
                continue;
            }
            if ctx.option_try
                && let Some(raw) = value
                    .strip_prefix("Eq(")
                    .and_then(|v| v.strip_suffix(", const 0_isize)"))
                && f.locals.get(dst).is_some_and(|ty| ty == "bool")
                && matches!(operand(raw,&env),Ok(Expr::Op{op,..}) if op=="__none_discriminant")
            {
                env.insert(dst.into(), Expr::Val(Value::Bool(true)));
                continue;
            }
            if let Some(local) = value
                .strip_prefix("discriminant(")
                .and_then(|s| s.strip_suffix(')'))
            {
                if f.locals.get(dst).map(String::as_str) != Some("isize") {
                    return Err(err("invalid Option discriminant destination".into()));
                }
                let declared = f
                    .locals
                    .get(local)
                    .ok_or_else(|| err("unknown discriminant local".into()))?;
                // The inlined residual is zero-sized. Option<!> can only be None.
                if ctx.option_try
                    && variants::standard(declared, "option::Option<!>")
                    && f.inlined
                        .iter()
                        .any(|name| name.ends_with(" as FromResidual<Option<!>>>::from_residual"))
                {
                    env.insert(dst.into(), op("__none_discriminant", vec![]));
                    continue;
                }
                let original = operand(local, &env).map_err(err)?;
                let (ty, valid, payload) = if let Expr::Op { op: name, args } = &original
                    && let Some(ty) = name.strip_prefix("__flow:")
                    && args.len() == 2
                {
                    (ty.to_owned(), args[0].clone(), args[1].clone())
                } else {
                    let ty = variants::option_scalar(declared)
                        .ok_or_else(|| err("unsupported discriminant type".into()))?;
                    let (valid, payload) = checked_option_parts(&original, ty).map_err(err)?;
                    (ty.to_owned(), valid, payload)
                };
                env.insert(
                    dst.into(),
                    op(
                        &format!("__discriminant:{ty}:{local}"),
                        vec![valid, payload, original],
                    ),
                );
                continue;
            }
            if let Some(literal) = value.strip_prefix("const ")
                && syn::parse_str::<syn::LitStr>(literal).is_ok()
                && f.locals.get(dst).map(String::as_str) == Some("&str")
            {
                env.insert(dst.into(), op("__str", vec![]));
                continue;
            }
            // A folded record in optimized MIR prints doubled braces and a
            // single const prefix for the whole value.
            let folded = value
                .strip_prefix("const ")
                .and_then(|v| v.strip_suffix(" }}"))
                .and_then(|v| v.split_once(" {{ "));
            let aggregate = value.strip_suffix(" }").and_then(|v| v.split_once(" { "));
            if let Some((name, fields)) = folded.or(aggregate) {
                let destination = if dst == "_0" && ctx.result_shape.is_some() {
                    Some(f.ret.as_str())
                } else {
                    f.locals.get(dst).map(String::as_str)
                };
                if destination != Some(name) {
                    return Err(err("struct type does not match destination".into()));
                }
                let mut names = BTreeSet::new();
                let mut metadata = name.to_string();
                let mut values = Vec::new();
                for field in split_args(fields) {
                    let (field, raw) = field
                        .split_once(": ")
                        .ok_or_else(|| err("invalid struct field".into()))?;
                    if !names.insert(field) {
                        return Err(err("duplicate struct field".into()));
                    }
                    let constant;
                    let raw = if folded.is_some() {
                        constant = format!("const {raw}");
                        &constant
                    } else {
                        raw
                    };
                    let value = operand(raw, &env).map_err(err)?;
                    let ty = operand_type(raw, f).or_else(|| {
                        let projection=raw.strip_prefix("copy (")?.strip_suffix(')')?;
                        let (place,ty)=projection.rsplit_once(": ")?;
                        let (base,_)=place.rsplit_once('.')?;
                        matches!(env.get(base), Some(Expr::Op{op,..}) if op.starts_with("__struct:")).then_some(ty)
                    }).ok_or_else(|| err("unknown struct field type".into()))?;
                    metadata.push_str(&format!("|{field}={ty}"));
                    values.push(value);
                }
                if values.is_empty() {
                    return Err(err("empty struct unsupported".into()));
                }
                // MIR lists ADT operands in field-index order. Keep the printed
                // names and types as evidence until a projection is resolved.
                env.insert(dst.into(), op(&format!("__struct:{metadata}"), values));
                continue;
            }
            let plain = value.strip_prefix("const ").unwrap_or(value);
            if dst == "_0" && ctx.variant_result && plain.starts_with("Result::<") {
                env.insert(
                    dst.into(),
                    variants::result_constructor(f, value, &env).map_err(err)?,
                );
                continue;
            }
            if let Some(rest) = plain.strip_prefix("Option::<")
                && let Some((ty, variant)) = rest.split_once(">::")
            {
                if !f
                    .locals
                    .get(dst)
                    .is_some_and(|t| variants::standard(t, &format!("option::Option<{ty}>")))
                {
                    return Err(err("Option type does not match destination".into()));
                }
                if variant == "None" {
                    env.insert(dst.into(), op(&format!("__none:{ty}"), vec![]));
                } else if let Some(raw) = variant
                    .strip_prefix("Some(")
                    .and_then(|s| s.strip_suffix(')'))
                {
                    let constant;
                    let raw = if plain != value {
                        constant = format!("const {raw}");
                        &constant
                    } else {
                        raw
                    };
                    if operand_type(raw, f) != Some(ty) {
                        return Err(err("Option payload type mismatch".into()));
                    }
                    env.insert(
                        dst.into(),
                        op(
                            &format!("__some:{ty}"),
                            vec![operand(raw, &env).map_err(err)?],
                        ),
                    );
                } else {
                    return Err(err("unsupported Option variant".into()));
                }
                continue;
            }
            if let Some((raw, cast)) = value.rsplit_once(" as ")
                && let Some(ty) = cast.strip_suffix(" (IntToInt)")
            {
                if ctx.variant_result
                    && ty == "usize"
                    && matches!(operand_type(raw, f), Some("u8" | "u16"))
                    && f.locals.get(dst).map(String::as_str) == Some(ty)
                {
                    env.insert(
                        dst.into(),
                        op("__index", vec![operand(raw, &env).map_err(err)?]),
                    );
                    continue;
                }
                if !scalar_type(ty)
                    || f.locals.get(dst).map(String::as_str) != Some(ty)
                    || !operand_type(raw, f).is_some_and(scalar_type)
                {
                    return Err(err("inconsistent integer cast types".into()));
                }
                env.insert(
                    dst.into(),
                    op(
                        &format!("cast:{ty}"),
                        vec![operand(raw, &env).map_err(err)?],
                    ),
                );
                continue;
            }
            if let Some((name, raw)) = value.strip_suffix(')').and_then(|s| s.split_once('('))
                && let Some(operation @ ("Add" | "Sub" | "Mul")) = name.strip_suffix("WithOverflow")
                && let Some(ty) = f
                    .locals
                    .get(dst)
                    .and_then(|s| s.strip_prefix('(')?.strip_suffix(", bool)"))
                && scalar_type(ty)
                && ty.starts_with('i')
                && f.inlined.contains(&format!(
                    "core::num::<impl {ty}>::checked_{}",
                    operation.to_ascii_lowercase()
                ))
            {
                let raw = split_args(raw);
                if raw.len() != 2 || raw.iter().any(|v| operand_type(v, f) != Some(ty)) {
                    return Err(err("inconsistent signed arithmetic types".into()));
                }
                let args = raw
                    .iter()
                    .map(|v| operand(v, &env))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(err)?;
                let checked = op(
                    &format!("__checked:{}_exact:{ty}", operation.to_ascii_lowercase()),
                    args,
                );
                let (valid, value) = checked_option_parts(&checked, ty).map_err(err)?;
                env.insert(dst.into(), op("tuple", vec![value, op("not", vec![valid])]));
                continue;
            }
            if let Some((name, raw)) = value.strip_suffix(')').and_then(|s| s.split_once('('))
                && matches!(
                    name,
                    "AddWithOverflow" | "SubWithOverflow" | "AddUnchecked" | "SubUnchecked"
                )
            {
                let unchecked = name.ends_with("Unchecked");
                let ty = f.locals.get(dst).map(String::as_str).and_then(|t| {
                    if unchecked {
                        Some(t)
                    } else {
                        t.strip_prefix('(')?.strip_suffix(", bool)")
                    }
                });
                let (kind, method) = if name.starts_with("Add") {
                    ("add_wrapping", "checked_add")
                } else {
                    ("sub_wrapping", "checked_sub")
                };
                if let Some(ty @ ("u8" | "u16" | "u32" | "u64")) = ty
                    && f.inlined
                        .contains(&format!("core::num::<impl {ty}>::{method}"))
                {
                    let raw = split_args(raw);
                    if raw.len() != 2 || raw.iter().any(|v| operand_type(v, f) != Some(ty)) {
                        return Err(err("inconsistent inlined arithmetic types".into()));
                    }
                    let operands = raw
                        .iter()
                        .map(|v| operand(v, &env))
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(err)?;
                    let overflow = unsigned_flag(kind, &operands).unwrap();
                    let wrapped = op(kind, operands);
                    let expr = if unchecked {
                        if !ctx.excludes(path.as_ref(), &overflow) {
                            return Err(err(
                                "unchecked arithmetic lacks matching overflow guard".into()
                            ));
                        }
                        ctx.bind(wrapped, ty, path.as_ref())
                    } else {
                        op("tuple", vec![wrapped, overflow])
                    };
                    env.insert(dst.into(), expr);
                    continue;
                }
            }
            if let Some(args) = value
                .strip_prefix("MulWithOverflow(")
                .and_then(|s| s.strip_suffix(')'))
                && let Some(ty) = f
                    .locals
                    .get(dst)
                    .and_then(|s| s.strip_prefix('('))
                    .and_then(|s| s.strip_suffix(", bool)"))
                && matches!(ty, "u8" | "u16" | "u32" | "u64")
            {
                let raw = split_args(args);
                if raw.len() != 2 || raw.iter().any(|arg| operand_type(arg, f) != Some(ty)) {
                    return Err(err("inconsistent unsigned multiplication types".into()));
                }
                let a = operand(raw[0], &env).map_err(err)?;
                let b = operand(raw[1], &env).map_err(err)?;
                let zero = Expr::Val(Value::integer(ty, 0).unwrap());
                let max = match ty {
                    "u8" => u8::MAX as i128,
                    "u16" => u16::MAX as i128,
                    "u32" => u32::MAX as i128,
                    _ => u64::MAX as i128,
                };
                let max = Expr::Val(Value::integer(ty, max).unwrap());
                let overflow = op(
                    "if",
                    vec![
                        op("eq", vec![b.clone(), zero]),
                        Expr::Val(Value::Bool(false)),
                        op("gt", vec![a.clone(), op("div", vec![max, b.clone()])]),
                    ],
                );
                env.insert(
                    dst.into(),
                    op("tuple", vec![op("mul_wrapping", vec![a, b]), overflow]),
                );
                continue;
            }
            let expr = rhs(value, &env).map_err(err)?;
            if ctx.option_try
                && value.contains(" as Continue).0: ")
                && let Some(ty) = f
                    .locals
                    .get(dst)
                    .filter(|s| scalar_type(s) || s.as_str() == "bool")
                && let Some(guard) = &path
            {
                // A continuation is observable only if reached. Mask its value
                // using the original guard before either cutpoint is substituted.
                let prefix = format!("{}{}", circuit_model::CUT_PREFIX, ctx.bindings.len());
                let active = format!("{prefix}_active");
                let data = format!("{prefix}_value");
                let masked = op(
                    "if",
                    vec![guard.clone(), expr, scalar_default(ty).map_err(err)?],
                );
                ctx.bindings.push(Binding::new(&active, guard.clone()));
                ctx.bindings.push(Binding::new(&data, masked));
                path = Some(Expr::var(active));
                env.insert(dst.to_string(), Expr::var(data));
                continue;
            }
            let expr = if let Some(ty) = f
                .locals
                .get(dst)
                .filter(|ty| scalar_type(ty) || ty.as_str() == "bool")
            {
                ctx.bind(expr, ty, path.as_ref())
            } else {
                expr
            };
            env.insert(dst.into(), expr);
        }
        Err(err("missing terminator".into()))
    }
}

fn extract_paths(
    f: &Function,
    fs: &[Function],
    env: BTreeMap<String, Expr>,
    ctx: &mut Context,
) -> Result<Expr, (usize, String)> {
    enum Work {
        Visit(Frame),
        Merge(Vec<Expr>),
        Done(Expr),
    }
    let mut work = vec![Work::Visit(Frame {
        block: 0,
        env,
        guards: vec![],
        seen: BTreeSet::new(),
        path: None,
    })];
    let mut values = Vec::new();
    while let Some(task) = work.pop() {
        ctx.check_time().map_err(|s| (0, s))?;
        match task {
            Work::Visit(frame) => match run_block(f, fs, frame, ctx)? {
                BlockResult::Return(value) => values.push(value),
                BlockResult::Next(frame) => work.push(Work::Visit(frame)),
                BlockResult::ExitIf {
                    test,
                    value,
                    mut next,
                } => {
                    next.path = Some(path_and(
                        ctx,
                        next.path.as_ref(),
                        op("not", vec![test.clone()]),
                    ));
                    work.push(Work::Merge(vec![test]));
                    work.push(Work::Done(value));
                    work.push(Work::Visit(next));
                }
                BlockResult::Fork {
                    cases,
                    other,
                    frame,
                    option,
                } => {
                    let tests: Vec<_> = cases.iter().map(|(test, _)| test.clone()).collect();
                    let mut remaining = frame.path.clone();
                    let mut branches = Vec::new();
                    for (test, block) in cases {
                        let path = path_and(ctx, frame.path.as_ref(), test.clone());
                        let mut branch = Frame {
                            block,
                            path: Some(path),
                            ..frame.clone()
                        };
                        if let Some(split) = &option {
                            split.refine(&mut branch, split.case_some);
                        }
                        branches.push(branch);
                        remaining = Some(path_and(ctx, remaining.as_ref(), op("not", vec![test])));
                    }
                    let mut otherwise = Frame {
                        block: other,
                        path: remaining,
                        ..frame
                    };
                    if let Some(split) = &option {
                        split.refine(&mut otherwise, !split.case_some);
                    }
                    work.push(Work::Merge(tests));
                    for branch in branches {
                        work.push(Work::Visit(branch));
                    }
                    work.push(Work::Visit(otherwise));
                }
            },
            Work::Done(value) => values.push(value),
            Work::Merge(tests) => {
                for test in tests {
                    let branch = values.pop().expect("branch result");
                    let otherwise = values.pop().expect("default result");
                    values.push(op("if", vec![test, branch, otherwise]));
                }
            }
        }
    }
    values.pop().ok_or((0, "missing function result".into()))
}

// Process acyclic control flow in topological order. At a join, scalar
// locals become conditional bindings, so a shared suffix is visited once.
fn block_order(f: &Function, deadline: Option<std::time::Instant>) -> Option<Vec<usize>> {
    fn successors(body: &[String]) -> Option<Vec<usize>> {
        let line = body.last()?;
        // An impossible enum discriminant has an unreachable successor.
        // It terminates the CFG, but run_block still rejects any live edge to it.
        if matches!(line.as_str(), "return;" | "unreachable;")
            || line.ends_with(" -> unwind continue;")
        {
            return Some(vec![]);
        }
        if let Some(dst) = line
            .strip_prefix("goto -> ")
            .and_then(|s| s.strip_suffix(';'))
        {
            return Some(vec![bb(dst).ok()?]);
        }
        if let Some((_, targets)) = line.split_once(" -> [") {
            let targets = targets.strip_suffix("];")?;
            let mut result = Vec::new();
            for target in targets.split(", ") {
                if target.starts_with("unwind ") {
                    continue;
                }
                let (kind, dst) = target.split_once(": ")?;
                if matches!(kind, "unwind" | "unwind action") {
                    continue;
                }
                if dst.starts_with("bb") {
                    result.push(bb(dst).ok()?);
                } else {
                    return None;
                }
            }
            result.sort_unstable();
            result.dedup();
            return Some(result);
        }
        None
    }
    let mut graph = BTreeMap::new();
    let mut pending = vec![0];
    while let Some(block) = pending.pop() {
        if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
            return None;
        }
        if graph.contains_key(&block) {
            continue;
        }
        let next = successors(f.blocks.get(&block)?)?;
        pending.extend(next.iter().copied());
        graph.insert(block, next);
    }
    let mut incoming: BTreeMap<usize, usize> = graph.keys().map(|b| (*b, 0)).collect();
    for next in graph.values() {
        for dst in next {
            *incoming.get_mut(dst)? += 1;
        }
    }
    let mut ready: std::collections::VecDeque<_> = incoming
        .iter()
        .filter_map(|(b, n)| (*n == 0).then_some(*b))
        .collect();
    let mut order = Vec::new();
    while let Some(block) = ready.pop_front() {
        order.push(block);
        for dst in &graph[&block] {
            let count = incoming.get_mut(dst)?;
            *count -= 1;
            if *count == 0 {
                ready.push_back(*dst);
            }
        }
    }
    (order.len() == graph.len()).then_some(order)
}

fn merge_frames(
    f: &Function,
    mut frames: Vec<Frame>,
    ctx: &mut Context,
) -> Result<Frame, (usize, String)> {
    if frames.len() == 1 {
        return Ok(frames.pop().unwrap());
    }
    let block = frames[0].block;
    let state = ctx.state.clone();
    let mut select = |values: Vec<&Expr>, ty: &str| -> Result<Expr, (usize, String)> {
        if values.iter().all(|v| *v == values[0]) {
            return Ok(values[0].clone());
        }
        let mut merged = (*values.last().unwrap()).clone();
        for (frame, value) in frames.iter().zip(values).rev().skip(1) {
            let Some(path) = &frame.path else {
                return Err((block, "join: missing path condition".into()));
            };
            merged = ctx.bind(
                op("if", vec![path.clone(), value.clone(), merged]),
                ty,
                None,
            );
        }
        Ok(merged)
    };
    let mut env = BTreeMap::new();
    let returning = f
        .blocks
        .get(&block)
        .is_some_and(|body| body.len() == 1 && body[0] == "return;");
    for (local, value) in &frames[0].env {
        // Residuals and discriminants from earlier branches are dead at a
        // bare return. Only the returned value and the post-state are read.
        if returning && local != "_0" && state.as_ref() != Some(local) {
            continue;
        }
        let Some(values) = frames
            .iter()
            .map(|f| f.env.get(local))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if values.iter().all(|v| *v == value) {
            env.insert(local.clone(), value.clone());
            continue;
        }
        if let Some(ty) = f
            .locals
            .get(local)
            .filter(|t| scalar_type(t) || t.as_str() == "bool")
        {
            env.insert(local.clone(), select(values, ty)?);
            continue;
        }
        // Join presence and payload separately, so the next '?' consumes
        // one Option regardless of the number of paths producing it.
        if let Some(ty) = f.locals.get(local).and_then(|s| variants::option_scalar(s)) {
            let parts = values
                .iter()
                .map(|value| checked_option_parts(value, ty))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| (block, format!("join: {e}")))?;
            if returning && local == "_0" {
                let mut live = parts
                    .iter()
                    .zip(&frames)
                    .filter(|((p, _), _)| *p != Expr::Val(Value::Bool(false)));
                if let Some(((Expr::Val(Value::Bool(true)), v), frame)) = live.next()
                    && live.next().is_none()
                    && let Some(path) = &frame.path
                {
                    env.insert(
                        local.clone(),
                        op("__then_some", vec![path.clone(), v.clone()]),
                    );
                    continue;
                }
            }
            let present = select(parts.iter().map(|(p, _)| p).collect(), "bool")?;
            let payload = select(parts.iter().map(|(_, v)| v).collect(), ty)?;
            let merged = match present {
                Expr::Val(Value::Bool(true)) => op(&format!("__some:{ty}"), vec![payload]),
                Expr::Val(Value::Bool(false)) => op(&format!("__none:{ty}"), vec![]),
                _ => op("__then_some", vec![present, payload]),
            };
            env.insert(local.clone(), merged);
            continue;
        }
        // A record keeps its field identity at a join. Sharing each selected
        // scalar prevents the suffix from being expanded once per predecessor.
        if let Expr::Op { op: tag, args } = value
            && let Some(layout) = tag.strip_prefix("__struct:")
            && let Some(rows) = values
                .iter()
                .map(|v| match v {
                    Expr::Op { op, args: row } if op == tag && row.len() == args.len() => Some(row),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
        {
            let types = layout
                .split('|')
                .skip(1)
                .filter_map(|p| p.split_once('=').map(|(_, ty)| ty))
                .collect::<Vec<_>>();
            if types.len() == args.len() && types.iter().all(|ty| scalar_type(ty) || *ty == "bool")
            {
                let mut fields = Vec::with_capacity(args.len());
                for (i, ty) in types.iter().enumerate() {
                    fields.push(select(rows.iter().map(|row| &row[i]).collect(), ty)?);
                }
                env.insert(local.clone(), op(tag, fields));
                continue;
            }
        }
        return Err((
            block,
            "join: non-scalar local requires path exploration".into(),
        ));
    }
    // Preserve eager evaluation of non-scalar calls made on each path.
    for frame in &frames {
        if !frame.guards.is_empty() {
            let mut args = vec![Expr::Val(Value::Bool(true))];
            args.extend(frame.guards.iter().cloned());
            ctx.bind(
                op("field:0", vec![op("tuple", args)]),
                "bool",
                frame.path.as_ref(),
            );
        }
    }
    let mut path = Expr::Val(Value::Bool(false));
    for frame in &frames {
        let Some(p) = &frame.path else {
            return Err((block, "join: missing path condition".into()));
        };
        path = ctx.bind(op("or", vec![path, p.clone()]), "bool", None);
    }
    Ok(Frame {
        block,
        env,
        guards: vec![],
        seen: BTreeSet::new(),
        path: Some(path),
    })
}

fn extract_joined(
    f: &Function,
    fs: &[Function],
    env: BTreeMap<String, Expr>,
    ctx: &mut Context,
    order: &[usize],
) -> Result<Expr, (usize, String)> {
    let mut incoming: BTreeMap<usize, Vec<Frame>> = BTreeMap::new();
    incoming.insert(
        0,
        vec![Frame {
            block: 0,
            env,
            guards: vec![],
            seen: BTreeSet::new(),
            path: None,
        }],
    );
    let mut returns = Vec::new();
    for block in order {
        ctx.check_time().map_err(|s| (*block, s))?;
        let Some(frames) = incoming.remove(block) else {
            continue;
        };
        let mut frame = merge_frames(f, frames, ctx)?;
        frame.seen.clear();
        let path = frame.path.clone();
        match run_block(f, fs, frame, ctx)? {
            BlockResult::Return(value) => {
                let value = if ctx.state.is_none() && (scalar_type(&f.ret) || f.ret == "bool") {
                    ctx.bind(value, &f.ret, path.as_ref())
                } else {
                    value
                };
                returns.push((path, value));
            }
            BlockResult::ExitIf {
                test,
                value,
                mut next,
            } => {
                let exit = path_and(ctx, path.as_ref(), test.clone());
                returns.push((Some(exit), value));
                next.path = Some(path_and(ctx, path.as_ref(), op("not", vec![test])));
                next.seen.clear();
                incoming.entry(next.block).or_default().push(next);
            }
            BlockResult::Next(mut next) => {
                next.seen.clear();
                incoming.entry(next.block).or_default().push(next);
            }
            BlockResult::Fork {
                cases,
                other,
                frame,
                option,
            } => {
                let mut remaining = frame.path.clone();
                for (test, dst) in cases {
                    let path = path_and(ctx, frame.path.as_ref(), test.clone());
                    let mut branch = Frame {
                        block: dst,
                        path: Some(path),
                        seen: BTreeSet::new(),
                        ..frame.clone()
                    };
                    if let Some(split) = &option {
                        split.refine(&mut branch, split.case_some);
                    }
                    incoming.entry(dst).or_default().push(branch);
                    remaining = Some(path_and(ctx, remaining.as_ref(), op("not", vec![test])));
                }
                let mut otherwise = Frame {
                    block: other,
                    path: remaining,
                    seen: BTreeSet::new(),
                    ..frame
                };
                if let Some(split) = &option {
                    split.refine(&mut otherwise, !split.case_some);
                }
                incoming.entry(other).or_default().push(otherwise);
            }
        }
    }
    let Some((_, mut result)) = returns.pop() else {
        return Err((0, "missing function result".into()));
    };
    for (path, value) in returns.into_iter().rev() {
        let Some(path) = path else {
            return Err((0, "missing return path".into()));
        };
        result = op("if", vec![path, value, result]);
        if ctx.state.is_none() && (scalar_type(&f.ret) || f.ret == "bool") {
            result = ctx.bind(result, &f.ret, None);
        }
    }
    Ok(result)
}

fn extract_function(
    f: &Function,
    fs: &[Function],
    env: BTreeMap<String, Expr>,
    ctx: &mut Context,
) -> Result<Expr, (usize, String)> {
    if let Some(order) = block_order(f, ctx.deadline) {
        let checkpoint = ctx.bindings.len();
        match extract_joined(f, fs, env.clone(), ctx, &order) {
            Err((_, message)) if message.starts_with("join:") => ctx.bindings.truncate(checkpoint),
            result => return result,
        }
    }
    extract_paths(f, fs, env, ctx)
}

/// Parse the supported pure subset of human-readable MIR. A failed extraction
/// never returns a partial schema. Each reachable local callee is checked.
pub fn parse(text: &str, entry: &str) -> Extraction {
    parse_with_budget(text, entry, None)
}

/// Parsed once per library snapshot, shared across the selected entry points.
#[derive(Default)]
pub struct Index {
    functions: Vec<Function>,
    constants: BTreeMap<String, Option<Function>>,
}

fn target_pointer_width(target: &str, deadline: Option<std::time::Instant>) -> Result<u32, String> {
    let mut command = Command::new("rustc");
    command.args(["--print", "cfg", "--target", target]);
    let output =
        process::output_until(&mut command, deadline).map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "rustc target configuration failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let width = text
        .lines()
        .find_map(|line| {
            line.strip_prefix("target_pointer_width=\"")?
                .strip_suffix('"')?
                .parse::<u32>()
                .ok()
        })
        .ok_or_else(|| format!("rustc did not report pointer width for {target}"))?;
    if !matches!(width, 32 | 64) {
        return Err(format!("unsupported pointer width {width} for {target}"));
    }
    Ok(width)
}

fn mir_identifier(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn replace_type_tokens(text: &str, replacement: &str) -> String {
    let mut out = String::new();
    let mut copied = 0;
    for (index, _) in text.match_indices("usize") {
        let before = index.checked_sub(1).and_then(|i| text.as_bytes().get(i));
        let after = text.as_bytes().get(index + 5);
        if before.is_some_and(|byte| mir_identifier(*byte))
            || after.is_some_and(|byte| mir_identifier(*byte))
        {
            continue;
        }
        out.push_str(&text[copied..index]);
        out.push_str(replacement);
        copied = index + 5;
    }
    out.push_str(&text[copied..]);
    out
}

fn normalize_header(line: &str, replacement: &str) -> Option<String> {
    let (name, args, ret) = signature(line)?;
    let args = split_args(args)
        .into_iter()
        .map(|arg| {
            if let Some((id, ty)) = arg.split_once(": ") {
                format!("{id}: {}", replace_type_tokens(ty, replacement))
            } else {
                arg.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    let ret = ret.strip_suffix(" {").unwrap_or(ret);
    Some(format!(
        "fn {name}({args}) -> {} {{",
        replace_type_tokens(ret, replacement)
    ))
}

fn normalize_line(line: &str, replacement: &str) -> String {
    if let Some(header) = normalize_header(line, replacement) {
        return header;
    }
    let bytes = line.as_bytes();
    let mut out = String::new();
    let mut copied = 0;
    let mut angle_depth = 0usize;
    let mut paren_depth = 0usize;
    let mut annotation = None;
    let mut quoted = false;
    let mut escaped = false;
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii() {
            if quoted && escaped {
                escaped = false;
            }
            let width = line[i..]
                .chars()
                .next()
                .map_or(1, |character| character.len_utf8());
            i += width;
            continue;
        }
        if quoted {
            if escaped {
                escaped = false;
            } else if bytes[i] == b'\\' {
                escaped = true;
            } else if bytes[i] == b'"' {
                quoted = false;
            }
            i += 1;
            continue;
        }
        if bytes[i] == b'"' {
            quoted = true;
            i += 1;
            continue;
        }
        if line[i..].starts_with("usize") {
            let start = (0..i)
                .rev()
                .find(|&j| !mir_identifier(bytes[j]))
                .map_or(0, |j| j + 1);
            let literal =
                start < i && bytes[start].is_ascii_digit() && bytes[start..i].ends_with(b"_");
            let before = i.checked_sub(1).map(|j| bytes[j]);
            let after = bytes.get(i + 5);
            let boundary = (before.is_none_or(|byte| !mir_identifier(byte)) || literal)
                && after.is_none_or(|byte| !mir_identifier(*byte));
            let prefix = line[..i].trim_end();
            let cast = prefix == "as" || prefix.ends_with(" as");
            let primitive =
                line[i + 5..].starts_with("::MIN") || line[i + 5..].starts_with("::MAX");
            if boundary && (angle_depth > 0 || annotation.is_some() || literal || cast || primitive)
            {
                out.push_str(&line[copied..i]);
                out.push_str(replacement);
                copied = i + 5;
                i += 5;
                continue;
            }
        }
        match bytes[i] {
            b'<' => angle_depth += 1,
            b'>' if angle_depth > 0 && (i == 0 || bytes[i - 1] != b'-') => {
                angle_depth -= 1;
            }
            b'(' => paren_depth += 1,
            b')' => {
                if annotation == Some(paren_depth) {
                    annotation = None;
                }
                paren_depth = paren_depth.saturating_sub(1);
            }
            b';' => annotation = None,
            b':' if i + 1 < bytes.len() && bytes[i + 1] == b' ' => {
                annotation = Some(paren_depth);
                i += 2;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out.push_str(&line[copied..]);
    out
}

fn normalize_target_text(text: &str, replacement: &str) -> String {
    text.split('\n')
        .map(|line| normalize_line(line, replacement))
        .collect::<Vec<_>>()
        .join("\n")
}

fn normalize_target(
    text: &str,
    target: &str,
    deadline: Option<std::time::Instant>,
) -> Result<String, String> {
    let width = target_pointer_width(target, deadline)?;
    let unsigned = if width == 32 { "u32" } else { "u64" };
    Ok(normalize_target_text(text, unsigned))
}

impl Index {
    /// Attach compiler identities to MIR blocks. MIR can print a local trait
    /// as `Ord`, so its spelling alone cannot establish the operation.
    pub fn with_definitions(mut self, definitions: Option<&[Definition]>) -> Self {
        let Some(definitions) = definitions else {
            return self;
        };
        let mut names = BTreeMap::<String, usize>::new();
        for f in &self.functions {
            *names
                .entry(f.name.rsplit("::").next().unwrap().into())
                .or_default() += 1;
        }
        let mut by_name = BTreeMap::<&str, Option<&Definition>>::new();
        for definition in definitions {
            by_name
                .entry(&definition.name)
                .and_modify(|d| *d = None)
                .or_insert(Some(definition));
        }
        for f in &mut self.functions {
            let name = f.name.rsplit("::").next().unwrap();
            if names.get(name) != Some(&1) {
                continue;
            }
            let Some(Some(definition)) = by_name.get(name) else {
                continue;
            };
            if definition.expanded {
                continue;
            }
            for call in &definition.calls {
                if call.get("standard_ord").and_then(|v| v.as_bool()) != Some(true) {
                    continue;
                }
                if let (Some(block), Some(method)) = (
                    call.get("block")
                        .and_then(|v| v.as_u64())
                        .and_then(|v| usize::try_from(v).ok()),
                    call.get("path")
                        .and_then(|v| v.as_str())
                        .and_then(|s| s.rsplit("::").next()),
                ) && matches!(method, "min" | "max")
                {
                    f.standard_ord.insert(block, method.into());
                }
            }
        }
        self
    }

    pub fn new_for_target(
        text: &str,
        target: &str,
        deadline: Option<std::time::Instant>,
    ) -> Result<Self, String> {
        if target.is_empty() {
            return Self::new(text, deadline);
        }
        let normalized = normalize_target(text, target, deadline)?;
        Self::new(&normalized, deadline)
    }

    pub fn new(text: &str, deadline: Option<std::time::Instant>) -> Result<Self, String> {
        functions(text, deadline)
    }

    pub fn for_binding(&self, entry: &str, deadline: Option<std::time::Instant>) -> Extraction {
        self.for_source(entry, "", deadline)
    }

    pub fn for_source(
        &self,
        entry: &str,
        source: &str,
        deadline: Option<std::time::Instant>,
    ) -> Extraction {
        let option_try = source.contains('?')
            && syn::parse_str::<syn::ItemFn>(source).is_ok_and(|f| {
                f.sig.ident == entry.rsplit("::").next().unwrap()
                    && variants::uses_option_try(&f.block)
            });
        extract_selected(
            &self.functions,
            entry,
            deadline,
            None,
            entry.rsplit_once("::").map(|(_, s)| s),
            option_try,
        )
    }

    pub fn method(
        &self,
        entry: &str,
        source_file: &str,
        source: &str,
        deadline: Option<std::time::Instant>,
    ) -> Extraction {
        self.method_with_records(entry, source_file, source, &[], deadline)
    }

    pub fn method_with_records(
        &self,
        entry: &str,
        source_file: &str,
        source: &str,
        records: &[RecordArgument],
        deadline: Option<std::time::Instant>,
    ) -> Extraction {
        extract_method(self, entry, source_file, source, records, deadline)
    }
}

fn failed(entry: &str, message: String) -> Extraction {
    Extraction {
        schema: None,
        diagnostics: vec![Diagnostic {
            symbol: entry.into(),
            block: None,
            message,
        }],
        symbols: vec![],
    }
}

/// Extract a source-bound, simple inherent method from the supplied source
/// snapshot. The file name must match rustc's impl span. Read-only field
/// projections become scalar inputs in declaration order. A by-value
/// receiver must have no drop or write in this MIR.
pub fn parse_method(
    text: &str,
    entry: &str,
    source_file: &str,
    source: &str,
    budget: Option<std::time::Duration>,
) -> Extraction {
    let deadline = budget.and_then(|d| std::time::Instant::now().checked_add(d));
    match Index::new(text, deadline) {
        Ok(index) => index.method(entry, source_file, source, deadline),
        Err(message) => failed(entry, message),
    }
}

fn extract_method(
    index: &Index,
    entry: &str,
    source_file: &str,
    source: &str,
    records: &[RecordArgument],
    deadline: Option<std::time::Instant>,
) -> Extraction {
    let syntax = match syn::parse_file(source) {
        Ok(syntax) => syntax,
        Err(e) => return failed(entry, format!("source parse: {e}")),
    };
    let mut shapes = BTreeMap::new();
    let mut todo = vec![entry.to_owned()];
    while let Some(id) = todo.pop() {
        if shapes.contains_key(&id) {
            continue;
        }
        if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
            return failed(entry, "MIR method graph budget exhausted".into());
        }
        let args = if id == entry { records } else { &[] };
        let shape = match bind_method(index, &id, source_file, &syntax, args, deadline) {
            Ok(shape) => shape,
            Err(msg) => return failed(&id, msg),
        };
        todo.extend(shape.calls.values().cloned());
        shapes.insert(id, shape);
    }
    extract_selected(
        &index.functions,
        entry,
        deadline,
        Some(&shapes),
        None,
        false,
    )
}

fn project_outputs(
    node: &mut Node,
    method: Option<&MethodShape<'_>>,
    variant: Option<Variant<'_>>,
) {
    let mutable = method.is_some_and(|m| m.mutable);
    if let Some(variant) = variant {
        node.outputs = variant.ports();
    } else if !mutable && !method.is_some_and(|m| m.returns_self) {
        return;
    }
    if mutable {
        node.outputs.insert(0, Port::new("panicked", "bool"))
    }
    if let Some(shape) = method.filter(|m| m.mutable || m.returns_self) {
        let prefix = if mutable { "next" } else { "result" };
        for (name, ty) in &shape.fields {
            node.outputs.push(Port::new(format!("{prefix}.{name}"), ty));
        }
    }
    node.results.clear();
    let mut fields =
        if node.bindings.last().is_some_and(|b| {
            b.id == "result" && b.op == "tuple" && b.args.len() == node.outputs.len()
        }) {
            node.bindings.pop().unwrap().args.into_iter()
        } else {
            Vec::new().into_iter()
        };
    for (i, p) in node.outputs.iter().enumerate() {
        let port = if mutable {
            format!("__out{i}")
        } else {
            p.id.clone()
        };
        let value = fields
            .next()
            .unwrap_or_else(|| op(&format!("field:{i}"), vec![Expr::var("result")]));
        node.bindings.push(Binding::new(&port, value));
        node.results.push(Output::new(&port));
    }
}

fn bind_method<'a>(
    index: &'a Index,
    entry: &str,
    source_file: &str,
    syntax: &syn::File,
    records: &'a [RecordArgument],
    deadline: Option<std::time::Instant>,
) -> Result<MethodShape<'a>, String> {
    fn file_name(path: &str) -> &str {
        path.trim_start_matches("./")
    }
    fn plain_attrs(attrs: &[syn::Attribute]) -> bool {
        attrs.iter().all(|a| {
            [
                "doc",
                "derive",
                "repr",
                "inline",
                "allow",
                "warn",
                "deny",
                "must_use",
                "deprecated",
            ]
            .iter()
            .any(|name| a.path().is_ident(name))
        })
    }
    fn struct_attrs(attrs: &[syn::Attribute]) -> bool {
        attrs.iter().all(|attr| {
            if plain_attrs(std::slice::from_ref(attr)) {
                return true;
            }
            if !attr.path().is_ident("cfg_attr") {
                return false;
            }
            let Ok(args) = attr.parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            ) else {
                return false;
            };
            args.len() >= 2
                && args.iter().skip(1).all(|meta| {
                    let syn::Meta::List(list) = meta else {
                        return false;
                    };
                    list.path.is_ident("derive") && list.parse_args_with(
                    syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
                ).is_ok_and(|paths| !paths.is_empty())
                })
        })
    }
    fn type_name(ty: &syn::Type) -> Option<String> {
        let syn::Type::Path(p) = ty else { return None };
        if p.qself.is_some() || p.path.leading_colon.is_some() || p.path.segments.len() != 1 {
            return None;
        }
        let segment = p.path.segments.first()?;
        matches!(segment.arguments, syn::PathArguments::None).then(|| segment.ident.to_string())
    }
    struct Access<'a> {
        valid: bool,
        mutable: bool,
        fields: &'a [(String, String)],
        records: &'a [RecordArgument],
        reads: BTreeMap<String, Vec<usize>>,
        writes: Vec<usize>,
        calls: Vec<(String, String, usize, usize)>,
    }
    impl Access<'_> {
        fn write(&mut self, lhs: &syn::Expr) {
            if self.mutable
                && let syn::Expr::Field(field) = lhs
                && matches!(&*field.base,syn::Expr::Path(p) if p.path.is_ident("self") && p.qself.is_none())
                && let syn::Member::Named(name) = &field.member
                && let Some(index) = self.fields.iter().position(|(id, _)| name == id)
            {
                self.writes.push(index)
            } else {
                self.valid = false;
            }
        }
    }
    impl<'ast> syn::visit::Visit<'ast> for Access<'_> {
        fn visit_expr(&mut self, expr: &'ast syn::Expr) {
            use syn::{BinOp, Expr};
            if let Expr::Assign(a) = expr {
                self.visit_expr(&a.right);
                self.write(&a.left);
                return;
            }
            if let Expr::MethodCall(c) = expr
                && c.args.is_empty()
                && c.turbofish.is_none()
                && let Expr::Path(p) = &*c.receiver
                && p.qself.is_none()
                && let Some(receiver) = p.path.get_ident()
            {
                let param = receiver.to_string();
                let pos = self.reads.entry(param.clone()).or_default().len();
                self.calls
                    .push((param, c.method.to_string(), pos, self.writes.len()));
                return;
            }
            let forbidden = match expr {
                Expr::Call(c) => {
                    !matches!(&*c.func, Expr::Path(p) if p.qself.is_none() && p.path.get_ident().is_some_and(|id|matches!(id.to_string().as_str(),"Some"|"Ok"|"Err")))
                }
                Expr::Macro(_)
                | Expr::Unsafe(_)
                | Expr::RawAddr(_)
                | Expr::Closure(_)
                | Expr::Async(_)
                | Expr::Await(_)
                | Expr::Yield(_) => true,
                Expr::MethodCall(c) => !matches!(
                    c.method.to_string().as_str(),
                    "saturating_add"
                        | "saturating_sub"
                        | "saturating_mul"
                        | "wrapping_add"
                        | "wrapping_sub"
                        | "wrapping_mul"
                        | "then_some"
                        | "checked_add"
                        | "checked_sub"
                        | "checked_mul"
                ),
                Expr::Reference(r) => r.mutability.is_some(),
                Expr::Binary(b)
                    if matches!(
                        b.op,
                        BinOp::AddAssign(_)
                            | BinOp::SubAssign(_)
                            | BinOp::MulAssign(_)
                            | BinOp::DivAssign(_)
                            | BinOp::RemAssign(_)
                            | BinOp::BitXorAssign(_)
                            | BinOp::BitAndAssign(_)
                            | BinOp::BitOrAssign(_)
                            | BinOp::ShlAssign(_)
                            | BinOp::ShrAssign(_)
                    ) =>
                {
                    self.write(&b.left);
                    false
                }
                _ => false,
            };
            if forbidden {
                self.valid = false;
            } else {
                syn::visit::visit_expr(self, expr);
            }
        }
        fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
            if pat.mutability.is_some() || self.records.iter().any(|a| pat.ident == a.name) {
                self.valid = false;
            }
            syn::visit::visit_pat_ident(self, pat);
        }
        fn visit_stmt_macro(&mut self, m: &'ast syn::StmtMacro) {
            if self.mutable
                && m.mac.path.is_ident("assert")
                && let Ok(test) = m.mac.parse_body::<syn::Expr>()
            {
                syn::visit::Visit::visit_expr(self, &test);
            } else {
                self.valid = false;
            }
        }
        fn visit_expr_field(&mut self, field: &'ast syn::ExprField) {
            let syn::Expr::Path(p) = &*field.base else {
                self.valid = false;
                return;
            };
            let Some(arg) = p.path.get_ident().filter(|_| p.qself.is_none()) else {
                self.valid = false;
                return;
            };
            let name = match &field.member {
                syn::Member::Named(name) => name.to_string(),
                syn::Member::Unnamed(index) => index.index.to_string(),
            };
            let index = if arg == "self" {
                self.fields.iter().position(|(n, _)| n == &name)
            } else {
                self.records
                    .iter()
                    .find(|a| arg == &a.name)
                    .and_then(|a| a.fields.iter().position(|p| p.id == name))
            };
            if let Some(i) = index {
                self.reads.entry(arg.to_string()).or_default().push(i)
            } else {
                self.valid = false;
            }
            syn::visit::visit_expr_field(self, field);
        }
        fn visit_expr_struct(&mut self, expr: &'ast syn::ExprStruct) {
            syn::visit::visit_expr_struct(self, expr);
            if let Some(rest) = &expr.rest {
                if !matches!(&**rest, syn::Expr::Path(p) if p.path.is_ident("self")) {
                    self.valid = false;
                    return;
                }
                for (i, (field, _)) in self.fields.iter().enumerate() {
                    if !expr
                        .fields
                        .iter()
                        .any(|f| matches!(&f.member,syn::Member::Named(n) if n==field))
                    {
                        self.reads.entry("self".into()).or_default().push(i);
                    }
                }
            }
        }
    }
    fn scopes<'a>(
        items: &'a [syn::Item],
        path: Vec<String>,
        plain: bool,
        out: &mut Vec<(Vec<String>, bool, &'a [syn::Item])>,
    ) {
        out.push((path.clone(), plain, items));
        for item in items {
            if let syn::Item::Mod(m) = item
                && let Some((_, items)) = &m.content
            {
                let mut child = path.clone();
                child.push(m.ident.to_string());
                scopes(items, child, plain && plain_attrs(&m.attrs), out);
            }
        }
    }
    let fs = &index.functions;
    let fail = Err;
    let Some((owner_path, method)) = entry.rsplit_once("::") else {
        return fail("expected qualified Owner::method".into());
    };
    let (namespace, owner) = owner_path.rsplit_once("::").unwrap_or(("", owner_path));
    if owner.is_empty() || method.is_empty() {
        return fail("invalid qualified method".into());
    }
    let mut candidates = Vec::new();
    for f in fs {
        let Some((prefix, rest)) = f.name.split_once("<impl at ") else {
            continue;
        };
        let Some((location, name)) = rest.rsplit_once(">::") else {
            continue;
        };
        let mir_namespace = prefix.strip_suffix("::").unwrap_or(prefix);
        if name != method
            || (mir_namespace.is_empty() && !namespace.is_empty())
            || (!prefix.is_empty() && !prefix.ends_with("::"))
            || (!mir_namespace.is_empty()
                && namespace != mir_namespace
                && !namespace.ends_with(&format!("::{mir_namespace}")))
        {
            continue;
        }
        let mut parts = location.rsplitn(5, ':');
        let (Some(end_col), Some(end_line), Some(col), Some(line), Some(path)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        let (Ok(line), Ok(col), Ok(end_line), Ok(end_col)) = (
            line.trim().parse::<usize>(),
            col.trim().parse::<usize>(),
            end_line.trim().parse::<usize>(),
            end_col.trim().parse::<usize>(),
        ) else {
            continue;
        };
        if file_name(path) != file_name(source_file) {
            continue;
        }
        candidates.push((f, (line, col, end_line, end_col)));
    }
    let mut all_scopes = Vec::new();
    scopes(&syntax.items, vec![], true, &mut all_scopes);
    let mut matches = Vec::new();
    for (path, plain, items) in &all_scopes {
        let scope = path.join("::");
        if !scope.is_empty() && namespace != scope && !namespace.ends_with(&format!("::{scope}")) {
            continue;
        }
        for item in *items {
            let syn::Item::Impl(imp) = item else { continue };
            if type_name(&imp.self_ty).as_deref() != Some(owner) || imp.trait_.is_some() {
                continue;
            }
            for member in &imp.items {
                if let syn::ImplItem::Fn(m) = member
                    && m.sig.ident == method
                {
                    matches.push((path.clone(), *plain, *items, imp, m));
                }
            }
        }
    }
    let bound: Vec<_> = matches
        .iter()
        .filter(|(_, _, _, imp, _)| {
            let start = imp.impl_token.span().start();
            let end = imp.self_ty.span().end();
            let span = (start.line, start.column + 1, end.line, end.column + 1);
            candidates.iter().any(|(_, s)| *s == span)
        })
        .collect();
    if bound.len() != 1 {
        return fail(format!(
            "expected one source inherent method with matching span for {entry}, found {}",
            bound.len()
        ));
    }
    let (scope, plain, items, imp, method) = bound[0];
    if matches.iter().filter(|(p, ..)| p == scope).count() != 1 {
        return fail("ambiguous source inherent method in owner scope".into());
    }
    let (plain, items, imp, method) = (*plain, *items, *imp, *method);
    let start = imp.impl_token.span().start();
    let end = imp.self_ty.span().end();
    let span = (start.line, start.column + 1, end.line, end.column + 1);
    let candidates: Vec<_> = candidates.into_iter().filter(|(_, s)| *s == span).collect();
    if candidates.len() != 1 {
        return fail(format!(
            "expected one MIR candidate for the source impl span of {entry}, found {}",
            candidates.len()
        ));
    }
    let (function, _) = candidates[0];
    if let Some(error) = &function.error {
        return fail(error.clone());
    }
    if !plain
        || !plain_attrs(&imp.attrs)
        || !plain_attrs(&method.attrs)
        || imp.unsafety.is_some()
        || !imp.generics.params.is_empty()
        || imp.generics.where_clause.is_some()
        || !method.sig.generics.params.is_empty()
        || method.sig.generics.where_clause.is_some()
        || method.sig.asyncness.is_some()
        || method.sig.unsafety.is_some()
        || method.sig.abi.is_some()
    {
        return fail("conditional, generated or generic method/impl is unsupported".into());
    }
    let owners: Vec<_> = items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Struct(s) if s.ident == owner => Some(s),
            _ => None,
        })
        .collect();
    if owners.len() != 1 {
        return fail("owner struct is missing or ambiguous in the impl scope".into());
    }
    let structure = owners[0];
    if !struct_attrs(&structure.attrs)
        || !structure.generics.params.is_empty()
        || structure.generics.where_clause.is_some()
    {
        return fail("conditional, generated or generic owner is unsupported".into());
    }
    let mut fields = Vec::new();
    for (index, field) in structure.fields.iter().enumerate() {
        if !plain_attrs(&field.attrs) {
            return fail("conditional or generated owner field is unsupported".into());
        }
        let Some(ty) = type_name(&field.ty).filter(|s| scalar_type(s) || s == "bool") else {
            return fail("owner field must be a primitive scalar".into());
        };
        let name = field
            .ident
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_else(|| index.to_string());
        fields.push((name, ty));
    }
    let mutable = method
        .sig
        .receiver()
        .is_some_and(|r| r.reference.is_some() && r.mutability.is_some());
    if mutable
        && (fields.is_empty()
            || !matches!(&structure.fields, syn::Fields::Named(_))
            || !records.is_empty())
    {
        return fail("exclusive state needs named primitive fields and scalar arguments".into());
    }
    let mut access = Access {
        valid: true,
        mutable,
        writes: vec![],
        fields: &fields,
        records,
        reads: BTreeMap::new(),
        calls: vec![],
    };
    syn::visit::Visit::visit_block(&mut access, &method.block);
    if !access.valid {
        return fail("unsupported mutation, call or generated method body".into());
    }
    let return_type = match &method.sig.output {
        syn::ReturnType::Default if mutable => Some("()".into()),
        syn::ReturnType::Type(_, ty)
            if mutable && matches!(&**ty,syn::Type::Tuple(t) if t.elems.is_empty()) =>
        {
            Some("()".into())
        }
        syn::ReturnType::Type(_, ty) => type_name(ty),
        _ => None,
    };
    let returns_self = !mutable
        && return_type
            .as_deref()
            .is_some_and(|ty| ty == "Self" || ty == owner)
        && function.ret == owner
        && !fields.is_empty()
        && matches!(&structure.fields, syn::Fields::Named(_));
    let returns_variant = Variant::returned(function).is_some()
        && matches!(&method.sig.output,
        syn::ReturnType::Type(_,ty) if syn::parse_str::<syn::Type>(&function.ret).is_ok_and(|t|t==**ty));
    if (!returns_self
        && !returns_variant
        && (return_type.as_deref() != Some(function.ret.as_str())
            || !(scalar_type(&function.ret)
                || function.ret == "bool"
                || mutable && function.ret == "()")))
        || method.sig.inputs.len() != function.params.len()
    {
        return fail("source and MIR method signatures do not match".into());
    }
    let mut takes_self = false;
    let mir_namespace = function.name.split_once("<impl at ").unwrap().0;
    let mir_owner = format!("{mir_namespace}{owner}");
    for (index, arg) in method.sig.inputs.iter().enumerate() {
        let ty = &function.params[index].1;
        match arg {
            syn::FnArg::Receiver(r)
                if index == 0 && (r.mutability.is_none() || mutable) && r.colon_token.is_none() =>
            {
                let prefix = if mutable {
                    "&mut "
                } else if r.reference.is_some() {
                    "&"
                } else {
                    ""
                };
                if ty != &format!("{prefix}{owner}")
                    && ty != &format!("{prefix}{owner_path}")
                    && ty != &format!("{prefix}{mir_owner}")
                {
                    return fail("MIR receiver owner does not match source".into());
                }
                takes_self = true;
            }
            syn::FnArg::Typed(t)
                if type_name(&t.ty).as_ref() == Some(ty) && (scalar_type(ty) || ty == "bool") => {}
            syn::FnArg::Typed(t) => {
                let Some(a) = records.iter().find(|a| a.index == index) else {
                    return fail("missing binding for non-scalar method argument".into());
                };
                let Some(ident) = type_name(&t.ty) else {
                    return fail("unsupported argument type path".into());
                };
                let type_id = a.path.rsplit("::").next().unwrap();
                if !(ident == type_id || (ident == "Self" && a.path == owner_path))
                    || !(ty == type_id || ty == &a.path || a.path.ends_with(&format!("::{ty}")))
                    || !matches!(t.pat.as_ref(),syn::Pat::Ident(n) if n.ident==a.name && n.mutability.is_none() && n.by_ref.is_none() && n.subpat.is_none())
                    || !t.attrs.is_empty()
                    || a.fields.is_empty()
                    || a.fields
                        .iter()
                        .any(|p| !(scalar_type(&p.ty) || p.ty == "bool"))
                {
                    return fail(
                        "method record argument is inconsistent with source or MIR".into(),
                    );
                }
            }
            _ => return fail("unsupported or inconsistent method argument".into()),
        }
    }
    let option_try = returns_variant && variants::uses_option_try(&method.block);
    let mut calls = BTreeMap::new();
    let mut expected = BTreeMap::new();
    // A short MIR name such as Rect::right is not a source identity. Accept
    // direct calls only on the original value, to an unambiguous inherent
    // method of this impl. The graph walker will bind its MIR independently.
    for (param, callee, pos, write_pos) in access.calls.into_iter().rev() {
        let i = if param == "self" && takes_self {
            0
        } else if let Some(arg) = records.iter().find(|arg| {
            arg.name == param
                && arg.path == owner_path
                && arg
                    .fields
                    .iter()
                    .map(|p| (&p.id, &p.ty))
                    .eq(fields.iter().map(|(n, t)| (n, t)))
        }) {
            arg.index
        } else {
            return fail(format!("unsupported method receiver {param}"));
        };
        let Some((local, ty)) = function.params.get(i) else {
            return fail("missing receiver".into());
        };
        let mut methods = imp.items.iter().filter_map(|item| match item {
            syn::ImplItem::Fn(m) if m.sig.ident == callee => Some(m),
            _ => None,
        });
        let Some(target) = methods.next() else {
            return fail(format!("unresolved method {callee}"));
        };
        let ret = match &target.sig.output {
            syn::ReturnType::Type(_, ty) => type_name(ty),
            _ => None,
        };
        let Some(ret) = ret.filter(|t| scalar_type(t) || t == "bool") else {
            return fail("callee must return a scalar".into());
        };
        if methods.next().is_some()
            || (ty.starts_with('&') && !mutable)
            || !plain_attrs(&target.attrs)
            || target.sig.inputs.len() != 1
            || !matches!(target.sig.receiver(),Some(r) if r.reference.is_some()==mutable && r.mutability.is_some()==mutable && r.colon_token.is_none())
            || target.sig.asyncness.is_some()
            || target.sig.unsafety.is_some()
            || target.sig.abi.is_some()
            || !target.sig.generics.params.is_empty()
            || target.sig.generics.where_clause.is_some()
        {
            return fail(format!("ambiguous or unsupported callee {callee}"));
        }
        let name = format!("{}::{callee}", ty.trim_start_matches("&mut "));
        if function.inlined.contains(&name) {
            // No separate call remains. Account for the loads of the inlined
            // method at this position, before applying the usual CSE check.
            let mut nested = Access {
                mutable,
                writes: vec![],
                valid: true,
                fields: &fields,
                records: &[],
                reads: BTreeMap::new(),
                calls: vec![],
            };
            syn::visit::Visit::visit_block(&mut nested, &target.block);
            if !nested.valid || !nested.calls.is_empty() {
                return fail(format!("unresolved reads of inlined method {callee}"));
            }
            access.writes.splice(write_pos..write_pos, nested.writes);
            access
                .reads
                .get_mut(&param)
                .unwrap()
                .splice(pos..pos, nested.reads.remove("self").unwrap_or_default());
        } else {
            if fs.iter().any(|f| f.name == name) {
                return fail(format!("ambiguous MIR call {name}"));
            }
            *expected
                .entry((name.clone(), local.clone(), ret))
                .or_insert(0usize) += 1;
            calls.insert(name, format!("{owner_path}::{callee}"));
        }
    }
    let order = block_order(function, deadline)
        .unwrap_or_else(|| function.blocks.keys().copied().collect());
    let mut writes = vec![];
    for block in &order {
        let body = &function.blocks[block];
        for line in body {
            if line.starts_with("drop(") {
                return fail("method drops are unsupported".into());
            }
            if let Some((call, targets)) = line.split_once(" -> [return: ")
                && let Some((dst, rhs)) = call.split_once(" = ")
                && !rhs.starts_with("core::num::<impl ")
                && !rhs.starts_with("core::bool::<impl bool>::then_some::<")
                && !(option_try
                    && rhs
                        .split_once('(')
                        .is_some_and(|(name, _)| variants::try_call(name)))
                && !rhs.starts_with("std::intrinsics::")
                && !rhs.starts_with("core::intrinsics::")
            {
                let parsed = rhs
                    .strip_suffix(')')
                    .and_then(|s| s.split_once('('))
                    .and_then(|(name, arg)| {
                        Some((
                            name.to_owned(),
                            arg.strip_prefix("copy ")
                                .or_else(|| arg.strip_prefix("move "))?
                                .to_owned(),
                            function.locals.get(dst)?.clone(),
                        ))
                    });
                let Some(count) = parsed.and_then(|k| expected.get_mut(&k)) else {
                    return fail(format!("unbound method call {rhs}"));
                };
                if *count == 0
                    || !targets
                        .strip_suffix(", unwind continue];")
                        .or_else(|| targets.strip_suffix(", unwind unreachable];"))
                        .is_some_and(|target| bb(target).is_ok())
                {
                    return fail(format!("unexpected method call or unwind {rhs}"));
                }
                *count -= 1;
            }
            if mutable
                && let Some((dst, _)) = line.split_once(" = ")
                && let Some((i, ty)) = written_field(
                    dst,
                    &receiver_place(&function.params[0].0, &function.params[0].1),
                )
            {
                if !fields.get(i).is_some_and(|(_, actual)| actual == ty) {
                    return fail("MIR field write type or index differs from source".into());
                }
                writes.push(i);
                continue;
            }
            if let Some((dst, _)) = line.split_once(" = ")
                && (!dst
                    .strip_prefix('_')
                    .is_some_and(|n| n.parse::<usize>().is_ok())
                    || function.params.iter().any(|(local, _)| local == dst))
            {
                return fail("method writes to a non-local or input place".into());
            }
        }
    }
    if expected.values().any(|&n| n != 0) {
        return fail("source and MIR method calls differ".into());
    }
    if writes != access.writes {
        return fail("source and MIR field writes differ".into());
    }
    for (i, (receiver_local, ty)) in function.params.iter().enumerate() {
        let record = records.iter().find(|a| a.index == i);
        let param = match record {
            Some(a) => a.name.as_str(),
            None if takes_self && i == 0 => "self",
            None => continue,
        };
        let projection = format!("({}.", receiver_place(receiver_local, ty));
        let mut mir_reads = Vec::new();
        for block in &order {
            for line in &function.blocks[block] {
                if line.starts_with("assert(") {
                    continue;
                }
                let line = line.split_once(" = ").map_or(line.as_str(), |(_, rhs)| rhs);
                for (rest, _) in line.match_indices(&projection) {
                    let tail = &line[rest + projection.len()..];
                    let Some((index, tail)) = tail.split_once(": ") else {
                        return fail("invalid MIR receiver projection".into());
                    };
                    let Some((ty, _)) = tail.split_once(')') else {
                        return fail("invalid MIR receiver projection type".into());
                    };
                    let Some(index) = index.parse::<usize>().ok() else {
                        return fail("invalid MIR receiver field index".into());
                    };
                    let declared = match record {
                        Some(a) => a.fields.get(index).map(|p| p.ty.as_str()),
                        None => fields.get(index).map(|(_, ty)| ty.as_str()),
                    };
                    if declared != Some(ty) {
                        return fail("MIR receiver field type or index differs from source".into());
                    }
                    mir_reads.push(index);
                }
            }
        }
        let reads = access.reads.remove(param).unwrap_or_default();
        // Optimized MIR may reuse repeated loads of an immutable field. Preserve
        // the first occurrence of each field, including implicit struct updates.
        if mir_reads != reads {
            let mut seen = BTreeSet::new();
            if !mir_reads
                .iter()
                .eq(reads.iter().filter(|&&i| seen.insert(i)))
            {
                return fail(format!("source and MIR field reads differ for {param}"));
            }
        }
    }
    let mut metadata = format!("__struct:{owner}");
    for (field, ty) in &fields {
        metadata.push_str(&format!("|{field}={ty}"));
    }
    let mut constants = BTreeMap::new();
    let impl_name = function.name.rsplit_once("::").unwrap().0;
    for item in &imp.items {
        let syn::ImplItem::Const(def) = item else {
            continue;
        };
        if !plain_attrs(&def.attrs)
            || !type_name(&def.ty).is_some_and(|ty| ty == "Self" || ty == owner)
        {
            continue;
        }
        let key = format!("{impl_name}::{}", def.ident);
        if let Some(Some(c)) = index.constants.get(&key)
            && let Some(values) = record_literal(c, owner_path, owner, &fields)
        {
            constants.insert(
                format!("const {owner_path}::{}", def.ident),
                op(&metadata, values),
            );
        }
    }
    Ok(MethodShape {
        function,
        mutable,
        option_try,
        calls,
        constants,
        metadata,
        fields,
        takes_self,
        records,
        returns_self,
    })
}

/// Bound extraction by elapsed wall time. An exhausted budget leaves the
/// extraction open, with no partial schema. None permits an unbounded run.
pub fn parse_with_budget(
    text: &str,
    entry: &str,
    budget: Option<std::time::Duration>,
) -> Extraction {
    parse_inner(text, entry, budget, None)
}

/// Prefer the exact path emitted by rustc. A shortened name is only a candidate
/// and must be resolved with bind_sources before using the extraction.
pub fn parse_for_binding(
    text: &str,
    entry: &str,
    budget: Option<std::time::Duration>,
) -> Extraction {
    parse_inner(text, entry, budget, entry.rsplit_once("::").map(|(_, s)| s))
}

fn receiver_place(local: &str, ty: &str) -> String {
    if ty.starts_with('&') {
        format!("(*{local})")
    } else {
        local.to_owned()
    }
}

fn record_literal(
    c: &Function,
    path: &str,
    owner: &str,
    fields: &[(String, String)],
) -> Option<Vec<Expr>> {
    if c.error.is_some()
        || c.ret != owner
        || c.locals.get("_0")? != path
        || c.blocks.len() != 1
        || !c.cleanup.is_empty()
    {
        return None;
    }
    let [assignment, exit] = c.blocks.get(&0)?.as_slice() else {
        return None;
    };
    if exit != "return;" {
        return None;
    }
    let body = assignment
        .strip_prefix("_0 = ")?
        .strip_prefix(owner)?
        .strip_prefix(" { ")?
        .strip_suffix(" };")?;
    let parts = split_args(body);
    if parts.len() != fields.len() {
        return None;
    }
    parts
        .into_iter()
        .zip(fields)
        .map(|(part, (name, ty))| {
            let (key, raw) = part.split_once(": ")?;
            let Expr::Val(value) = operand(raw, &BTreeMap::new()).ok()? else {
                return None;
            };
            (key == name && &value.ty() == ty).then_some(Expr::Val(value))
        })
        .collect()
}

struct MethodShape<'a> {
    function: &'a Function,
    mutable: bool,
    option_try: bool,
    calls: BTreeMap<String, String>,
    constants: BTreeMap<String, Expr>,
    records: &'a [RecordArgument],
    metadata: String,
    fields: Vec<(String, String)>,
    takes_self: bool,
    returns_self: bool,
}

fn parse_inner(
    text: &str,
    entry: &str,
    budget: Option<std::time::Duration>,
    fallback: Option<&str>,
) -> Extraction {
    let deadline = budget.and_then(|d| std::time::Instant::now().checked_add(d));
    match Index::new(text, deadline) {
        Ok(index) => extract_selected(&index.functions, entry, deadline, None, fallback, false),
        Err(message) => failed(entry, message),
    }
}

fn extract_selected(
    fs: &[Function],
    entry: &str,
    deadline: Option<std::time::Instant>,
    shapes: Option<&BTreeMap<String, MethodShape<'_>>>,
    fallback: Option<&str>,
    option_try: bool,
) -> Extraction {
    let mut result = Extraction {
        schema: None,
        diagnostics: vec![],
        symbols: fs.iter().map(|f| f.name.clone()).collect(),
    };
    let entry = if result.symbols.iter().any(|s| s == entry) {
        entry
    } else {
        fallback.unwrap_or(entry)
    };
    let mut todo = vec![entry.to_string()];
    let mut done = BTreeSet::new();
    let mut nodes = vec![];
    while let Some(name) = todo.pop() {
        if !done.insert(name.clone()) {
            continue;
        }
        let method = shapes.and_then(|map| map.get(&name));
        let mut matches = fs.iter().filter(|f| shapes.is_none() && f.name == name);
        let Some(f) = method
            .map(|shape| shape.function)
            .or_else(|| matches.next())
        else {
            result.diagnostics.push(Diagnostic {
                symbol: name,
                block: None,
                message: "symbol not found".into(),
            });
            break;
        };
        if matches.next().is_some() {
            result.diagnostics.push(Diagnostic {
                symbol: name,
                block: None,
                message: "ambiguous MIR symbol; qualified identity required".into(),
            });
            break;
        }
        if let Some(message) = &f.error {
            result.diagnostics.push(Diagnostic {
                symbol: name,
                block: None,
                message: message.clone(),
            });
            break;
        }
        let mut inputs = vec![];
        let mut env = method.map(|m| m.constants.clone()).unwrap_or_default();
        for (i, (local, ty)) in f.params.iter().enumerate() {
            if i == 0
                && let Some(receiver) = method.filter(|m| m.takes_self)
            {
                let mut fields = Vec::new();
                for (field, ty) in &receiver.fields {
                    let id = format!("arg0.{field}");
                    fields.push(Expr::var(&id));
                    inputs.push(Port::new(id, ty));
                }
                env.insert(receiver_place(local, ty), op(&receiver.metadata, fields));
                continue;
            }
            if let Some(record) = method.and_then(|m| m.records.iter().find(|a| a.index == i)) {
                let mut metadata = format!("__struct:{ty}");
                let mut fields = Vec::new();
                for p in &record.fields {
                    metadata.push_str(&format!("|{}={}", p.id, p.ty));
                    let id = format!("arg{i}.{}", p.id);
                    fields.push(Expr::var(&id));
                    inputs.push(Port::new(id, &p.ty));
                }
                env.insert(local.clone(), op(&metadata, fields));
                continue;
            }
            if !matches!(
                ty.as_str(),
                "bool" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64"
            ) {
                result.diagnostics.push(Diagnostic {
                    symbol: name.clone(),
                    block: None,
                    message: format!("unsupported input type {ty}"),
                });
                break;
            }
            let id = format!("arg{i}");
            env.insert(local.clone(), Expr::var(&id));
            inputs.push(Port::new(id, ty));
        }
        if !result.diagnostics.is_empty() {
            break;
        }
        let mut ctx = Context {
            bindings: Vec::new(),
            state: method
                .filter(|m| m.mutable)
                .map(|_| receiver_place(&f.params[0].0, &f.params[0].1)),
            methods: method.map(|m| m.calls.clone()).unwrap_or_default(),
            variant_result: Variant::returned(f).is_some(),
            option_try: matches!(Variant::returned(f), Some(Variant::Option(_)))
                && method.map_or(name == entry && option_try, |m| m.option_try),
            result_shape: method
                .filter(|m| m.returns_self)
                .map(|m| m.metadata.clone()),
            deadline,
        };
        match extract_function(f, fs, env, &mut ctx) {
            Ok(expr) => {
                if has_internal_value(&expr)
                    || ctx.bindings.iter().any(|b| has_internal_value(&b.expr()))
                {
                    result.diagnostics.push(Diagnostic {
                        symbol: name,
                        block: None,
                        message:
                            "struct or Option escapes the supported scalar/tuple projection subset"
                                .into(),
                    });
                    break;
                }
                let mut node = Node {
                    id: name.clone(),
                    kind: "pure".into(),
                    inputs,
                    outputs: if scalar_type(&f.ret) || f.ret == "bool" {
                        vec![Port::new("result", &f.ret)]
                    } else {
                        vec![]
                    },
                    bindings: {
                        ctx.bindings.push(Binding::new("result", expr));
                        ctx.bindings
                    },
                    results: vec![Output::new("result")],
                    ..Node::default()
                };
                project_outputs(&mut node, method, Variant::returned(f));
                todo.extend(node.callees().into_iter().map(str::to_owned));
                nodes.push(node);
            }
            Err((block, message)) => {
                result.diagnostics.push(Diagnostic {
                    symbol: name,
                    block: Some(block),
                    message,
                });
                break;
            }
        }
    }
    if result.diagnostics.is_empty() {
        // Kahn's algorithm visits a shared callee once and avoids recursion
        // through a potentially large call graph.
        let mut incoming: BTreeMap<&str, usize> =
            nodes.iter().map(|n| (n.id.as_str(), 0)).collect();
        for node in &nodes {
            for callee in node.callees() {
                if let Some(count) = incoming.get_mut(callee) {
                    *count += 1;
                }
            }
        }
        let mut ready: Vec<_> = incoming
            .iter()
            .filter_map(|(id, n)| (*n == 0).then_some(*id))
            .collect();
        let by_name: BTreeMap<_, _> = nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        let mut visited = 0;
        while let Some(id) = ready.pop() {
            visited += 1;
            for callee in by_name[id].callees() {
                if let Some(count) = incoming.get_mut(callee) {
                    *count -= 1;
                    if *count == 0 {
                        ready.push(callee);
                    }
                }
            }
        }
        if visited != nodes.len() {
            result.diagnostics.push(Diagnostic {
                symbol: entry.into(),
                block: None,
                message: "recursive calls require an invariant".into(),
            });
        }
    }
    if result.diagnostics.is_empty() {
        result.schema = Some(Schema {
            entry: entry.into(),
            nodes,
            ..Schema::default()
        })
    }
    result
}

/// Locate a free function in a supplied source file. Ambiguity is reported rather
/// than choosing an arbitrary match. MIR names are not stable source identities.
pub fn locate(
    source: &str,
    file: &str,
    symbol: &str,
) -> anyhow::Result<Option<circuit_model::SourceSpan>> {
    locate_at(source, file, symbol, None)
}

fn locate_at(
    source: &str,
    file: &str,
    symbol: &str,
    ident: Option<usize>,
) -> anyhow::Result<Option<circuit_model::SourceSpan>> {
    fn conditional(attrs: &[syn::Attribute]) -> bool {
        attrs.iter().any(|a| {
            !matches!(
                a.path().get_ident().map(ToString::to_string).as_deref(),
                Some(
                    "doc"
                        | "inline"
                        | "allow"
                        | "warn"
                        | "expect"
                        | "deny"
                        | "forbid"
                        | "must_use"
                        | "deprecated"
                        | "cold"
                        | "track_caller"
                        | "no_std"
                        | "no_main"
                )
            )
        })
    }
    fn collect(
        items: &[syn::Item],
        prefix: &str,
        symbol: &str,
        guarded: bool,
        found: &mut Vec<(proc_macro2::Span, bool)>,
    ) {
        for item in items {
            match item {
                syn::Item::Fn(f) => {
                    let name = f.sig.ident.to_string();
                    let qualified = if prefix.is_empty() {
                        name.clone()
                    } else {
                        format!("{prefix}::{name}")
                    };
                    if symbol == qualified || (!symbol.contains("::") && symbol == name) {
                        found.push((f.sig.ident.span(), guarded || conditional(&f.attrs)));
                    }
                }
                syn::Item::Mod(m) => {
                    if let Some((_, items)) = &m.content {
                        let name = m.ident.to_string();
                        let qualified = if prefix.is_empty() {
                            name
                        } else {
                            format!("{prefix}::{name}")
                        };
                        collect(
                            items,
                            &qualified,
                            symbol,
                            guarded || conditional(&m.attrs),
                            found,
                        );
                    }
                }
                _ => {}
            }
        }
    }
    let parsed = syn::parse_file(source).map_err(|e| anyhow::anyhow!("source parse: {e}"))?;
    let mut found = Vec::new();
    collect(
        &parsed.items,
        "",
        symbol,
        conditional(&parsed.attrs),
        &mut found,
    );
    anyhow::ensure!(found.len() <= 1, "ambiguous source symbol {symbol}");
    anyhow::ensure!(
        !found
            .first()
            .is_some_and(|(span, guarded)| *guarded && Some(span.byte_range().start) != ident),
        "conditional or transformed source declaration for {symbol} requires compiler identity"
    );
    Ok(found.first().map(|(span, _)| {
        let range = span.byte_range();
        let start = span.start();
        let end = span.end();
        circuit_model::SourceSpan {
            file: file.into(),
            start: range.start,
            end: range.end,
            line: start.line,
            end_line: end.line,
            column: start.column + 1,
        }
    }))
}

/// Resolve MIR's unqualified names against explicitly supplied source files.
/// Each key is a source-qualified symbol (e.g. `fees::quote`) and its value is
/// the source file containing that free function. This does not infer module
/// membership from MIR. Ambiguous names fail closed.
pub fn parse_with_sources(
    text: &str,
    entry: &str,
    sources: &BTreeMap<String, String>,
) -> Extraction {
    bind_sources(parse_for_binding(text, entry, None), entry, sources)
}

/// Bind a previously extracted MIR schema to explicitly supplied source symbols.
/// The extraction must have been performed for the corresponding raw MIR entry.
pub fn bind_sources(
    result: Extraction,
    entry: &str,
    sources: &BTreeMap<String, String>,
) -> Extraction {
    bind_at(result, entry, sources, None)
}

pub fn bind_at(
    mut result: Extraction,
    entry: &str,
    sources: &BTreeMap<String, String>,
    entry_ident: Option<usize>,
) -> Extraction {
    let fail = |message: String| Extraction {
        schema: None,
        diagnostics: vec![Diagnostic {
            symbol: entry.into(),
            block: None,
            message,
        }],
        symbols: result.symbols.clone(),
    };
    if result.schema.is_none() {
        return result;
    }
    let mut names = BTreeMap::<String, String>::new();
    let reachable: BTreeSet<_> = result
        .schema
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .collect();
    for raw in &reachable {
        let exact = sources.contains_key(*raw);
        let candidates: Vec<_> = sources
            .keys()
            .filter(|qualified| {
                qualified.as_str() == *raw
                    || (!exact
                        && !raw.contains("::")
                        && qualified.rsplit("::").next() == Some(*raw)
                        && !result.symbols.contains(qualified))
            })
            .collect();
        if candidates.len() > 1 {
            return fail(format!("ambiguous source mapping for {raw}"));
        }
        let Some(qualified) = candidates.first() else {
            return fail(format!("missing source mapping for {raw}"));
        };
        let source = &sources[*qualified];
        let short = qualified.rsplit("::").next().unwrap_or(qualified);
        let ident = if qualified.as_str() == entry {
            entry_ident
        } else {
            None
        };
        let found = locate_at(source, qualified, qualified, ident).and_then(|span| {
            if span.is_some() || short == qualified.as_str() {
                Ok(span)
            } else {
                let parsed =
                    syn::parse_file(source).map_err(|e| anyhow::anyhow!("source parse: {e}"))?;
                let at_root = parsed
                    .items
                    .iter()
                    .any(|item| matches!(item, syn::Item::Fn(f) if f.sig.ident == short));
                if at_root {
                    locate_at(source, qualified, short, ident)
                } else {
                    Ok(None)
                }
            }
        });
        match found {
            Ok(Some(_)) => {}
            Ok(None) => return fail(format!("source symbol {qualified} not found")),
            Err(e) => return fail(format!("source symbol {qualified}: {e}")),
        }
        names.insert((*raw).into(), (*qualified).clone());
    }
    if !sources.contains_key(entry) {
        return fail(format!("source mapping missing for {entry}"));
    }
    let Some(raw) = names
        .iter()
        .find_map(|(raw, qualified)| (qualified == entry).then_some(raw))
    else {
        return fail(format!("MIR symbol missing for {entry}"));
    };
    if result.schema.as_ref().is_some_and(|s| s.entry != *raw) {
        return fail(format!("extracted entry does not match {entry}"));
    }
    fn rename(e: &mut Expr, names: &BTreeMap<String, String>) {
        if let Expr::Op { op, args } = e {
            if let Some(name) = op.strip_prefix("call:").and_then(|s| names.get(s)) {
                *op = format!("call:{name}");
            }
            for a in args {
                rename(a, names)
            }
        }
    }
    if let Some(schema) = &mut result.schema {
        for node in &mut schema.nodes {
            if let Some(qualified) = names.get(&node.id) {
                node.id = qualified.clone();
            }
            for binding in &mut node.bindings {
                let mut expr = binding.expr();
                rename(&mut expr, &names);
                binding.op = match &expr {
                    Expr::Op { op, .. } => op.clone(),
                    _ => unreachable!(),
                };
                binding.args = match expr {
                    Expr::Op { args, .. } => args,
                    _ => unreachable!(),
                };
            }
        }
        schema.entry = entry.into();
    }
    result
}
