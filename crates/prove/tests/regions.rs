use circuit_model::{Binding, Expr, Node, Output, Port, Schema, Value};
use circuit_prove::{Interval, Options, Report, Status, compare};

fn solver_available() -> bool {
    let bin = std::env::var("CIRCUIT_Z3").unwrap_or_else(|_| "z3".into());
    let found = std::process::Command::new(bin)
        .arg("-version")
        .output()
        .is_ok();
    assert!(found || std::env::var_os("CIRCUIT_REQUIRE_Z3").is_none());
    found
}

fn schema(condition: Expr, inputs: &[(&str, &str)]) -> Schema {
    Schema {
        entry: "f".into(),
        nodes: vec![Node {
            id: "f".into(),
            kind: "pure".into(),
            inputs: inputs.iter().map(|(id, ty)| Port::new(*id, *ty)).collect(),
            bindings: vec![Binding::new("out", condition)],
            results: vec![Output::new("out")],
            ..Node::default()
        }],
        ..Schema::default()
    }
}
fn op(name: &str, a: Expr, b: Expr) -> Expr {
    Expr::op(name, vec![a, b])
}
fn v(name: &str) -> Expr {
    Expr::var(name)
}
fn u(n: u8) -> Expr {
    Expr::Val(Value::U8(n))
}
fn contains(report: &Report, x: u8, y: u8) -> bool {
    report.regions.iter().any(|region| {
        assert_eq!(region.len(), 2);
        let a = &region["x"];
        let b = &region["y"];
        (a.start..=a.end).contains(&i128::from(x)) && (b.start..=b.end).contains(&i128::from(y))
    })
}

#[test]
fn full_u8_pair_membership() {
    if !solver_available() {
        return;
    }
    let condition = op(
        "and",
        op("and", op("ge", v("x"), u(10)), op("le", v("x"), u(20))),
        op("and", op("ge", v("y"), u(30)), op("le", v("y"), u(40))),
    );
    let inputs = [("x", "u8"), ("y", "u8")];
    let r = compare(
        &schema(condition, &inputs),
        &schema(Expr::Val(Value::Bool(false)), &inputs),
        &Options::default(),
    );
    assert_eq!(r.status, Status::Refuted);
    assert!(
        r.intervals_complete,
        "queries={} regions={:?}",
        r.queries, r.regions
    );
    for x in 0..=u8::MAX {
        for y in 0..=u8::MAX {
            assert_eq!(
                contains(&r, x, y),
                (10..=20).contains(&x) && (30..=40).contains(&y),
                "{x},{y}"
            );
        }
    }
}

#[test]
fn wide_signed_axis_uses_literal_boundaries() {
    if !solver_available() {
        return;
    }
    let lo = -9_223_372_036_854_776i64;
    let hi = 9_223_372_036_854_775i64;
    let condition = op(
        "and",
        op(
            "and",
            op("ge", v("secs"), Expr::Val(Value::I64(lo))),
            op("lt", v("secs"), Expr::Val(Value::I64(hi))),
        ),
        op("eq", v("nanos"), Expr::u32(1_000_000_000)),
    );
    let inputs = [("secs", "i64"), ("nanos", "u32")];
    let r = compare(
        &schema(condition, &inputs),
        &schema(Expr::Val(Value::Bool(false)), &inputs),
        &Options::default(),
    );
    assert!(
        r.intervals_complete,
        "queries={} regions={:?}",
        r.queries, r.regions
    );
    assert_eq!(r.regions.len(), 1);
    assert_eq!(
        (r.regions[0]["secs"].start, r.regions[0]["secs"].end),
        (i128::from(lo), i128::from(hi) - 1)
    );
    assert_eq!(
        (r.regions[0]["nanos"].start, r.regions[0]["nanos"].end),
        (1_000_000_000, 1_000_000_000)
    );
    assert!(r.queries < 40, "queries={}", r.queries);
}

#[test]
fn shifted_diagonal_is_one_exact_relation_not_a_rectangle() {
    if !solver_available() {
        return;
    }
    let inputs = [("x", "u8"), ("y", "u8")];
    let r = compare(
        &schema(op("eq", v("x"), op("add_wrapping", v("y"), u(1))), &inputs),
        &schema(Expr::Val(Value::Bool(false)), &inputs),
        &Options::default(),
    );
    assert_eq!(r.status, Status::Refuted);
    assert!(!r.intervals_complete);
    assert!(r.regions.is_empty());
    let relation = schema(r.exact_condition.unwrap().predicate, &inputs);
    for x in 0..=u8::MAX {
        for y in 0..=u8::MAX {
            let values = std::collections::BTreeMap::from([
                ("x".into(), Value::U8(x)),
                ("y".into(), Value::U8(y)),
            ]);
            let run = circuit_execute::execute(&relation, "f", &values, &Default::default());
            let circuit_execute::Outcome::Returned { values } = run.outcome else {
                panic!("relation failed at {x},{y}")
            };
            assert_eq!(values, [Value::Bool(x == y.wrapping_add(1))], "{x},{y}");
        }
    }
}

#[test]
fn limited_budget_keeps_primary_witness_without_claiming_coverage() {
    if !solver_available() {
        return;
    }
    let inputs = [("x", "u8"), ("y", "u8")];
    let options = Options {
        max_queries: 1,
        ..Options::default()
    };
    let r = compare(
        &schema(op("eq", v("x"), v("y")), &inputs),
        &schema(Expr::Val(Value::Bool(false)), &inputs),
        &options,
    );
    assert_eq!(r.status, Status::Refuted);
    assert!(r.witness.is_some());
    assert!(!r.intervals_complete);
    assert!(r.queries <= 1);
    assert!(r.regions.is_empty());
}

#[test]
fn bounds_survive_javascript_json_round_trip() {
    let interval = Interval {
        start: i64::MIN as i128,
        end: u64::MAX as i128,
    };
    let json = serde_json::to_string(&interval).unwrap();
    assert_eq!(
        json,
        r#"{"start":"-9223372036854775808","end":"18446744073709551615"}"#
    );
    let decoded: Interval = serde_json::from_str(&json).unwrap();
    assert_eq!((decoded.start, decoded.end), (interval.start, interval.end));
    let decoded: Interval =
        serde_json::from_str(r#"{"start":-9223372036854775808,"end":18446744073709551615}"#)
            .unwrap();
    assert_eq!((decoded.start, decoded.end), (interval.start, interval.end));
    let json = serde_json::to_string(&Interval {
        start: -(1 << 53) + 1,
        end: (1 << 53) - 1,
    })
    .unwrap();
    assert_eq!(
        json,
        r#"{"start":-9007199254740991,"end":9007199254740991}"#
    );
}
