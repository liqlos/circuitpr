use circuit_model::{Binding, Expr, Node, Output, Port, Schema, Value};
use circuit_prove::{Options, Report, Status, compare};
use std::{
    collections::BTreeMap,
    io::Write,
    process::{Command, Stdio},
};

fn solver_available() -> bool {
    let bin = std::env::var("CIRCUIT_Z3").unwrap_or_else(|_| "z3".into());
    let found = Command::new(bin).arg("-version").output().is_ok();
    assert!(found || std::env::var_os("CIRCUIT_REQUIRE_Z3").is_none());
    found
}
fn schema(condition: Expr, inputs: &[(&str, &str)]) -> Schema {
    Schema {
        entry: "f".into(),
        nodes: vec![Node {
            id: "f".into(),
            kind: "pure".into(),
            inputs: inputs
                .iter()
                .map(|(name, ty)| Port::new(*name, *ty))
                .collect(),
            bindings: vec![Binding::new("result", condition)],
            results: vec![Output::new("result")],
            ..Node::default()
        }],
        ..Schema::default()
    }
}
fn v(name: &str) -> Expr {
    Expr::var(name)
}
fn op(name: &str, a: Expr, b: Expr) -> Expr {
    Expr::op(name, [a, b])
}
fn no() -> Expr {
    Expr::Val(Value::Bool(false))
}

// Evaluate the returned predicate independently of the SMT translator.
fn eval(expr: &Expr, inputs: &BTreeMap<String, Value>) -> Value {
    match expr {
        Expr::Ref(name) => inputs[name].clone(),
        Expr::Val(value) => value.clone(),
        Expr::Op { op, args } => {
            let a = eval(&args[0], inputs);
            if op == "not" {
                let Value::Bool(a) = a else {
                    panic!("not bool")
                };
                return Value::Bool(!a);
            }
            let b = eval(&args[1], inputs);
            let result = match op.as_str() {
                "and" | "or" => {
                    let (Value::Bool(a), Value::Bool(b)) = (a, b) else {
                        panic!("not bool")
                    };
                    if op == "and" { a && b } else { a || b }
                }
                "eq" => a == b,
                "ne" => a != b,
                "lt" => a.as_int().unwrap() < b.as_int().unwrap(),
                "le" => a.as_int().unwrap() <= b.as_int().unwrap(),
                "gt" => a.as_int().unwrap() > b.as_int().unwrap(),
                "ge" => a.as_int().unwrap() >= b.as_int().unwrap(),
                other => panic!("unexpected {other}"),
            };
            Value::Bool(result)
        }
    }
}

#[test]
fn negative_boolean_and_inequality_are_certified() {
    if !solver_available() {
        return;
    }
    let inputs = [("disabled", "bool"), ("a", "u8"), ("b", "u8")];
    let condition = op(
        "and",
        Expr::op("not", [v("disabled")]),
        op("ne", v("a"), v("b")),
    );
    let report = compare(
        &schema(condition, &inputs),
        &schema(no(), &inputs),
        &Options::default(),
    );
    assert_unsat_script(&report);
    let predicate = &report.exact_condition.as_ref().unwrap().predicate;
    for disabled in [false, true] {
        for a in [0, 1, u8::MAX] {
            for b in [0, 1, u8::MAX] {
                let values = BTreeMap::from([
                    ("disabled".into(), Value::Bool(disabled)),
                    ("a".into(), Value::U8(a)),
                    ("b".into(), Value::U8(b)),
                ]);
                assert_eq!(eval(predicate, &values), Value::Bool(!disabled && a != b));
            }
        }
    }
}

