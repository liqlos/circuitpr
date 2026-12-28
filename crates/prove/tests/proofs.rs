use circuit_model::{Binding, Expr, Node, Output, Port, Schema, Value};
use circuit_prove::{Options, Status, compare};

fn quote(inclusive: bool, tariff: u32) -> Schema {
    let v = Expr::var;
    let op = Expr::op;
    Schema {
        entry: "quote".into(),
        nodes: vec![Node {
            id: "quote".into(),
            kind: "pure".into(),
            inputs: vec![Port::new("amount", "u32")],
            bindings: vec![
                Binding::new(
                    "upper",
                    op(
                        if inclusive { "gt" } else { "ge" },
                        vec![v("amount"), Expr::u32(5_000_000)],
                    ),
                ),
                Binding::new(
                    "rate",
                    op("if", vec![v("upper"), Expr::u32(10_000), Expr::u32(tariff)]),
                ),
                Binding::new("fee", op("min", vec![v("amount"), v("rate")])),
                Binding::new("net", op("sub_exact", vec![v("amount"), v("fee")])),
            ],
            results: vec![Output::new("fee"), Output::new("net")],
            ..Node::default()
        }],
        ..Schema::default()
    }
}
fn opts() -> Options {
    Options {
        solver: std::env::var("CIRCUIT_Z3").ok(),
        ..Options::default()
    }
}
fn has_solver() -> bool {
    let bin = std::env::var("CIRCUIT_Z3").unwrap_or_else(|_| "z3".into());
    let ok = std::process::Command::new(bin)
        .arg("-version")
        .output()
        .is_ok();
    assert!(ok || std::env::var_os("CIRCUIT_REQUIRE_Z3").is_none());
    ok
}
#[test]
fn quote_threshold_and_safety() {
    if !has_solver() {
        return;
    }
    let r = compare(&quote(false, 15_000), &quote(true, 15_000), &opts());
    assert_eq!(r.status, Status::Refuted, "{}", r.reason);
    assert_eq!(r.witness.unwrap()["amount"], Value::U32(5_000_000));
    assert_eq!(r.safety.left, Status::Proved);
    assert_eq!(r.safety.right, Status::Proved);
    assert!(r.intervals_complete);
    assert_eq!(r.intervals.len(), 1);
    assert_eq!(
        (r.intervals[0].start, r.intervals[0].end),
        (5_000_000, 5_000_000)
    );
}
#[test]
fn equal_and_changed_tariff() {
    if !has_solver() {
        return;
    }
    let a = quote(false, 15_000);
    let same = compare(&a, &a, &opts());
    assert_eq!(same.status, Status::Proved);
    let changed = compare(&a, &quote(false, 12_000), &opts());
    assert_eq!(changed.status, Status::Refuted);
    assert!(changed.intervals_complete);
    assert_eq!(changed.intervals.len(), 1);
    assert_eq!(
        (changed.intervals[0].start, changed.intervals[0].end),
        (12_001, 4_999_999)
    );
}
#[test]
fn serialized_null_effects_are_open() {
    let mut schema = quote(false, 15_000);
    schema.nodes[0].effects = Some(serde_json::Value::Null);
    let wire = serde_json::to_string(&schema).unwrap();
    let decoded: Schema = serde_json::from_str(&wire).unwrap();
    assert!(decoded.nodes[0].has_effects());
    let report = compare(&decoded, &decoded, &Options::default());
    assert_eq!(report.status, Status::Open);
    assert!(
        report.reason.contains("declares effects"),
        "{}",
        report.reason
    );
}

