use anyhow::Result;
use circuit::{
    project::{Workspace, read_files},
    sync::{self, Edit, FromSide},
    verify::solver,
};
use circuit_execute::Outcome;
use circuit_model::{Expr, Implementation, Mode, Node, Port, Value};
use circuit_prove::Status;
use std::{path::Path, process::Command, time::Duration};
const BUDGET: Duration = Duration::from_secs(18);
fn available() -> bool {
    Command::new(solver())
        .arg("-version")
        .output()
        .is_ok_and(|x| x.status.success())
}
fn sample() -> Result<Workspace> {
    Workspace::open(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/payouts"
        )),
        "",
    )
}
fn edit(w: &Workspace, op: &str) -> Edit {
    let mut s = w.view.schema.clone();
    s.node_mut("fees::quote").unwrap().bindings[0].op = op.into();
    Edit {
        schema: Some(s),
        ..Edit::default()
    }
}

#[test]
fn patch_inverse_comparison_and_batch_then_undo() -> Result<()> {
    if !available() {
        return Ok(());
    }
    let w = sample()?;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    circuit_patch::apply(
        root,
        &circuit_patch::Plan::between(&Default::default(), &w.files)?,
    )?;
    let req = edit(&w, "gt");
    let proposed = sync::preview(&w, None, &req, BUDGET)?;
    let p = &proposed.preview;
    assert!(p.ready, "{:?}", p.conflicts);
    assert_eq!(read_files(root)?, w.files);
    assert!(p.diff.contains("+    } else if amount <= 5_000_000 {"));
    assert_eq!(p.changed, ["circuit.json", "src/fees.rs"]);
    assert!(p.after.checks.iter().all(|c| c.status == Status::Proved));
    let batch = &p.impact.scenarios[0];
    assert_eq!(batch.changed, vec![0, 1], "{batch:#?}");
    assert_eq!(batch.transfers.len(), 1);
    let t = &batch.transfers[0];
    assert_eq!(t.cause, circuit::review::Cause::Carried);
    assert_eq!(t.inputs[0].input, "remaining");
    assert_eq!(t.inputs[0].before, Value::U32(0));
    assert_eq!(t.inputs[0].after, Value::U32(5000));
    let Outcome::Returned { values } = &batch.after.runs[1].outcome else {
        panic!("second transaction")
    };
    assert_eq!(values[2], Value::Bool(true));
    assert_eq!(values[1], Value::U32(5000));
    sync::apply(root, &proposed.plan)?;
    let new = Workspace::open(root, "")?;
    let check = Command::new("cargo")
        .current_dir(root)
        .args(["run", "--locked", "--example", "batch", "--offline"])
        .output()?;
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let output = String::from_utf8(check.stdout)?;
    assert!(output.contains("sent=5000"), "{output}");
    assert!(
        sync::preview(&new, None, &Edit::default(), BUDGET)?
            .plan
            .changes
            .is_empty()
    );
    sync::apply(root, &proposed.plan.inverse())?;
    assert_eq!(read_files(root)?, w.files);
    std::fs::write(root.join("src/extra.rs"), "pub fn extra() {}")?;
    assert!(sync::apply(root, &proposed.plan).is_err());
    assert_eq!(
        std::fs::read_to_string(root.join("src/fees.rs"))?,
        w.files["src/fees.rs"]
    );
    Ok(())
}

#[test]
fn choose_linked_or_independent_cutoff() -> Result<()> {
    if !available() {
        return Ok(());
    }
    let w = sample()?;
    let mut s = w.view.schema.clone();
    s.node_mut("fees::quote").unwrap().bindings[1].args[2] = Expr::u32(12_000);
    let propose = |s| {
        sync::preview(
            &w,
            None,
            &Edit {
                schema: Some(s),
                ..Default::default()
            },
            BUDGET,
        )
    };
    let p = propose(s.clone())?;
    assert!(!p.preview.ready);
    let proof = p.preview.ambiguities[0].difference.proof.as_ref().unwrap();
    assert!(proof.intervals_complete);
    assert_eq!(
        (proof.intervals[0].start, proof.intervals[0].end),
        (12001, 14999)
    );
    for (choice, replacements) in [("linked", 2), ("independent", 1)] {
        s.node_mut("fees::quote")
            .unwrap()
            .decisions
            .insert("fee".into(), choice.into());
        let p = propose(s.clone())?;
        assert!(p.preview.ready, "{:?}", p.preview.conflicts);
        let text = p
            .plan
            .changes
            .iter()
            .find(|x| x.path == "src/fees.rs")
            .unwrap()
            .after
            .as_ref()
            .unwrap();
        assert_eq!(text.matches("12_000").count(), replacements);
        assert!(p.preview.after.required_met());
        let again = Workspace::new(p.plan.inverse().inputs, "")?;
        assert!(
            sync::preview(&again, None, &Edit::default(), BUDGET)?
                .plan
                .changes
                .is_empty()
        );
    }
    Ok(())
}

