use anyhow::Result;
use circuit::{
    intent::{self, Expectation},
    project::Workspace,
    sync, verify,
};
use circuit_execute::Outcome;
use circuit_model::Value;
use circuit_prove::Status;
use serde_json::json;
use std::{path::Path, process::Command, time::Duration};

const TIME: Duration = Duration::from_secs(15);
fn request(w: &Workspace, edit: serde_json::Value) -> Result<sync::Edit> {
    let r = serde_json::from_value(json!({"revision":w.view.revision,"changes":[edit]}))?;
    intent::prepare(&w.view, r)
}

#[test]
fn example_supplied_separately_catches_a_faithfully_implemented_wrong_edit() -> Result<()> {
    let w = Workspace::open(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/payouts"
        )),
        "",
    )?;
    let expected: Vec<Expectation> = serde_json::from_str(include_str!(
        "../../../examples/payouts/examples/fee-boundary.json"
    ))?;
    let mut wrong = request(
        &w,
        json!({"op":"set","node":"limits::allows","binding":"result","formula":"requested < remaining"}),
    )?;
    wrong.expect = expected.clone();
    let v = sync::preview(&w, None, &wrong, TIME)?.preview;
    assert!(!v.ready);
    assert_eq!(
        v.examples.iter().map(|x| x.matched).collect::<Vec<_>>(),
        [true, false, true]
    );
    assert!(
        v.conflicts
            .iter()
            .any(|s| s.contains("5000000") && s.contains("10000") && s.contains("15000"))
    );
    if Command::new(verify::solver())
        .arg("-version")
        .output()
        .is_ok_and(|p| p.status.success())
    {
        assert_eq!(v.after.checks.len(), 4);
        assert!(v.after.checks.iter().all(|x| x.status == Status::Proved));
    }
    let mut right = request(
        &w,
        json!({"op":"set","node":"fees::quote","binding":"upper","formula":"amount > 5000000"}),
    )?;
    right.expect = expected;
    let expired = sync::preview(&w, None, &right, Duration::ZERO)?;
    assert!(!expired.preview.ready);
    assert!(
        expired
            .preview
            .examples
            .iter()
            .all(|e| !e.matched && matches!(e.schema, Outcome::Open { .. }))
    );
    let p = sync::preview(&w, None, &right, TIME)?;
    assert!(p.preview.ready, "{:?}", p.preview.conflicts);
    assert!(p.preview.examples.iter().all(|x| x.matched));
    assert_eq!(p.preview.changed, ["circuit.json", "src/fees.rs"]);
    let mut e = right.expect[0].clone();
    e.outputs.insert("nonexistent".into(), Value::U32(0));
    assert!(intent::observe(&w, &e).is_err());
    e.outputs.remove("nonexistent");
    e.inputs.insert("typo".into(), Value::U32(1));
    assert!(intent::observe(&w, &e).is_err());
    e.inputs.remove("typo");
    e.inputs.insert("amount".into(), Value::U16(111));
    assert!(intent::observe(&w, &e).is_err());
    Ok(())
}

