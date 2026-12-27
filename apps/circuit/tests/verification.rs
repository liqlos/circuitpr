use circuit::{
    project::Workspace,
    verify::{Cache, Settings, run, solver},
};
use circuit_model::Value;
use circuit_prove::Status;
use std::{path::Path, process::Command};

fn sample() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/payouts"
    ))
}
fn available() -> bool {
    Command::new(solver())
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn one_point_and_cached_dependencies() -> anyhow::Result<()> {
    if !available() {
        return Ok(());
    }
    let mut w = Workspace::open(sample(), "payouts::run")?;
    let mut cache = Cache::default();
    let original = run(&w, &Settings::default(), &mut cache, |_, _| {});
    assert_eq!(original.checks.len(), 4);
    for c in &original.checks {
        assert_eq!(c.status, Status::Proved, "{} {}", c.node, c.reason);
    }
    assert!(original.required_met());
    w.view.schema.node_mut("fees::quote").unwrap().bindings[0].op = "gt".into();
    let changed = run(&w, &Settings::default(), &mut cache, |_, _| {});
    let quote = changed
        .checks
        .iter()
        .find(|c| c.node == "fees::quote")
        .unwrap();
    assert_eq!(quote.status, Status::Refuted, "{}", quote.reason);
    let ex = quote.example.as_ref().unwrap();
    assert_eq!(ex.inputs["amount"], Value::U32(5_000_000));
    assert_eq!(ex.differs, Some(true));
    let p = quote.proof.as_ref().unwrap();
    assert!(
        p.intervals_complete,
        "queries={}, reason={}",
        p.queries, p.reason
    );
    assert_eq!(p.intervals.len(), 1);
    assert_eq!(
        (p.intervals[0].start, p.intervals[0].end),
        (5_000_000, 5_000_000)
    );
    assert!(!changed.required_met());
    assert_eq!(changed.checks.iter().filter(|c| c.reused).count(), 2);
    assert_eq!(
        changed
            .checks
            .iter()
            .find(|c| c.node == "run")
            .unwrap()
            .status,
        Status::Refuted
    );
    Ok(())
}

#[test]
fn real_mir_agrees_and_finds_changed_limit() -> anyhow::Result<()> {
    if !available() {
        return Ok(());
    }
    let mut w = Workspace::open(sample(), "")?;
    let scratch = tempfile::tempdir()?;
    let build = circuit_mir::compile(sample(), "payouts", scratch.path())?;
    let opts = Settings {
        mir: Some(&build),
        ..Default::default()
    };
    let mut cache = Cache::default();
    let check = run(&w, &opts, &mut cache, |_, _| {});
    for c in &check.checks {
        assert_eq!(c.status, Status::Proved, "{} {}", c.node, c.reason);
    }
    w.view.schema.node_mut("limits::allows").unwrap().bindings[0].op = "lt".into();
    let check = run(&w, &opts, &mut cache, |_, _| {});
    for c in check
        .checks
        .iter()
        .filter(|c| c.node == "limits::allows" || c.node == "run")
    {
        assert_eq!(c.status, Status::Refuted, "{} {}", c.node, c.reason);
        assert_eq!(c.example.as_ref().unwrap().differs, Some(true));
    }
    Ok(())
}

#[test]
fn zero_budget_and_missing_rule_cannot_pass() -> anyhow::Result<()> {
    let mut w = Workspace::open(sample(), "")?;
    let check = run(
        &w,
        &Settings {
            budget: std::time::Duration::ZERO,
            ..Default::default()
        },
        &mut Cache::default(),
        |_, _| {},
    );
    assert!(check.checks.iter().all(|c| c.status == Status::Open));
    assert!(!check.required_met());
    w.view
        .schema
        .node_mut("partner::adjust")
        .unwrap()
        .results
        .clear();
    let check = run(&w, &Settings::default(), &mut Cache::default(), |_, _| {});
    for c in check
        .checks
        .iter()
        .filter(|c| c.node == "partner::adjust" || c.node == "run")
    {
        assert_eq!(c.status, Status::Open);
    }
    Ok(())
}