#[test]
fn missing_solver_and_cancel_are_open() {
    let a = quote(false, 15_000);
    let o = Options {
        solver: Some("/nonexistent/circuit-z3".into()),
        ..Options::default()
    };
    assert_eq!(compare(&a, &a, &o).status, Status::Open);
    let o = Options {
        cancel: Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
            true,
        ))),
        ..opts()
    };
    assert_eq!(compare(&a, &a, &o).status, Status::Open);
}
#[test]
fn unknown_manual_is_not_a_proof() {
    let mut a = quote(false, 15_000);
    a.nodes[0].kind = "component".into();
    assert_eq!(compare(&a, &a, &opts()).status, Status::Open);
}
#[test]
fn equal_panic_is_not_safe() {
    if !has_solver() {
        return;
    }
    let mut a = quote(false, 15_000);
    a.nodes[0].bindings = vec![Binding::new(
        "bad",
        Expr::op("sub_exact", vec![Expr::u32(0), Expr::u32(1)]),
    )];
    a.nodes[0].results = vec![Output::new("bad")];
    let r = compare(&a, &a, &opts());
    assert_eq!(r.status, Status::Proved);
    assert_eq!(r.safety.left, Status::Refuted);
    assert_eq!(r.safety.right, Status::Refuted);
}

#[test]
fn independent_interpreter_checks_integer_edges() {
    if !has_solver() {
        return;
    }
    use circuit_execute::{Outcome, execute};
    let cases = [
        (Value::I8(-128), Value::I8(-1)),
        (Value::I8(127), Value::I8(2)),
        (Value::I8(-3), Value::I8(2)),
        (Value::U8(255), Value::U8(2)),
        (Value::U8(0), Value::U8(1)),
        (Value::U8(128), Value::U8(8)),
        (Value::U8(1), Value::U8(0)),
    ];
    for op in [
        "add_exact",
        "sub_exact",
        "mul_exact",
        "add_wrapping",
        "sub_wrapping",
        "mul_wrapping",
        "add_saturating",
        "sub_saturating",
        "mul_saturating",
        "div",
        "rem",
        "shl",
        "shr",
        "bitand",
        "bitor",
        "bitxor",
        "min",
        "max",
    ] {
        for (a, b) in &cases {
            let schema = Schema {
                entry: "f".into(),
                nodes: vec![Node {
                    id: "f".into(),
                    kind: "pure".into(),
                    bindings: vec![Binding::new(
                        "v",
                        Expr::op(op, vec![Expr::Val(a.clone()), Expr::Val(b.clone())]),
                    )],
                    results: vec![Output::new("v")],
                    ..Node::default()
                }],
                ..Schema::default()
            };
            let result = execute(&schema, "f", &Default::default(), &Default::default()).outcome;
            let options = Options {
                intervals: false,
                ..opts()
            };
            let report = compare(&schema, &schema, &options);
            assert_eq!(
                report.status,
                Status::Proved,
                "{op} {a:?} {b:?}: {}",
                report.reason
            );
            let expected = match result {
                Outcome::Returned { values } => {
                    let mut constant = schema.clone();
                    constant.nodes[0].bindings =
                        vec![Binding::new("v", Expr::Val(values[0].clone()))];
                    let comparison = compare(&schema, &constant, &options);
                    assert_eq!(
                        comparison.status,
                        Status::Proved,
                        "{op} {a:?} {b:?} -> {values:?}: {}",
                        comparison.reason
                    );
                    Status::Proved
                }
                Outcome::Panic { .. } => Status::Refuted,
                Outcome::Open { message } => panic!("{message}"),
            };
            assert_eq!(report.safety.left, expected, "{op} {a:?} {b:?}");
        }
    }
}
#[test]
fn eager_call_arguments_and_lazy_branches() {
    if !has_solver() {
        return;
    }
    let callee = Node {
        id: "callee".into(),
        kind: "pure".into(),
        inputs: vec![Port::new("ignored", "u32")],
        bindings: vec![Binding::new("out", Expr::u32(42))],
        results: vec![Output::new("out")],
        ..Node::default()
    };
    let bad = Expr::op("sub_exact", vec![Expr::u32(0), Expr::u32(1)]);
    let f = Node {
        id: "f".into(),
        kind: "pure".into(),
        bindings: vec![Binding::new(
            "out",
            Expr::op("call:callee", vec![bad.clone()]),
        )],
        results: vec![Output::new("out")],
        ..Node::default()
    };
    let a = Schema {
        entry: "f".into(),
        nodes: vec![f, callee],
        ..Schema::default()
    };
    let report = compare(&a, &a, &opts());
    assert_eq!(report.safety.left, Status::Refuted);
    let mut b = a.clone();
    b.nodes[0].bindings[0] = Binding::new(
        "out",
        Expr::op("if", vec![Expr::Val(Value::Bool(true)), Expr::u32(42), bad]),
    );
    let report = compare(&b, &b, &opts());
    assert_eq!(report.safety.left, Status::Proved);
}

