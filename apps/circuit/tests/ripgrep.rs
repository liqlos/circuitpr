use anyhow::{Context, Result, ensure};
use circuit::{
    project::Workspace,
    verify::{self, Cache, Settings},
};
use circuit_execute::{Outcome, execute};
use circuit_model::{Binding, Expr, Node, Output, Port, Schema, Value};
use circuit_prove::Status;
use std::{collections::BTreeMap, fs, path::Path, process::Command};

const LETTER: &str = "matcher::interpolate::is_valid_cap_letter";
const PARSER: &str = "matcher::interpolate::find_cap_ref";

fn letter_spec() -> Schema {
    let b = || Expr::var("b");
    let byte = |v| Expr::Val(Value::U8(v));
    let range = |lo, hi| {
        Expr::op(
            "and",
            vec![
                Expr::op("ge", vec![b(), byte(lo)]),
                Expr::op("le", vec![b(), byte(hi)]),
            ],
        )
    };
    let rule = Expr::op(
        "or",
        vec![
            Expr::op("or", vec![range(b'0', b'9'), range(b'A', b'Z')]),
            Expr::op(
                "or",
                vec![range(b'a', b'z'), Expr::op("eq", vec![b(), byte(b'_')])],
            ),
        ],
    );
    let node = Node {
        id: LETTER.into(),
        kind: "pure".into(),
        inputs: vec![Port::new("b", "u8")],
        outputs: vec![Port::new("valid", "bool")],
        bindings: vec![Binding::new("valid", rule)],
        results: vec![Output::new("valid")],
        ..Default::default()
    };
    Schema {
        entry: LETTER.into(),
        nodes: vec![node],
        ..Default::default()
    }
}

fn evaluate(schema: &Schema, b: u8) -> Result<bool> {
    let inputs = BTreeMap::from([("b".into(), Value::U8(b))]);
    match execute(schema, &schema.entry, &inputs, &Default::default()).outcome {
        Outcome::Returned { values } => match values.as_slice() {
            [Value::Bool(v)] => Ok(*v),
            _ => anyhow::bail!("unexpected return {values:?}"),
        },
        other => anyhow::bail!("execution did not return: {other:?}"),
    }
}

