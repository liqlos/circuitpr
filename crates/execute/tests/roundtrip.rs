use circuit_execute::{Options, Outcome, execute, function, generate, kani, scenario, validate};
use circuit_model::{Binding, Expr as E, Node, Output, Port, Scenario, Schema, Value};
use std::{collections::BTreeMap, fs, process::Command};

fn op(name: &str, args: Vec<E>) -> E {
    E::op(name, args)
}
fn r(name: &str) -> E {
    E::var(name)
}
fn quote() -> Schema {
    let node = Node {
        id: "quote".into(),
        kind: "pure".into(),
        inputs: vec![Port::new("amount", "u32")],
        bindings: vec![
            Binding::new("upper", op("ge", vec![r("amount"), E::u32(5_000_000)])),
            Binding::new(
                "tariff",
                op("if", vec![r("upper"), E::u32(10_000), E::u32(15_000)]),
            ),
            Binding::new("fee", op("min", vec![r("amount"), r("tariff")])),
            Binding::new("net", op("sub_exact", vec![r("amount"), r("fee")])),
        ],
        results: vec![Output::new("fee"), Output::new("net")],
        ..Node::default()
    };
    Schema {
        entry: "quote".into(),
        nodes: vec![node],
        ..Schema::default()
    }
}
#[test]
fn generated_quote_compiles_and_matches_native() {
    let schema = quote();
    assert!(validate(&schema).is_empty());
    let generated = generate(&schema).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("lib.rs");
    let mut code = generated.files["src/lib.rs"].clone();
    code.push_str(
        r#"
#[test] fn native(){
  for x in [0u32,1,14999,15000,15001,4999999,5000000,5000001,u32::MAX]{
    let fee = x.min(if x>=5_000_000{10_000}else{15_000});
    assert_eq!(quote(x),(fee,x-fee));
  }
}
"#,
    );
    fs::write(&src, code).unwrap();
    let bin = dir.path().join("native");
    let output = Command::new("rustc")
        .args(["--edition=2024", "--test"])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(Command::new(&bin).status().unwrap().success());
    for x in [
        0u32,
        1,
        14999,
        15000,
        15001,
        4999999,
        5000000,
        5000001,
        u32::MAX,
    ] {
        let inputs = BTreeMap::from([("amount".into(), Value::U32(x))]);
        let result = execute(&schema, "quote", &inputs, &Options::default());
        let fee = x.min(if x >= 5_000_000 { 10_000 } else { 15_000 });
        assert!(
            matches!(result.outcome,Outcome::Returned{values} if values==vec![Value::U32(fee),Value::U32(x-fee)])
        );
        assert_eq!(result.trace.len(), 4);
    }
    assert!(function(&schema, "quote").unwrap().contains("checked_sub"));
    assert!(kani(&schema).unwrap().contains("#[kani::proof]"));
}
#[test]
fn lazy_branches_and_overflow() {
    let mut s = quote();
    s.nodes[0].bindings = vec![Binding::new(
        "net",
        op(
            "if",
            vec![
                op("eq", vec![r("amount"), E::u32(0)]),
                E::u32(0),
                op("sub_exact", vec![r("amount"), E::u32(1)]),
            ],
        ),
    )];
    s.nodes[0].results = vec![Output::new("net")];
    for (x, y) in [(0, 0), (1, 0), (2, 1)] {
        let result = execute(
            &s,
            "quote",
            &BTreeMap::from([("amount".into(), Value::U32(x))]),
            &Options::default(),
        );
        assert!(matches!(result.outcome,Outcome::Returned{values} if values==vec![Value::U32(y)]));
    }
    s.nodes[0].bindings = vec![Binding::new(
        "net",
        op("sub_exact", vec![r("amount"), E::u32(1)]),
    )];
    assert!(matches!(
        execute(
            &s,
            "quote",
            &BTreeMap::from([("amount".into(), Value::U32(0))]),
            &Options::default()
        )
        .outcome,
        Outcome::Panic { .. }
    ));
}
#[test]
fn unknown_and_scenario_feedback() {
    let mut s = quote();
    s.nodes[0].bindings = vec![Binding::new(
        "net",
        op("sub_exact", vec![r("amount"), E::u32(1)]),
    )];
    s.nodes[0].results = vec![Output::new("net")];
    let run = scenario(
        &s,
        &Scenario {
            name: "feedback".into(),
            node: "quote".into(),
            rows: vec![
                BTreeMap::from([("amount".into(), Value::U32(3))]),
                BTreeMap::new(),
                BTreeMap::new(),
            ],
            feedback: BTreeMap::from([("amount".into(), "net".into())]),
        },
    );
    assert_eq!(run.runs.len(), 3);
    assert!(
        matches!(&run.runs[2].outcome,Outcome::Returned{values} if values==&vec![Value::U32(0)])
    );
    s.nodes[0].bindings.clear();
    s.nodes[0].results.clear();
    s.nodes[0].outputs = vec![Port::new("result", "u32")];
    let input = BTreeMap::from([("amount".into(), Value::U32(3))]);
    assert!(matches!(
        execute(&s, "quote", &input, &Options::default()).outcome,
        Outcome::Open { .. }
    ));
    let options = Options {
        substitutions: BTreeMap::from([("quote".into(), vec![Value::U32(2)])]),
        ..Options::default()
    };
    let result = execute(&s, "quote", &input, &options);
    assert!(result.trace[0].simulated);
    assert!(matches!(result.outcome, Outcome::Returned { .. }));
}

