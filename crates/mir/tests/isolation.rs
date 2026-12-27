use circuit_execute::{Options, Outcome, execute};
use circuit_model::Value;
use std::{collections::BTreeMap, fs, process::Command};

fn mir(source: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("source.rs");
    let output = dir.path().join("source.mir");
    fs::write(&src, source).unwrap();
    let status = Command::new("rustc")
        .args(["--crate-type", "lib", "--edition=2024", "--emit=mir"])
        .arg(&src)
        .arg("-o")
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success());
    fs::read_to_string(output).unwrap()
}

fn output(schema: &circuit_model::Schema, x: u32) -> Value {
    let inputs = BTreeMap::from([("arg0".into(), Value::U32(x))]);
    match execute(schema, &schema.entry, &inputs, &Options::default()).outcome {
        Outcome::Returned { mut values } => values.remove(0),
        other => panic!("{other:?}"),
    }
}

#[test]
fn unrelated_cleanup_and_function_pointers_do_not_block_the_entry() {
    let source = r#"
pub fn selected(x: u32) -> u32 { helper(x) }
fn helper(x: u32) -> u32 { x.wrapping_add(1) }
pub fn unrelated(x: u32) -> usize {
    let boxed = Box::new(x);
    std::hint::black_box(&boxed);
    1
}
pub fn callback(f: fn(u32) -> u32) -> u32 { f(1) }
pub struct A;
impl A { pub fn expect(x: u32) -> u32 { x } }
"#;
    let first = mir(source);
    assert!(first.contains("(cleanup):"));
    let second = mir(&source.replace("wrapping_add(1)", "wrapping_add(2)"));
    for (text, expected) in [(&first, 1), (&second, 2)] {
        let parsed = circuit_mir::parse(text, "selected");
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let schema = parsed.schema.unwrap();
        assert_eq!(schema.nodes.len(), 2);
        assert_eq!(output(&schema, 0), Value::U32(expected));
        assert_eq!(output(&schema, u32::MAX), Value::U32(expected - 1));
    }
    let unrelated = circuit_mir::parse(&first, "unrelated");
    assert!(unrelated.schema.is_none());
    assert!(!unrelated.diagnostics.is_empty());
}

#[test]
fn duplicates_only_block_the_name_that_is_used() {
    let clean = "fn selected(_1: u32) -> u32 {\n    bb0: {\n        _0 = copy _1;\n        return;\n    }\n}\n";
    let other = clean.replace("selected", "other");
    let text = format!("{clean}{other}{other}");
    assert!(circuit_mir::parse(&text, "selected").schema.is_some());
    let ambiguous = circuit_mir::parse(&text, "other");
    assert!(ambiguous.schema.is_none());
    assert!(ambiguous.diagnostics[0].message.contains("ambiguous"));
}

#[test]
fn unreachable_cleanup_is_ignored_but_reachable_cleanup_is_open() {
    let base = "fn selected(_1: u32) -> u32 {\n    bb0: {\n        _0 = copy _1;\n        return;\n    }\n    bb1 (cleanup): {\n        resume;\n    }\n}\n";
    assert!(circuit_mir::parse(base, "selected").schema.is_some());
    let reached = base.replace("_0 = copy _1;\n        return;", "goto -> bb1;");
    let parsed = circuit_mir::parse(&reached, "selected");
    assert!(parsed.schema.is_none());
    assert!(parsed.diagnostics[0].message.contains("cleanup"));
    let unwinds = "fn selected(_1: u32) -> u32 {\n    bb0: {\n        _0 = helper(copy _1) -> [return: bb1, unwind: bb2];\n    }\n    bb1: {\n        return;\n    }\n    bb2 (cleanup): {\n        resume;\n    }\n}\nfn helper(_1: u32) -> u32 {\n    bb0: {\n        _0 = copy _1;\n        return;\n    }\n}\n";
    let parsed = circuit_mir::parse(unwinds, "selected");
    assert!(parsed.schema.is_none());
    assert!(parsed.diagnostics[0].message.contains("unwind"));
}

#[test]
fn reachable_opaque_code_and_ambiguous_calls_stay_open() {
    let text = mir("pub fn selected(x:u32)->u32 { helper(x) }\n\
         fn helper(x:u32)->u32 { std::hint::black_box(x) }");
    let opaque = circuit_mir::parse(&text, "selected");
    assert!(opaque.schema.is_none(), "{:?}", opaque.schema);
    assert_eq!(opaque.diagnostics[0].symbol, "helper");

    let text = "fn selected(_1: u32) -> u32 {\n    bb0: {\n        _0 = helper(copy _1) -> [return: bb1, unwind continue];\n    }\n    bb1: {\n        return;\n    }\n}\n";
    let helper = "fn helper(_1: u32) -> u32 {\n    bb0: {\n        _0 = copy _1;\n        return;\n    }\n}\n";
    let ambiguous = circuit_mir::parse(&format!("{text}{helper}{helper}"), "selected");
    assert!(ambiguous.schema.is_none());
    assert!(ambiguous.diagnostics[0].message.contains("ambiguous"));
}

#[test]
fn source_mappings_outside_the_reachable_graph_do_not_block_binding() {
    let text = mir("pub fn selected(x:u32)->u32 { x }");
    let sources = BTreeMap::from([
        (
            "selected".into(),
            "pub fn selected(x:u32)->u32 { x }".into(),
        ),
        ("other::missing".into(), "not valid Rust".into()),
    ]);
    let extracted = circuit_mir::parse_with_sources(&text, "selected", &sources);
    assert!(extracted.schema.is_some(), "{:?}", extracted.diagnostics);
    let sources = BTreeMap::from([
        (
            "a::selected".into(),
            "pub fn selected(x:u32)->u32 { x }".into(),
        ),
        (
            "b::selected".into(),
            "pub fn selected(x:u32)->u32 { x }".into(),
        ),
    ]);
    let extracted = circuit_mir::parse_with_sources(&text, "a::selected", &sources);
    assert!(extracted.schema.is_none());
    assert!(extracted.diagnostics[0].message.contains("ambiguous"));
}
