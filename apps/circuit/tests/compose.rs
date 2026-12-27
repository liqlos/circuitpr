use anyhow::Result;
use circuit::{intent, native, project::Workspace, sync, verify};
use circuit_execute::Outcome;
use circuit_model::Value;
use serde_json::json;
use std::{process::Command, time::Duration};

#[test]
fn define_caller_before_callee_and_carry_state_through_native_rust() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let w = Workspace::open(root, "")?;
    let request = serde_json::from_str(include_str!("../../../examples/inventory/create.json"))?;
    let mut edit = intent::prepare(&w.view, request)?;
    edit.expect = serde_json::from_str(include_str!("../../../examples/inventory/expected.json"))?;
    let p = sync::preview(&w, None, &edit, Duration::from_secs(15))?;
    assert!(
        p.preview.ready,
        "{:?} {:?}",
        p.preview.conflicts, p.preview.warnings
    );
    assert!(p.preview.examples.iter().all(|e| e.matched));
    assert_eq!(p.preview.schema.entry, "inventory::checkout");
    sync::apply(root, &p.plan)?;
    let actual = Workspace::open(root, "")?;
    let compiled = circuit_mir::compile_with(
        root,
        "circuit-generated",
        &root.join("target"),
        &Default::default(),
    )?;
    let run = native::check(root, &actual, &compiled, "inventory::checkout", None, None)?;
    assert_eq!(run.observations.len(), 4);
    let expected = [(4, true), (4, false), (0, true), (0, false)];
    for (observation, (remaining, accepted)) in run.observations.iter().zip(expected) {
        assert_eq!(observation.differs, Some(false));
        let Outcome::Returned { values } = &observation.actual else {
            panic!("expected result")
        };
        assert_eq!(values, &[Value::U32(remaining), Value::Bool(accepted)]);
    }
    if Command::new(verify::solver())
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        let r = Command::new(env!("CARGO_BIN_EXE_circuit"))
            .arg("-C")
            .arg(root)
            .args(["verify", "--mir", "--native", "--strict", "--json"])
            .output()?;
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout));
        let report: serde_json::Value = serde_json::from_slice(&r.stdout)?;
        let checks = report["checks"].as_array().unwrap();
        assert_eq!(checks.len(), 2);
        assert!(checks.iter().all(|c| c["status"] == "proved"));
    }
    let stock = root.join("src/stock.rs");
    let source = std::fs::read_to_string(&stock)?;
    std::fs::write(
        &stock,
        source.replace(
            "    let allowed",
            "    // Preserve this manual note.\n    let allowed",
        ),
    )?;
    let actual = Workspace::open(root, "")?;
    let change = json!({"changes":[
        {"op":"set","node":"stock::reserve","binding":"allowed","formula":"requested < stock"}
    ]});
    let edit = intent::prepare(&actual.view, serde_json::from_value(change)?)?;
    let p = sync::preview(&actual, None, &edit, Duration::from_secs(15))?;
    assert!(p.preview.ready, "{:?}", p.preview.conflicts);
    sync::apply(root, &p.plan)?;
    assert!(std::fs::read_to_string(&stock)?.contains("// Preserve this manual note."));
    let actual = Workspace::open(root, "")?;
    let compiled = circuit_mir::compile_with(
        root,
        "circuit-generated",
        &root.join("target"),
        &Default::default(),
    )?;
    let run = native::check(root, &actual, &compiled, "inventory::checkout", None, None)?;
    let Outcome::Returned { values } = &run.observations[2].actual else {
        panic!("expected result")
    };
    assert_eq!(values, &[Value::U32(4), Value::Bool(false)]);
    Ok(())
}

#[test]
fn invalid_definitions_and_unchecked_recursion_are_rejected() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let w = Workspace::open(dir.path(), "")?;
    let attempt = |changes| {
        intent::prepare(
            &w.view,
            serde_json::from_value(json!({"changes":changes})).unwrap(),
        )
    };
    let definition = |node: &str, formula: &str| {
        json!({
            "op":"define","node":node,
            "inputs":[{"id":"x","type":"u8"}],
            "outputs":[{"id":"result","type":"u8"}],
            "rules":[{"id":"result","formula":formula}]
        })
    };
    let recursive = attempt(json!([
        definition("a", "call(\"b\", x)"),
        definition("b", "call(\"a\", x)")
    ]))
    .unwrap_err();
    assert!(recursive.to_string().contains("инварианта"));
    assert!(attempt(json!([definition("a", "missing + 1")])).is_err());
    let mut invalid = definition("a", "x");
    invalid["inputs"][0]["type"] = json!("String");
    assert!(attempt(json!([invalid])).is_err());
    let mut invalid = definition("a", "x");
    invalid["rules"] = json!([]);
    assert!(attempt(json!([invalid])).is_err());
    Ok(())
}
