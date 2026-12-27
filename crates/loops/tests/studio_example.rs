use circuit_loops::{Options, Status, check_source, extract, from_node};
use circuit_model::Schema;

const SOURCE: &str = include_str!("../../../examples/chunks/src/lib.rs");
const SCHEMA: &str = include_str!("../../../examples/chunks/circuit.json");

#[test]
fn studio_example_matches_its_source() {
    let schema: Schema = serde_json::from_str(SCHEMA).unwrap();
    for node in &schema.nodes {
        let expected = from_node(node).unwrap();
        assert_eq!(extract(SOURCE, node.symbol()).unwrap(), expected);
    }
}

#[test]
fn rejects_mutations_outside_supported_syntax() {
    for source in [
        SOURCE.replace("wrapping_add(x & 15u32)", "wrapping_sub(x & 15u32)"),
        SOURCE.replace("x & 15u32", "x & 15u32 != 0"),
        SOURCE.replace("let mut acc: u32 = 0;", "let mut acc: u32 = 1;"),
        SOURCE.replace(
            "part = part.wrapping_add",
            "panic!(); part = part.wrapping_add",
        ),
        SOURCE.replace("pub fn sum_pairs", "#[cfg(any())] pub fn sum_pairs"),
        SOURCE.replace(
            "pub fn sum_pairs",
            "use std::primitive::u8; pub fn sum_pairs",
        ),
    ] {
        assert!(extract(&source, "sum_pairs").is_err(), "{source}");
    }
}

#[test]
fn altered_tail_is_refuted_when_solver_available() {
    let options = Options::default();
    if std::process::Command::new(&options.solver)
        .arg("-version")
        .output()
        .is_err()
    {
        return;
    }
    let schema: Schema = serde_json::from_str(SCHEMA).unwrap();
    let spec = from_node(schema.entry_node().unwrap()).unwrap();
    let good = check_source(SOURCE, "sum_pairs", &spec, &options);
    assert!(matches!(good.status, Status::Proved), "{}", good.reason);
    let bad = SOURCE.replace("xs.chunks(2)", "xs.chunks_exact(2)");
    let report = check_source(&bad, "sum_pairs", &spec, &options);
    assert!(
        matches!(report.status, Status::Refuted),
        "{}",
        report.reason
    );
}