#[test]
fn create_rule_and_scenario_from_empty_directory_then_compile_locked() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let w = Workspace::open(root, "")?;
    let data = json!({"changes":[
        {"op":"create","node":"rebate","input":"amount","type":"u32","formula":"if(amount >= 300, amount - 300, 0)"},
        {"op":"scenario","case":{"node":"rebate","name":"Граница","rows":[{"amount":{"u32":299}},{"amount":{"u32":301}}]}}
    ],"revision":w.view.revision});
    let mut req = intent::prepare(&w.view, serde_json::from_value(data.clone())?)?;
    req.expect = serde_json::from_value(
        json!([{"node":"rebate","inputs":{"amount":{"u32":301}},"outputs":{"result":{"u32":1}}}]),
    )?;
    let p = sync::preview(&w, None, &req, TIME)?;
    assert!(p.preview.ready, "{:?}", p.preview.conflicts);
    assert!(root.read_dir()?.next().is_none());
    sync::apply(root, &p.plan)?;
    let actual = Workspace::open(root, "")?;
    assert!(
        intent::prepare(&actual.view, serde_json::from_value(data)?)
            .unwrap_err()
            .to_string()
            .contains("изменились")
    );
    assert!(
        request(
            &actual,
            json!({"op":"scenario","case":{"node":"rebate","name":"a","rows":[{}]}})
        )
        .is_err()
    );
    assert!(request(&actual,json!({"op":"scenario","case":{"node":"rebate","name":"a","rows":[{"amount":{"u32":2}}],"feedback":{"amount":"lost"}}})).is_err());
    let c = circuit_mir::compile_with(
        root,
        "circuit-generated",
        &root.join("target"),
        &circuit_mir::Configuration::default(),
    )?;
    let output = circuit::native::check(root, &actual, &c, "rebate", None, None)?;
    assert_eq!(output.observations.len(), 2);
    for (x, expected) in output.observations.iter().zip([0, 1]) {
        assert_eq!(x.differs, Some(false));
        let Outcome::Returned { values } = &x.actual else {
            panic!("rebate failed")
        };
        assert_eq!(values, &[Value::U32(expected)]);
    }
    if Command::new(verify::solver())
        .arg("-version")
        .output()
        .is_ok_and(|p| p.status.success())
    {
        let result = Command::new(env!("CARGO_BIN_EXE_circuit"))
            .arg("-C")
            .arg(root)
            .args(["verify", "--mir", "--native", "--strict", "--json"])
            .output()?;
        assert!(
            result.status.success(),
            "{} {}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        let data: serde_json::Value = serde_json::from_slice(&result.stdout)?;
        assert_eq!(data["engine"], "rustc-mir");
        assert_eq!(data["checks"][0]["status"], "proved");
        assert!(
            data["checks"][0]["native"]["observations"]
                .as_array()
                .unwrap()
                .len()
                >= 2
        );
    }
    Ok(())
}

#[test]
fn refusing_equality_must_not_hide_newly_accepted_requests_above_quota() -> Result<()> {
    let w = Workspace::open(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/payouts"
        )),
        "",
    )?;
    let mut edit = request(
        &w,
        json!({"op":"set","node":"limits::allows","binding":"result","formula":"if(requested == remaining, false, true)"}),
    )?;
    edit.expect = serde_json::from_str(include_str!(
        "../../../examples/payouts/examples/quota-boundary.json"
    ))?;
    let p = sync::preview(&w, None, &edit, TIME)?.preview;
    assert!(!p.ready);
    assert_eq!(
        p.examples.iter().map(|x| x.matched).collect::<Vec<_>>(),
        [true, true, false]
    );
    if !Command::new(verify::solver())
        .arg("-version")
        .output()
        .is_ok_and(|p| p.status.success())
    {
        return Ok(());
    }
    let quota = p
        .impact
        .checks
        .iter()
        .find(|c| c.node == "limits::allows")
        .unwrap();
    let parent = p.impact.checks.iter().find(|c| c.node == "run").unwrap();
    let cause = &parent
        .proof
        .as_ref()
        .unwrap()
        .exact_condition
        .as_ref()
        .unwrap()
        .predicate;
    let mut predicate = w.raw.clone();
    let n = predicate.node_mut("run").unwrap();
    n.bindings = vec![circuit_model::Binding::new("differs", cause.clone())];
    n.results = vec![circuit_model::Output::new("differs")];
    n.outputs.clear();
    for (amount, remaining, changed) in [
        (15001, 0, true),
        (15001, 1, true),
        (15001, 2, false),
        (5_000_000, 4_990_000, true),
        (u32::MAX, u32::MAX, false),
    ] {
        let values = std::collections::BTreeMap::from([
            ("amount".into(), Value::U32(amount)),
            ("remaining".into(), Value::U32(remaining)),
        ]);
        let run = circuit_execute::execute(&predicate, "run", &values, &Default::default());
        let Outcome::Returned { values } = run.outcome else {
            panic!("expected a total predicate")
        };
        assert_eq!(values, [Value::Bool(changed)]);
    }
    let mut flips = std::collections::BTreeSet::new();
    for x in [
        quota.example.as_ref().unwrap(),
        quota.opposite.as_ref().unwrap(),
    ] {
        let requested = x.inputs["requested"].as_int().unwrap();
        let remaining = x.inputs["remaining"].as_int().unwrap();
        let (Outcome::Returned { values: old }, Outcome::Returned { values: new }) =
            (&x.left.outcome, &x.right.outcome)
        else {
            panic!("expected two decisions")
        };
        assert_eq!(old, &[Value::Bool(requested <= remaining)]);
        assert_eq!(new, &[Value::Bool(requested != remaining)]);
        flips.insert(requested.cmp(&remaining));
    }
    assert_eq!(
        flips,
        std::collections::BTreeSet::from([std::cmp::Ordering::Equal, std::cmp::Ordering::Greater])
    );
    Ok(())
}

