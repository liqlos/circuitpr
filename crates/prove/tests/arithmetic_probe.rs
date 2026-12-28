use circuit_model::{Binding, Expr, Node, Output, Port, Schema, Value};
use circuit_prove::{Options, Status, compare};

fn schema(expression: Expr) -> Schema {
    let node = Node {
        id: "f".into(),
        kind: "pure".into(),
        inputs: vec![Port::new("x", "u8")],
        bindings: vec![Binding::new("r", expression)],
        results: vec![Output::new("r")],
        ..Node::default()
    };
    Schema {
        entry: "f".into(),
        nodes: vec![node],
        ..Schema::default()
    }
}

fn binary_schema(expression: Expr) -> Schema {
    let node = Node {
        id: "f".into(),
        kind: "pure".into(),
        inputs: vec![Port::new("x", "u8"), Port::new("y", "u8")],
        bindings: vec![Binding::new("r", expression)],
        results: vec![Output::new("r")],
        ..Node::default()
    };
    Schema {
        entry: "f".into(),
        nodes: vec![node],
        ..Schema::default()
    }
}

#[test]
fn arithmetic_identities_are_proved_with_shared_terms() {
    if std::env::var_os("CIRCUIT_Z3").is_none() {
        return;
    }
    let x = || Expr::var("x");
    let cases = [
        (
            Expr::op("add_exact", [x(), x()]),
            Expr::op("mul_exact", [x(), Expr::Val(Value::U8(2))]),
        ),
        (
            Expr::op("add_wrapping", [x(), x()]),
            Expr::op("mul_wrapping", [x(), Expr::Val(Value::U8(2))]),
        ),
    ];
    for (index, (left, right)) in cases.into_iter().enumerate() {
        let report = compare(
            &schema(left),
            &schema(right),
            &Options {
                intervals: false,
                ..Options::default()
            },
        );
        assert_eq!(report.status, Status::Proved, "{}", report.reason);
        let expected_safety = if index == 0 {
            Status::Refuted
        } else {
            Status::Proved
        };
        assert_eq!(report.safety.left, expected_safety);
        assert_eq!(report.safety.right, expected_safety);
        assert!(report.smt.len() < 1024, "{} bytes", report.smt.len());
        if index == 1 {
            assert_eq!(report.reason, "matching factors or both products zero");
        }
    }
}

#[test]
fn commutative_wrapping_addition_is_shared_and_keeps_panics_visible() {
    if std::env::var_os("CIRCUIT_Z3").is_none() {
        return;
    }
    let x = || Expr::var("x");
    let y = || Expr::var("y");
    let options = Options {
        intervals: false,
        ..Options::default()
    };
    let left = binary_schema(Expr::op("add_wrapping", [x(), y()]));
    let right = binary_schema(Expr::op("add_wrapping", [y(), x()]));
    let report = compare(&left, &right, &options);
    assert_eq!(report.status, Status::Proved, "{}", report.reason);
    assert!(report.smt.len() < 1024, "{} bytes", report.smt.len());
    assert_eq!(report.safety.left, Status::Proved);
    assert_eq!(report.safety.right, Status::Proved);

    let changed = compare(
        &left,
        &binary_schema(Expr::op("add_wrapping", [x(), x()])),
        &options,
    );
    assert_eq!(changed.status, Status::Refuted, "{}", changed.reason);
    let witness = changed.witness.unwrap();
    let x_value = match &witness["x"] {
        Value::U8(value) => *value,
        other => panic!("unexpected witness type: {other:?}"),
    };
    let y_value = match &witness["y"] {
        Value::U8(value) => *value,
        other => panic!("unexpected witness type: {other:?}"),
    };
    assert_ne!(x_value.wrapping_add(y_value), x_value.wrapping_add(x_value));

    let division = || Expr::op("div", [x(), y()]);
    let unsafe_left = binary_schema(Expr::op("add_wrapping", [division(), y()]));
    let unsafe_right = binary_schema(Expr::op("add_wrapping", [y(), division()]));
    let panic = compare(&unsafe_left, &unsafe_right, &options);
    assert_eq!(panic.status, Status::Proved, "{}", panic.reason);
    assert_eq!(panic.safety.left, Status::Refuted);
    assert_eq!(panic.safety.right, Status::Refuted);
}

#[test]
fn changed_product_is_refuted_with_a_native_witness() {
    if std::env::var_os("CIRCUIT_Z3").is_none() {
        return;
    }
    let x = || Expr::var("x");
    let report = compare(
        &schema(Expr::op("add_wrapping", [x(), x()])),
        &schema(Expr::op("mul_wrapping", [x(), Expr::Val(Value::U8(3))])),
        &Options {
            intervals: false,
            ..Options::default()
        },
    );
    assert_eq!(report.status, Status::Refuted, "{}", report.reason);
    let witness = report.witness.unwrap();
    let value = match &witness["x"] {
        Value::U8(value) => *value,
        other => panic!("unexpected witness type: {other:?}"),
    };
    assert_ne!(value.wrapping_add(value), value.wrapping_mul(3));
    assert_eq!(report.safety.left, Status::Proved);
    assert_eq!(report.safety.right, Status::Proved);
}