#[test]
fn nested_calls_manual_modules_and_units() {
    use circuit_model::{Implementation, Mode};
    let mut s = quote();
    let manual = Node {
        id: "adjust".into(),
        kind: "component".into(),
        inputs: vec![Port::new("net", "u32")],
        outputs: vec![Port::new("out", "u32")],
        implementation: Some(Implementation {
            mode: Mode::Manual,
            symbol: "partner::adjust".into(),
            file: Some("src/partner.rs".into()),
        }),
        ..Node::default()
    };
    s.nodes.push(manual);
    let files = BTreeMap::from([(
        "src/partner.rs".into(),
        "pub fn adjust(net: u32) -> u32 { net / 2 }\n".into(),
    )]);
    let generated = circuit_execute::generate_with_manual(&s, &files).unwrap();
    let temp = tempfile::tempdir().unwrap();
    for (name, source) in generated.files {
        let path = temp.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    let out = Command::new("cargo")
        .args(["check", "--offline", "--quiet"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    s.nodes[0].inputs[0].unit = Some("USD".into());
    s.nodes[0].bindings.push(Binding::new(
        "bad",
        op("add_exact", vec![r("amount"), r("other")]),
    ));
    s.nodes[0].inputs.push(Port {
        id: "other".into(),
        ty: "u32".into(),
        unit: Some("EUR".into()),
    });
    assert!(validate(&s).iter().any(|d| d.code == "unit"));
}

#[test]
fn generated_source_can_be_lifted_and_executed() {
    let s = quote();
    let generated = generate(&s).unwrap();
    let source = generated.files["src/lib.rs"].clone();
    let files = BTreeMap::from([("src/lib.rs".into(), source)]);
    let lifted = circuit_lift::lift(&files, "quote").unwrap();
    assert!(lifted.diagnostics.is_empty(), "{:?}", lifted.diagnostics);
    assert!(
        validate(&lifted.schema).is_empty(),
        "{:?}",
        validate(&lifted.schema)
    );
    for x in [0, 1, 14999, 15000, 4999999, 5000000, 5000001, u32::MAX] {
        let input = BTreeMap::from([("amount".into(), Value::U32(x))]);
        let a = execute(&s, "quote", &input, &Options::default());
        let b = execute(
            &lifted.schema,
            &lifted.schema.entry,
            &input,
            &Options::default(),
        );
        match (a.outcome, b.outcome) {
            (Outcome::Returned { values: a }, Outcome::Returned { values: b }) => {
                assert_eq!(a, b, "at {x}")
            }
            (a, b) => panic!("unexpected {a:?} {b:?}"),
        }
    }
}

#[test]
fn payout_quota_sequence_changes_second_decision() {
    let allocate = Node {
        id: "allocate".into(),
        kind: "pure".into(),
        inputs: vec![Port::new("net", "u32"), Port::new("remaining", "u32")],
        bindings: vec![
            Binding::new("accepted", op("le", vec![r("net"), r("remaining")])),
            Binding::new(
                "left",
                op(
                    "if",
                    vec![
                        r("accepted"),
                        op("sub_exact", vec![r("remaining"), r("net")]),
                        r("remaining"),
                    ],
                ),
            ),
        ],
        results: vec![Output::new("accepted"), Output::new("left")],
        outputs: vec![
            Port::new("accepted_out", "bool"),
            Port::new("left_out", "u32"),
        ],
        ..Node::default()
    };
    let mut s = quote();
    s.nodes.push(allocate);
    let run = |first_net: u32| {
        scenario(
            &s,
            &Scenario {
                name: "quota".into(),
                node: "allocate".into(),
                rows: vec![
                    BTreeMap::from([
                        ("net".into(), Value::U32(first_net)),
                        ("remaining".into(), Value::U32(4_990_000)),
                    ]),
                    BTreeMap::from([("net".into(), Value::U32(5_000))]),
                ],
                feedback: BTreeMap::from([("remaining".into(), "left_out".into())]),
            },
        )
    };
    assert!(
        matches!(&run(4_990_000).runs[1].outcome,Outcome::Returned{values} if values==&vec![Value::Bool(false),Value::U32(0)])
    );
    assert!(
        matches!(&run(4_985_000).runs[1].outcome,Outcome::Returned{values} if values==&vec![Value::Bool(true),Value::U32(0)])
    );
}

#[test]
fn formula_editing_and_roundtrip() {
    use circuit_execute::{format_formula, parse_formula};
    let s = quote();
    let cases = [
        ("amount ≥ 5_000_000", "bool", "upper"),
        ("if upper { 10_000 } else { 15_000 }", "u32", "tariff"),
        ("min(amount, tariff)", "u32", "fee"),
        ("div_ceil(amount, tariff)", "u32", "fee"),
        ("amount.div_ceil(tariff)", "u32", "fee"),
        ("amount - fee", "u32", "net"),
        ("if(upper, 10_000, 15_000)", "u32", "tariff"),
        ("amount.wrapping_add(1)", "u32", "fee"),
        ("amount.saturating_sub(1)", "u32", "fee"),
        ("!(upper && amount <= 5_000_000)", "bool", "tariff"),
        ("(amount as u64) + 1u64", "u64", "fee"),
    ];
    for (text, ty, binding) in cases {
        let expr = parse_formula(text, ty, &s, "quote", binding)
            .unwrap_or_else(|e| panic!("{text}: {e:#}"));
        let formatted = format_formula(&expr);
        let again = parse_formula(&formatted, ty, &s, "quote", binding)
            .unwrap_or_else(|e| panic!("{formatted}: {e:#}"));
        assert_eq!(expr, again, "{text} -> {formatted}");
    }
    assert!(parse_formula("amount + true", "u32", &s, "quote", "fee").is_err());
    assert!(parse_formula("std::fs::read(\"x\")", "u32", &s, "quote", "fee").is_err());
    assert!(parse_formula("net + 1", "u32", &s, "quote", "fee").is_err());
    assert!(parse_formula("4294967296", "u32", &s, "quote", "fee").is_err());
}

#[test]
fn formula_on_payout_example() {
    use circuit_execute::{format_formula, parse_formula};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/payouts/circuit.json");
    let schema: circuit_model::Schema =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let mut checked = 0;
    for n in &schema.nodes {
        for b in &n.bindings {
            // Use an explicit typed expression from the example and its known result type.
            let ty = match b.op.as_str() {
                "ge" | "gt" | "le" | "lt" | "eq" | "ne" => "bool",
                "if" | "min" | "sub_exact" | "add_exact" => "u32",
                _ => continue,
            };
            let text = format_formula(&b.expr());
            if let Ok(parsed) = parse_formula(&text, ty, &schema, &n.id, &b.id) {
                assert_eq!(parsed, b.expr(), "{}/{}: {text}", n.id, b.id);
                checked += 1;
            }
        }
    }
    assert!(checked > 0);
}

#[test]
fn ceiling_division_validation_rejects_signed_integers() {
    let mut schema = quote();
    let node = &mut schema.nodes[0];
    node.inputs = vec![Port::new("amount", "i32")];
    node.bindings = vec![Binding::new(
        "fee",
        op("div_ceil", vec![r("amount"), E::Val(Value::I32(2))]),
    )];
    node.results = vec![Output::new("fee")];
    let diagnostics = validate(&schema);
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("unsigned")),
        "{diagnostics:?}"
    );
}