#[test]
fn an_example_only_resolves_a_choice_when_the_two_forms_disagree() -> Result<()> {
    if !Command::new(verify::solver())
        .arg("-version")
        .output()
        .is_ok_and(|p| p.status.success())
    {
        return Ok(());
    }
    let w = Workspace::open(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/payouts"
        )),
        "",
    )?;
    let mut edit = request(
        &w,
        json!({"op":"set","node":"fees::quote","binding":"tariff","formula":"if(upper, 10000, 12000)"}),
    )?;
    for (amount, fee, ready, sites) in [
        (12000, 12000, false, 0),
        (12001, 12000, true, 2),
        (12001, 12001, true, 1),
        (12001, 14500, false, 0),
    ] {
        edit.expect = serde_json::from_value(
            json!([{"node":"fees::quote","inputs":{"amount":{"u32":amount}},"outputs":{"fee":{"u32":fee}}}]),
        )?;
        let p = sync::preview(&w, None, &edit, TIME)?;
        assert_eq!(
            p.preview.ready, ready,
            "{amount} {fee} {:?}",
            p.preview.conflicts
        );
        if ready {
            assert!(p.preview.ambiguities.is_empty());
            let rust = p
                .plan
                .changes
                .iter()
                .find(|x| x.path == "src/fees.rs")
                .unwrap()
                .after
                .as_ref()
                .unwrap();
            assert_eq!(rust.matches("12_000").count(), sites);
            assert!(p.preview.examples[0].matched);
        } else {
            assert_eq!(p.preview.ambiguities.len(), 1);
        }
    }
    Ok(())
}

#[test]
fn replacing_projected_control_flow_preserves_rust_and_another_edit() -> Result<()> {
    let w = Workspace::open(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/payouts"
        )),
        "",
    )?;
    let mut edit = request(
        &w,
        json!({"op":"set","node":"fees::quote","binding":"tariff","formula":"10000"}),
    )?;
    edit.expect = serde_json::from_value(
        json!([{"node":"fees::quote","inputs":{"amount":{"u32":14000}},"outputs":{"fee":{"u32":10000}}}]),
    )?;
    let p = sync::preview(&w, None, &edit, TIME)?;
    assert!(p.preview.ready, "{:?}", p.preview.conflicts);
    let files = p.plan.inverse().inputs;
    assert_eq!(files["src/partner.rs"], w.files["src/partner.rs"]);
    assert!(files["src/fees.rs"].starts_with("/// Amounts"));
    let temp = tempfile::tempdir()?;
    for (name, text) in &files {
        let path = temp.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(path, text)?;
    }
    let built = Command::new("cargo")
        .args(["check", "--locked", "--offline"])
        .current_dir(temp.path())
        .output()?;
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let again = Workspace::open(temp.path(), "")?;
    let second = request(
        &again,
        json!({"op":"set","node":"fees::quote","binding":"tariff","formula":"11000"}),
    )?;
    let q = sync::preview(&again, None, &second, TIME)?;
    assert!(q.preview.ready, "{:?}", q.preview.conflicts);
    assert!(q.plan.inverse().inputs["src/fees.rs"].contains("11000u32"));
    Ok(())
}