// Compile the exact private function, unchanged, outside its original module.
// This exercises rustc's execution of the fragment, without running Cargo build scripts.
fn native_table(source: &str, location: &circuit_lift::Location, dir: &Path) -> Result<Vec<u8>> {
    let span = &location.function;
    let fragment = source
        .get(span.start..span.end)
        .context("invalid function span")?;
    let wrapper = format!(
        "{fragment}\nfn main() {{ use std::io::Write; let bytes: Vec<u8> = (0..=255u8).map(|b| is_valid_cap_letter(&b) as u8).collect(); std::io::stdout().write_all(&bytes).unwrap(); }}"
    );
    let src = dir.join("fragment.rs");
    let exe = dir.join(format!("fragment{}", std::env::consts::EXE_SUFFIX));
    fs::write(&src, wrapper)?;
    let build = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--edition=2024", "--crate-name", "circuit_fragment"])
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()?;
    ensure!(
        build.status.success(),
        "rustc: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(exe).output()?;
    ensure!(
        run.status.success(),
        "fragment failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    ensure!(run.stdout.len() == 256, "invalid native table length");
    Ok(run.stdout)
}

fn verify_letter(w: &Workspace) -> verify::Check {
    let report = verify::run(w, &Settings::default(), &mut Cache::default(), |_, _| {});
    report
        .checks
        .into_iter()
        .find(|c| c.node == LETTER)
        .expect("letter check missing")
}

#[test]
#[ignore = "requires the local research/ripgrep checkout and Z3"]
fn real_ripgrep_capture_names() -> Result<()> {
    let z3 = Command::new(verify::solver())
        .arg("-version")
        .output()
        .context("Z3 is required")?;
    ensure!(z3.status.success(), "Z3 is required");
    let lab = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/ripgrep/work");
    let spec = letter_spec();
    let mut tables = Vec::new();
    for side in ["base", "head"] {
        let root = lab.join(side);
        ensure!(
            root.join("Cargo.toml").is_file(),
            "missing {}",
            root.display()
        );
        let files = circuit::project::read_files(&root)?;
        let w = Workspace::from(files.clone(), Some(spec.clone()), LETTER)?;
        let check = verify_letter(&w);
        assert_eq!(check.status, Status::Proved, "{side}: {}", check.reason);
        let loc = w
            .view
            .locations
            .iter()
            .find(|l| l.node == LETTER)
            .context("missing location")?;
        let source = files.get(&loc.function.file).context("missing source")?;
        let temp = tempfile::tempdir()?;
        let native = native_table(source, loc, temp.path())?;
        for b in 0..=255u8 {
            let expected = b.is_ascii_alphanumeric() || b == b'_';
            assert_eq!(native[b as usize] != 0, expected, "{side} native {b}");
            assert_eq!(evaluate(&spec, b)?, expected, "{side} spec {b}");
            assert_eq!(evaluate(&w.raw, b)?, expected, "{side} extracted {b}");
        }
        tables.push(native);
    }
    assert_eq!(tables[0], tables[1]);

    let files = circuit::project::read_files(&lab.join("head"))?;
    let path = "crates/matcher/src/interpolate.rs";
    let old = files.get(path).context("missing matcher source")?;
    let before = "b'_' => true";
    ensure!(old.matches(before).count() == 1, "mutation anchor changed");
    let mutated = old.replacen(before, "b'-' => true", 1);
    let mut files = files;
    files.insert(path.into(), mutated.clone());
    let w = Workspace::from(files, Some(spec.clone()), LETTER)?;
    let check = verify_letter(&w);
    assert_eq!(check.status, Status::Refuted, "{}", check.reason);
    assert_eq!(check.example.as_ref().and_then(|e| e.differs), Some(true));
    let loc = w
        .view
        .locations
        .iter()
        .find(|l| l.node == LETTER)
        .context("missing mutated location")?;
    let temp = tempfile::tempdir()?;
    let native = native_table(&mutated, loc, temp.path())?;
    for b in 0..=255u8 {
        assert_eq!(native[b as usize] != 0, evaluate(&w.raw, b)?, "mutated {b}");
    }
    let differences: Vec<_> = (0..=255u8)
        .filter(|&b| (native[b as usize] != 0) != (b.is_ascii_alphanumeric() || b == b'_'))
        .collect();
    assert_eq!(differences, vec![b'-', b'_']);

    let w = Workspace::open(&lab.join("head"), PARSER)?;
    let parser = w.raw.entry_node().context("missing parser")?;
    assert_eq!(parser.kind, "opaque");
    let diag = w
        .view
        .diagnostics
        .iter()
        .find(|d| d.node == PARSER)
        .context("missing parser diagnostic")?;
    assert!(!diag.message.is_empty());
    Ok(())
}

fn item_fragment(source: &str, span: proc_macro2::Span) -> Result<&str> {
    fn offset(s: &str, p: proc_macro2::LineColumn) -> Option<usize> {
        let mut start = 0;
        for _ in 1..p.line {
            start += s.get(start..)?.find('\n')? + 1;
        }
        let tail = s.get(start..)?;
        Some(
            start
                + tail
                    .char_indices()
                    .nth(p.column)
                    .map_or(tail.len(), |(i, _)| i),
        )
    }
    let start = offset(source, span.start()).context("invalid start")?;
    let end = offset(source, span.end()).context("invalid end")?;
    source.get(start..end).context("invalid source span")
}

fn capture_record(bytes: &[u8], out: &mut Vec<u8>) {
    let none = |out: &mut Vec<u8>| out.push(0);
    if bytes.first() != Some(&b'$') {
        none(out);
        return;
    }
    let brace = bytes.get(1) == Some(&b'{');
    let start = if brace { 2 } else { 1 };
    let mut end = start;
    while bytes
        .get(end)
        .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        end += 1;
    }
    if end == start {
        none(out);
        return;
    }
    let name = &bytes[start..end];
    if brace {
        if bytes.get(end) != Some(&b'}') {
            none(out);
            return;
        }
        end += 1;
    }
    let number = name.iter().try_fold(0u32, |n, &b| {
        if b.is_ascii_digit() {
            n.checked_mul(10)?.checked_add(u32::from(b - b'0'))
        } else {
            None
        }
    });
    out.push(if number.is_some() { 1 } else { 2 });
    out.extend_from_slice(&(end as u32).to_le_bytes());
    if let Some(n) = number {
        out.extend_from_slice(&u64::from(n).to_le_bytes());
    } else {
        out.extend_from_slice(&(name.len() as u32).to_le_bytes());
        out.extend_from_slice(name);
    }
}

#[test]
#[ignore = "requires the local research/ripgrep checkout"]
fn real_ripgrep_capture_parser_native_boundary() -> Result<()> {
    use std::io::Write;
    use syn::spanned::Spanned;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/ripgrep/work/head");
    ensure!(
        root.join("Cargo.toml").is_file(),
        "missing {}",
        root.display()
    );
    let w = Workspace::open(&root, PARSER)?;
    ensure!(
        w.raw.entry_node().is_some_and(|n| n.kind == "opaque"),
        "parser unexpectedly considered pure"
    );
    let diagnostic = w
        .view
        .diagnostics
        .iter()
        .find(|d| d.node == PARSER)
        .context("missing diagnostic")?;
    ensure!(
        diagnostic.message.contains("unsupported return type"),
        "unexpected blocker: {}",
        diagnostic.message
    );
    let source = w
        .files
        .get("crates/matcher/src/interpolate.rs")
        .context("missing source")?;
    let parsed = syn::parse_file(source)?;
    let mut fragments = Vec::new();
    for item in &parsed.items {
        let selected = match item {
            syn::Item::Struct(s) => s.ident == "CaptureRef",
            syn::Item::Enum(e) => e.ident == "Ref",
            syn::Item::Fn(f) => {
                f.sig.ident == "find_cap_ref" || f.sig.ident == "is_valid_cap_letter"
            }
            _ => false,
        };
        if selected {
            fragments.push(item_fragment(source, item.span())?);
        }
    }
    ensure!(fragments.len() == 4, "source layout changed");
    let wrapper = format!(
        r#"{}
fn main() {{
    use std::io::{{Read, Write}};
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let mut pos = 0;
    let mut out = Vec::new();
    while pos < input.len() {{
        let len = u32::from_le_bytes(input[pos..pos+4].try_into().unwrap()) as usize;
        pos += 4;
        let bytes = &input[pos..pos+len]; pos += len;
        match find_cap_ref(bytes) {{
            None => out.push(0),
            Some(cap) => {{
                match cap.cap {{
                    Ref::Number(n) => {{
                        out.push(1); out.extend_from_slice(&(cap.end as u32).to_le_bytes());
                        out.extend_from_slice(&(n as u64).to_le_bytes());
                    }}
                    Ref::Named(name) => {{
                        out.push(2); out.extend_from_slice(&(cap.end as u32).to_le_bytes());
                        out.extend_from_slice(&(name.len() as u32).to_le_bytes());
                        out.extend_from_slice(name.as_bytes());
                    }}
                }}
            }}
        }}
    }}
    std::io::stdout().write_all(&out).unwrap();
}}
"#,
        fragments.join("\n")
    );
    let temp = tempfile::tempdir()?;
    let src = temp.path().join("parser.rs");
    let exe = temp
        .path()
        .join(format!("parser{}", std::env::consts::EXE_SUFFIX));
    fs::write(&src, wrapper)?;
    let build = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--edition=2024", "--crate-name", "circuit_parser"])
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()?;
    ensure!(
        build.status.success(),
        "rustc: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let mut input = Vec::new();
    let mut expected = Vec::new();
    let mut case = |bytes: &[u8]| {
        input.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        input.extend_from_slice(bytes);
        capture_record(bytes, &mut expected);
    };
    case(b"");
    for a in 0..=255u8 {
        case(&[a]);
        for b in 0..=255u8 {
            case(&[a, b]);
            case(&[b'$', a, b]);
        }
        case(&[b'$', b'{', a, b'}']);
    }
    for bytes in [
        b"$4294967295".as_slice(),
        b"$4294967296",
        b"${4294967296}",
        b"${name}",
        b"${name",
        b"$name.more",
        b"${}",
        b"$00000000000000000000001",
    ] {
        case(bytes);
    }
    let mut child = Command::new(exe)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .context("missing stdin")?
        .write_all(&input)?;
    let output = child.wait_with_output()?;
    ensure!(output.status.success(), "parser fragment failed");
    assert_eq!(output.stdout.len(), expected.len());
    if output.stdout != expected {
        let i = output
            .stdout
            .iter()
            .zip(&expected)
            .position(|(a, b)| a != b)
            .unwrap();
        anyhow::bail!("native parser differs from independent reference at output byte {i}");
    }
    Ok(())
}