#[test]
fn manual_insert_exposes_dependencies_and_later_contract() -> Result<()> {
    if !available() {
        return Ok(());
    }
    let w = sample()?;
    let mut s = w.view.schema.clone();
    let id = "adjustment::apply";
    let manual = Node {
        id: id.into(),
        kind: "opaque".into(),
        inputs: vec![Port::new("amount", "u32")],
        outputs: vec![Port::new("after", "u32")],
        implementation: Some(Implementation {
            mode: Mode::Manual,
            symbol: id.into(),
            file: Some("src/adjustment.rs".into()),
        }),
        ..Default::default()
    };
    s.node_mut("run").unwrap().bindings[3].args[0] =
        Expr::op(format!("call:{id}"), [Expr::var("net")]);
    s.nodes.push(manual);
    let req = Edit {
        schema: Some(s),
        manual: std::collections::BTreeMap::from([(
            id.into(),
            "amount.saturating_sub(500)".into(),
        )]),
        ..Default::default()
    };
    let p = sync::preview(&w, None, &req, BUDGET)?;
    assert!(p.preview.ready, "{:?}", p.preview.conflicts);
    let after = Workspace::new(p.plan.inverse().inputs, "")?;
    assert!(after.files["src/lib.rs"].contains("partner::adjust(crate::adjustment::apply(net))"));
    for n in [id, "run", "fees::quote"] {
        let status = p
            .preview
            .after
            .checks
            .iter()
            .find(|c| c.node == n)
            .unwrap()
            .status;
        assert_eq!(
            status,
            if n == "fees::quote" {
                Status::Proved
            } else {
                Status::Open
            }
        );
    }
    let next = sync::preview(
        &after,
        None,
        &Edit {
            adopt: vec![id.into()],
            ..Default::default()
        },
        BUDGET,
    )?;
    assert!(next.preview.ready, "{:?}", next.preview.conflicts);
    assert_eq!(next.preview.changed, ["circuit.json"]);
    assert!(next.preview.schema.node(id).unwrap().is_manual());
    assert!(
        next.preview.after.required_met(),
        "{:?}",
        next.preview
            .after
            .checks
            .iter()
            .map(|c| &c.reason)
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn code_first_keeps_real_panic_diagnostic_and_conflict() -> Result<()> {
    if !available() {
        return Ok(());
    }
    let w = sample()?;
    let mut altered = w.files.clone();
    let fee = altered.get_mut("src/fees.rs").unwrap();
    *fee = fee.replace("\n        15_000", "\n        16_000");
    let b = Workspace::new(altered, "")?;
    let p = sync::preview(
        &b,
        Some(&w),
        &Edit {
            from: FromSide::Code,
            ..Default::default()
        },
        BUDGET,
    )?;
    assert!(p.preview.ready, "{:?}", p.preview.conflicts);
    assert_eq!(p.preview.changed, ["circuit.json"]);
    let claim = p
        .preview
        .after
        .checks
        .iter()
        .find(|c| c.node == "fees::quote")
        .unwrap();
    assert_eq!(claim.status, Status::Proved);
    assert_eq!(claim.proof.as_ref().unwrap().safety.right, Status::Refuted);
    let conflict = sync::preview(
        &b,
        Some(&w),
        &Edit {
            from: FromSide::Both,
            ..edit(&w, "gt")
        },
        BUDGET,
    )?;
    assert!(!conflict.preview.ready);
    assert!(!conflict.preview.conflicts.is_empty());
    Ok(())
}
