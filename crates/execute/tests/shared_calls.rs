use circuit_execute::{Options, Outcome, execute, execute_until};
use circuit_model::{Binding, Expr, Node, Output, Port, Schema, Value};
use std::{collections::BTreeMap, time::Instant};

fn layer(id: &str, child: Option<&str>) -> Node {
    let bindings = match child {
        Some(child) => vec![
            Binding::new("a", Expr::op(format!("call:{child}"), vec![Expr::var("x")])),
            Binding::new("b", Expr::op(format!("call:{child}"), vec![Expr::var("x")])),
            Binding::new(
                "result",
                Expr::op("add_exact", vec![Expr::var("a"), Expr::var("b")]),
            ),
        ],
        None => vec![Binding::new("result", Expr::var("x"))],
    };
    Node {
        id: id.into(),
        kind: "pure".into(),
        inputs: vec![Port::new("x", "u64")],
        outputs: vec![Port::new("result", "u64")],
        bindings,
        results: vec![Output::new("result")],
        ..Node::default()
    }
}

#[test]
fn repeated_calls_reference_prior_trace_without_expanding_the_tree() {
    let mut schema = Schema::default();
    schema.nodes.push(layer("n0", None));
    for i in 1..=30 {
        schema
            .nodes
            .push(layer(&format!("n{i}"), Some(&format!("n{}", i - 1))));
    }
    let inputs = BTreeMap::from([("x".into(), Value::U64(1))]);
    let run = execute(&schema, "n30", &inputs, &Options::default());
    assert!(
        matches!(run.outcome, Outcome::Returned { values } if values == vec![Value::U64(1 << 30)])
    );
    assert_eq!(run.calls.len(), 61);
    assert_eq!(run.trace.len(), 121);
    for (index, call) in run.calls.iter().enumerate() {
        if let Some(reused) = &call.reused {
            assert!(reused.call < index);
            assert_eq!(run.calls[reused.call].node, call.node);
            assert!(reused.start <= reused.end && reused.end <= run.trace.len());
        }
    }
    assert_eq!(run.trace.iter().filter(|s| s.reused.is_some()).count(), 30);
    assert!(matches!(
        execute_until(
            &schema,
            "n30",
            &inputs,
            &Options::default(),
            Some(Instant::now())
        )
        .outcome,
        Outcome::Open { .. }
    ));
}

#[test]
fn different_inputs_and_simulated_or_effectful_nodes_are_not_reused() {
    let mut leaf = layer("leaf", None);
    let mut parent = layer("parent", Some("leaf"));
    parent.bindings[1] = Binding::new("b", Expr::op("call:leaf", vec![Expr::Val(Value::U64(2))]));
    let inputs = BTreeMap::from([("x".into(), Value::U64(1))]);
    let mut schema = Schema {
        nodes: vec![leaf.clone(), parent.clone()],
        ..Schema::default()
    };
    let run = execute(&schema, "parent", &inputs, &Options::default());
    assert!(matches!(run.outcome, Outcome::Returned { values } if values == vec![Value::U64(3)]));
    assert!(run.calls.iter().all(|c| c.reused.is_none()));
    parent.bindings[1] = Binding::new("b", Expr::op("call:leaf", vec![Expr::var("x")]));
    leaf.effects = Some(serde_json::json!({"observe": true}));
    schema.nodes = vec![leaf, parent];
    let run = execute(&schema, "parent", &inputs, &Options::default());
    assert!(run.calls.iter().all(|c| c.reused.is_none()));
}