#[test]
fn value_restriction_falls_back_to_certified_boxes() {
    if !solver_available() {
        return;
    }
    let inputs = [("a", "u8"), ("b", "u8")];
    let condition = op(
        "and",
        op("eq", v("a"), v("b")),
        op("eq", v("a"), Expr::Val(Value::U8(0))),
    );
    let report = compare(
        &schema(condition, &inputs),
        &schema(no(), &inputs),
        &Options::default(),
    );
    assert_eq!(report.status, Status::Refuted);
    assert!(report.exact_condition.is_none());
    assert!(report.intervals_complete);
    assert_eq!(report.regions.len(), 1);
    for name in ["a", "b"] {
        assert_eq!(
            (report.regions[0][name].start, report.regions[0][name].end),
            (0, 0)
        );
    }
}
fn assert_unsat_script(report: &Report) {
    let condition = report
        .exact_condition
        .as_ref()
        .expect("expected exact relation");
    assert!(
        report.regions.is_empty(),
        "relation must not be represented as boxes"
    );
    assert!(!report.intervals_complete);
    let bin = std::env::var("CIRCUIT_Z3").unwrap_or_else(|_| "z3".into());
    let mut child = Command::new(bin)
        .args(["-in", "-smt2"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(condition.smt.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert_eq!(String::from_utf8(result.stdout).unwrap().trim(), "unsat");
}

#[test]
fn boolean_and_u64_equality() {
    if !solver_available() {
        return;
    }
    let inputs = [("enabled", "bool"), ("a", "u64"), ("b", "u64")];
    let condition = op("and", v("enabled"), op("eq", v("a"), v("b")));
    let report = compare(
        &schema(condition, &inputs),
        &schema(no(), &inputs),
        &Options::default(),
    );
    assert_eq!(report.status, Status::Refuted);
    assert_unsat_script(&report);
    let predicate = &report.exact_condition.as_ref().unwrap().predicate;
    for enabled in [false, true] {
        for a in [0, 1, 1 << 63, u64::MAX] {
            for b in [0, 1, 1 << 63, u64::MAX] {
                let values = BTreeMap::from([
                    ("enabled".into(), Value::Bool(enabled)),
                    ("a".into(), Value::U64(a)),
                    ("b".into(), Value::U64(b)),
                ]);
                assert_eq!(eval(predicate, &values), Value::Bool(enabled && a == b));
            }
        }
    }
}

#[test]
fn signed_strict_and_non_strict_relations() {
    if !solver_available() {
        return;
    }
    let inputs = [("a", "i64"), ("b", "i64")];
    for (operator, expected) in [("lt", 0), ("le", 1)] {
        let report = compare(
            &schema(op(operator, v("a"), v("b")), &inputs),
            &schema(no(), &inputs),
            &Options::default(),
        );
        assert_eq!(report.status, Status::Refuted);
        assert_unsat_script(&report);
        let predicate = &report.exact_condition.as_ref().unwrap().predicate;
        for a in [i64::MIN, -1, 0, 1, i64::MAX] {
            for b in [i64::MIN, -1, 0, 1, i64::MAX] {
                let values =
                    BTreeMap::from([("a".into(), Value::I64(a)), ("b".into(), Value::I64(b))]);
                assert_eq!(
                    eval(predicate, &values),
                    Value::Bool(a < b || (expected == 1 && a == b))
                );
            }
        }
    }
    let report = compare(
        &schema(op("lt", v("a"), v("b")), &inputs),
        &schema(op("le", v("a"), v("b")), &inputs),
        &Options::default(),
    );
    assert_unsat_script(&report);
    let predicate = &report.exact_condition.as_ref().unwrap().predicate;
    for a in [i64::MIN, -1, 0, i64::MAX] {
        for b in [i64::MIN, -1, 0, i64::MAX] {
            let values = BTreeMap::from([("a".into(), Value::I64(a)), ("b".into(), Value::I64(b))]);
            assert_eq!(eval(predicate, &values), Value::Bool(a == b));
        }
    }
}

#[test]
fn relation_alone_cannot_describe_a_value_restriction() {
    if !solver_available() {
        return;
    }
    let inputs = [("enabled", "bool"), ("a", "u64"), ("b", "u64")];
    let condition = op(
        "and",
        v("enabled"),
        op(
            "and",
            op("eq", v("a"), v("b")),
            op("eq", v("a"), Expr::Val(Value::U64(0))),
        ),
    );
    let report = compare(
        &schema(condition, &inputs),
        &schema(no(), &inputs),
        &Options::default(),
    );
    assert_eq!(report.status, Status::Refuted);
    assert!(report.exact_condition.is_none());
    assert!(!report.intervals_complete);
}

#[test]
fn relation_budget_exhaustion_does_not_certify_a_guess() {
    if !solver_available() {
        return;
    }
    let inputs = [("a", "u64"), ("b", "u64")];
    let report = compare(
        &schema(op("eq", v("a"), v("b")), &inputs),
        &schema(no(), &inputs),
        &Options {
            max_queries: 1,
            ..Options::default()
        },
    );
    assert_eq!(report.status, Status::Refuted);
    assert!(report.witness.is_some());
    assert!(report.exact_condition.is_none());
    assert!(!report.intervals_complete);
    assert!(report.queries <= 1);
}

#[test]
fn signed_shift_is_certified_but_a_partial_shift_is_not() {
    if !solver_available() {
        return;
    }
    let inputs = [("x", "i64"), ("y", "i64")];
    let condition = op(
        "eq",
        v("x"),
        op("add_wrapping", v("y"), Expr::Val(Value::I64(-3))),
    );
    let before = schema(condition.clone(), &inputs);
    let after = schema(no(), &inputs);
    let r = compare(&before, &after, &Options::default());
    assert_unsat_script(&r);
    assert_eq!(r.exact_condition.unwrap().predicate, condition);
    let restricted = op("and", condition, op("eq", v("x"), Expr::Val(Value::I64(0))));
    let r = compare(&schema(restricted, &inputs), &after, &Options::default());
    assert!(r.exact_condition.is_none());
    assert!(r.intervals_complete);
    assert_eq!(r.regions.len(), 1);
    let hit = &r.regions[0];
    assert_eq!(
        (hit["x"].start, hit["x"].end, hit["y"].start, hit["y"].end),
        (0, 0, 3, 3)
    );
}

#[test]
fn a_callee_change_cannot_certify_a_masked_or_version_dependent_condition() {
    if !solver_available() {
        return;
    }
    let inputs = [("x", "u8"), ("y", "u8")];
    let equal = op("eq", v("x"), v("y"));
    let mut before = schema(equal.clone(), &inputs);
    let mut after = schema(no(), &inputs);
    for (side, rule) in [
        (&mut before, equal.clone()),
        (&mut after, op("ne", v("x"), v("y"))),
    ] {
        let mut child = schema(rule, &inputs).nodes.remove(0);
        child.id = "gate".into();
        side.nodes.push(child);
    }
    let call = op("call:gate", v("x"), v("y"));
    let opt = Options {
        candidates: vec![call],
        ..Default::default()
    };
    let report = compare(&before, &after, &opt);
    assert_unsat_script(&report);
    assert_eq!(report.exact_condition.unwrap().predicate, equal);
    before.nodes[0].bindings[0] = Binding::new(
        "result",
        op(
            "and",
            equal.clone(),
            op("eq", v("y"), Expr::Val(Value::U8(3))),
        ),
    );
    let opt = Options {
        candidates: vec![equal],
        ..Default::default()
    };
    let report = compare(&before, &after, &opt);
    assert!(report.exact_condition.is_none());
    assert_eq!(report.status, Status::Refuted);
    assert!(report.intervals_complete);
    assert_eq!(report.regions.len(), 1);
    assert!(
        report.regions[0]
            .values()
            .all(|r| r.start == 3 && r.end == 3)
    );
}

#[test]
fn widening_and_saturation_explain_the_full_boundary_and_respect_masking() {
    if !solver_available() {
        return;
    }
    let inputs = [("n", "u8"), ("limit", "u8")];
    let wide = |x| Expr::op("cast:u16", [x]);
    let twice = op("add_exact", wide(v("n")), wide(v("n")));
    let guard = op("gt", twice, wide(v("limit")));
    let wide_rule = schema(
        Expr::op("if", [guard.clone(), Expr::Val(Value::Bool(true)), no()]),
        &inputs,
    );
    let clipped = op("gt", op("add_saturating", v("n"), v("n")), v("limit"));
    let narrow_rule = schema(clipped.clone(), &inputs);
    let report = compare(&wide_rule, &narrow_rule, &Options::default());
    assert_unsat_script(&report);
    let exact = schema(report.exact_condition.unwrap().predicate, &inputs);
    for limit in u8::MIN..=u8::MAX {
        for n in u8::MIN..=u8::MAX {
            let variables = BTreeMap::from([
                ("n".into(), Value::U8(n)),
                ("limit".into(), Value::U8(limit)),
            ]);
            let observed = circuit_execute::execute(&exact, "f", &variables, &Default::default());
            let differs = (u16::from(n) * 2 > u16::from(limit)) != (n.saturating_mul(2) > limit);
            assert!(
                matches!(observed.outcome,circuit_execute::Outcome::Returned{values} if values==[Value::Bool(differs)])
            );
        }
    }
    let masked = |g| {
        schema(
            Expr::op("if", [g, op("eq", v("n"), Expr::Val(Value::U8(200))), no()]),
            &inputs,
        )
    };
    let report = compare(&masked(guard), &masked(clipped), &Options::default());
    assert_eq!(report.status, Status::Refuted);
    assert!(report.exact_condition.is_none());
    assert!(report.intervals_complete);
    assert_eq!(report.regions.len(), 1);
    let point = &report.regions[0];
    assert_eq!((point["n"].start, point["n"].end), (200, 200));
    assert_eq!((point["limit"].start, point["limit"].end), (255, 255));
}

#[test]
fn product_proof_keeps_panics_and_falls_back_when_factors_differ() {
    if !solver_available() {
        return;
    }
    let u = |n| Expr::Val(Value::U8(n));
    let product = |mode, x, y| schema(op(mode, x, y), &[("x", "u8"), ("y", "u8")]);
    let check = |a: &Schema, b: &Schema| {
        compare(
            a,
            b,
            &Options {
                intervals: false,
                ..Default::default()
            },
        )
    };
    let a = product("mul_wrapping", v("x"), v("y"));
    let b = product("mul_exact", v("y"), v("x"));
    let panic = check(&a, &b);
    assert_eq!(panic.status, Status::Refuted);
    assert_eq!(panic.safety.right, Status::Refuted);
    let p = product("mul_wrapping", u(0), op("div", v("x"), v("y")));
    let q = product("mul_wrapping", v("x"), u(0));
    let division = check(&p, &q);
    assert_eq!(division.status, Status::Refuted);
    assert_eq!(division.witness.unwrap()["y"], Value::U8(0));
    let scaled = product("mul_wrapping", op("add_wrapping", v("x"), v("x")), v("y"));
    let equivalent = product("mul_wrapping", v("x"), op("add_wrapping", v("y"), v("y")));
    assert_eq!(check(&scaled, &equivalent).status, Status::Proved);
    assert_eq!(check(&a, &scaled).status, Status::Refuted);
}

#[test]
fn equal_operands_do_not_imply_equal_wrapping_and_saturating_subtraction() {
    if !solver_available() {
        return;
    }
    let sub = |op_name, rhs| schema(op(op_name, v("x"), rhs), &[("x", "u8"), ("y", "u8")]);
    let sat = sub("sub_saturating", v("y"));
    let wrapping = sub("sub_wrapping", v("y"));
    let checked = sub("sub_exact", v("y"));
    let bounded = sub("sub_exact", op("min", v("x"), v("y")));
    let check = |a: &Schema, b: &Schema| {
        compare(
            a,
            b,
            &Options {
                intervals: false,
                ..Default::default()
            },
        )
    };
    for (a, b) in [(&sat, &bounded), (&bounded, &sat)] {
        let r = check(a, b);
        assert_eq!(r.status, Status::Proved);
        assert_eq!(r.safety.left, Status::Proved);
        assert_eq!(r.safety.right, Status::Proved);
    }
    for (a, b) in [(&sat, &wrapping), (&wrapping, &sat), (&checked, &sat)] {
        let r = check(a, b);
        assert_eq!(r.status, Status::Refuted);
        let inputs = r.witness.unwrap();
        assert!(inputs["x"].as_int() < inputs["y"].as_int());
    }
}