fn schema(inputs: Vec<Port>, bindings: Vec<Binding>, results: &[&str]) -> Schema {
    Schema {
        entry: "f".into(),
        nodes: vec![Node {
            id: "f".into(),
            kind: "pure".into(),
            inputs,
            bindings,
            results: results.iter().map(|id| Output::new(*id)).collect(),
            ..Node::default()
        }],
        ..Schema::default()
    }
}
#[test]
fn unselected_opaque_and_short_circuit() {
    if !has_solver() {
        return;
    }
    let opaque = Expr::op("call:opaque", vec![]);
    let mut a = schema(
        vec![],
        vec![Binding::new(
            "v",
            Expr::op(
                "if",
                vec![Expr::Val(Value::Bool(false)), opaque.clone(), Expr::u32(9)],
            ),
        )],
        &["v"],
    );
    a.nodes.push(Node {
        id: "opaque".into(),
        kind: "component".into(),
        ..Node::default()
    });
    assert_eq!(compare(&a, &a, &opts()).status, Status::Proved);
    for (op, b) in [("and", false), ("or", true)] {
        a.nodes[0].bindings = vec![Binding::new(
            "v",
            Expr::op(op, vec![Expr::Val(Value::Bool(b)), opaque.clone()]),
        )];
        assert_eq!(compare(&a, &a, &opts()).status, Status::Proved);
    }
    a.nodes[0].bindings = vec![Binding::new("v", opaque)];
    assert_eq!(compare(&a, &a, &opts()).status, Status::Open);
}
#[test]
fn mixed_widths_and_signed_witnesses() {
    if !has_solver() {
        return;
    }
    let a = schema(
        vec![Port::new("x", "i64"), Port::new("y", "u64")],
        vec![
            Binding::new("lo", Expr::op("cast:u8", vec![Expr::var("x")])),
            Binding::new("out", Expr::op("cast:u64", vec![Expr::var("x")])),
        ],
        &["lo", "out", "y"],
    );
    let mut b = a.clone();
    b.nodes[0].bindings[1] = Binding::new("out", Expr::var("y"));
    let r = compare(&a, &b, &opts());
    assert_eq!(r.status, Status::Refuted, "{}", r.reason);
    assert!(matches!(r.witness.as_ref().unwrap()["x"], Value::I64(_)));
    assert!(matches!(r.witness.as_ref().unwrap()["y"], Value::U64(_)));
    let s = schema(
        vec![],
        vec![Binding::new(
            "v",
            Expr::op("cast:u64", vec![Expr::Val(Value::I64(-1))]),
        )],
        &["v"],
    );
    let t = schema(
        vec![],
        vec![Binding::new("v", Expr::Val(Value::U64(u64::MAX)))],
        &["v"],
    );
    assert_eq!(compare(&s, &t, &opts()).status, Status::Proved);
}
#[test]
fn tuple_components_and_unselected_panic() {
    if !has_solver() {
        return;
    }
    let a = schema(
        vec![Port::new("x", "u8")],
        vec![
            Binding::new(
                "pair",
                Expr::op("tuple", vec![Expr::var("x"), Expr::u32(7)]),
            ),
            Binding::new("out", Expr::op("field:1", vec![Expr::var("pair")])),
        ],
        &["out"],
    );
    let b = schema(
        vec![Port::new("x", "u8")],
        vec![Binding::new("out", Expr::u32(7))],
        &["out"],
    );
    assert_eq!(compare(&a, &b, &opts()).status, Status::Proved);
    let mut c = a.clone();
    c.nodes[0].bindings[0] = Binding::new(
        "pair",
        Expr::op(
            "tuple",
            vec![
                Expr::var("x"),
                Expr::op("sub_exact", vec![Expr::u32(0), Expr::u32(1)]),
            ],
        ),
    );
    let r = compare(&c, &b, &opts());
    assert_eq!(r.status, Status::Refuted);
    assert_eq!(r.safety.left, Status::Refuted);
    assert_eq!(r.safety.right, Status::Proved);
}
#[test]
fn shared_calls_and_multiple_results() {
    if !has_solver() {
        return;
    }
    let mut a = schema(
        vec![Port::new("x", "u32"), Port::new("y", "u32")],
        vec![
            Binding::new(
                "pair",
                Expr::op("call:split", vec![Expr::var("x"), Expr::var("y")]),
            ),
            Binding::new("first", Expr::op("field:0", vec![Expr::var("pair")])),
            Binding::new("second", Expr::op("field:1", vec![Expr::var("pair")])),
        ],
        &["first", "second"],
    );
    a.nodes.push(Node {
        id: "split".into(),
        kind: "pure".into(),
        inputs: vec![Port::new("a", "u32"), Port::new("b", "u32")],
        results: vec![Output::new("a"), Output::new("b")],
        ..Node::default()
    });
    let mut b = a.clone();
    b.nodes[1].results.swap(0, 1);
    let r = compare(
        &a,
        &b,
        &Options {
            intervals: false,
            ..opts()
        },
    );
    assert_eq!(r.status, Status::Refuted);
    assert!(r.queries <= 3, "{} queries", r.queries);
}

#[test]
fn exhaustive_difference_sets_and_panic_partitions() {
    if !has_solver() {
        return;
    }
    let options = Options {
        max_queries: 512,
        timeout: std::time::Duration::from_secs(30),
        ..opts()
    };
    for threshold in [0u8, 1, 7, 64, 127, 128, 200, 254, 255] {
        let build = |op: &str| {
            schema(
                vec![Port::new("x", "u8")],
                vec![Binding::new(
                    "out",
                    Expr::op(op, vec![Expr::var("x"), Expr::Val(Value::U8(threshold))]),
                )],
                &["out"],
            )
        };
        let a = build("sub_exact");
        let b = build("sub_wrapping");
        let report = compare(&a, &b, &options);
        let expected: Vec<_> = (0..=u8::MAX)
            .filter(|&x| x.checked_sub(threshold).is_none())
            .map(i128::from)
            .collect();
        assert_eq!(
            report.status,
            if expected.is_empty() {
                Status::Proved
            } else {
                Status::Refuted
            },
            "threshold {threshold}: {}",
            report.reason
        );
        assert!(report.intervals_complete, "threshold {threshold}");
        let actual: Vec<_> = report
            .intervals
            .iter()
            .flat_map(|r| r.start..=r.end)
            .collect();
        assert_eq!(actual, expected, "threshold {threshold}");
        assert_eq!(
            report.safety.left,
            if threshold == 0 {
                Status::Proved
            } else {
                Status::Refuted
            }
        );
        assert_eq!(report.safety.right, Status::Proved);
    }
}

#[test]
fn disjoint_difference_intervals_are_complete() {
    if !has_solver() {
        return;
    }
    let options = Options {
        max_queries: 512,
        timeout: std::time::Duration::from_secs(30),
        ..opts()
    };
    let x = Expr::var("x");
    let cmp = |op: &str, n: u8| Expr::op(op, vec![x.clone(), Expr::Val(Value::U8(n))]);
    let a = schema(
        vec![Port::new("x", "u8")],
        vec![Binding::new(
            "v",
            Expr::op(
                "or",
                vec![
                    Expr::op("and", vec![cmp("ge", 10), cmp("le", 20)]),
                    Expr::op("and", vec![cmp("ge", 100), cmp("lt", 110)]),
                ],
            ),
        )],
        &["v"],
    );
    let b = schema(
        vec![Port::new("x", "u8")],
        vec![Binding::new("v", Expr::Val(Value::Bool(false)))],
        &["v"],
    );
    let report = compare(&a, &b, &options);
    assert_eq!(report.status, Status::Refuted, "{}", report.reason);
    assert!(report.intervals_complete, "{:?}", report.intervals);
    let actual: Vec<_> = report
        .intervals
        .iter()
        .flat_map(|r| r.start..=r.end)
        .collect();
    let expected: Vec<_> = (0u8..=255)
        .filter(|x| (10..=20).contains(x) || (100..110).contains(x))
        .map(i128::from)
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(report.witness.unwrap()["x"], Value::U8(10));
}

#[test]
fn signed_interval_order_and_minimal_witness() {
    if !has_solver() {
        return;
    }
    let options = Options {
        max_queries: 512,
        timeout: std::time::Duration::from_secs(30),
        ..opts()
    };
    let x = Expr::var("x");
    let a = schema(
        vec![Port::new("x", "i8")],
        vec![Binding::new(
            "v",
            Expr::op(
                "and",
                vec![
                    Expr::op("ge", vec![x.clone(), Expr::Val(Value::I8(-100))]),
                    Expr::op("lt", vec![x, Expr::Val(Value::I8(-3))]),
                ],
            ),
        )],
        &["v"],
    );
    let b = schema(
        vec![Port::new("x", "i8")],
        vec![Binding::new("v", Expr::Val(Value::Bool(false)))],
        &["v"],
    );
    let report = compare(&a, &b, &options);
    assert_eq!(report.status, Status::Refuted);
    assert!(report.intervals_complete);
    let actual: Vec<_> = report
        .intervals
        .iter()
        .flat_map(|r| r.start..=r.end)
        .collect();
    assert_eq!(actual, (-100i128..=-4).collect::<Vec<_>>());
    assert_eq!(report.witness.unwrap()["x"], Value::I8(-100));
}

#[test]
fn cutpoints_require_each_definition_the_output_and_totality() {
    if !has_solver() {
        return;
    }
    let opt = Options {
        intervals: false,
        ..opts()
    };
    let model = |add: &str, k: u32, back: u32| {
        schema(
            vec![Port::new("x", "u32")],
            vec![
                Binding::new("__cut_offer", Expr::op(add, [Expr::var("x"), Expr::u32(k)])),
                Binding::new(
                    "__cut_rest",
                    Expr::op("sub_wrapping", [Expr::var("__cut_offer"), Expr::u32(back)]),
                ),
                Binding::new(
                    "result",
                    Expr::op("add_wrapping", [Expr::var("__cut_rest"), Expr::u32(1)]),
                ),
            ],
            &["result"],
        )
    };
    let a = model("add_wrapping", 1, 1);
    let mut b = a.clone();
    b.nodes[0].bindings[0].args.reverse();
    let proof = compare(&a, &b, &opt);
    assert_eq!(proof.status, Status::Proved);
    assert_eq!(proof.reason, circuit_prove::CUTS_MATCH);
    // The intermediate values disagree, but their consumers cancel the difference.
    let cancelled = compare(&a, &model("add_wrapping", 2, 2), &opt);
    assert_eq!(cancelled.status, Status::Proved);
    assert_ne!(cancelled.reason, circuit_prove::CUTS_MATCH);
    for i in 0..3 {
        let mut changed = a.clone();
        changed.nodes[0].bindings[i].args[1] = Expr::u32(2);
        let diff = compare(&a, &changed, &opt);
        assert_eq!(diff.status, Status::Refuted);
        let witness = diff.witness.unwrap();
        assert_eq!(witness.len(), 1);
        assert!(witness.contains_key("x"));
    }
    let panic = compare(&a, &model("add_exact", 1, 1), &opt);
    assert_eq!(panic.status, Status::Refuted);
    assert_eq!(panic.safety.right, Status::Refuted);
    assert_eq!(panic.witness.unwrap()["x"], Value::U32(u32::MAX));
    let one = Options {
        max_queries: 1,
        ..opt
    };
    assert_eq!(
        compare(&a, &model("add_wrapping", 2, 2), &one).status,
        Status::Open
    );
}
