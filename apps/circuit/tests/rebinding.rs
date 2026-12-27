use anyhow::Result;
use circuit::{
    project::Workspace,
    sync::{self, Edit, FromSide},
    verify::solver,
};
use circuit_execute::{Options, Outcome, execute};
use circuit_model::{Expr, Value};
use circuit_prove::Status;
use std::{collections::BTreeMap, path::Path, process::Command, time::Duration};

const BUDGET: Duration = Duration::from_secs(18);

fn available() -> bool {
    Command::new(solver())
        .arg("-version")
        .output()
        .is_ok_and(|x| x.status.success())
}

fn base() -> Result<Workspace> {
    Workspace::open(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/payouts"
        )),
        "",
    )
}

fn edited_threshold(base: &Workspace) -> Edit {
    let mut schema = base.view.schema.clone();
    let quote = schema.node_mut("fees::quote").unwrap();
    let upper = quote.bindings.iter_mut().find(|b| b.id == "upper").unwrap();
    upper.args[1] = Expr::u32(6_000_000);
    Edit {
        schema: Some(schema),
        from: FromSide::Both,
        ..Default::default()
    }
}

#[test]
fn refactored_helper_receives_schema_edit_without_rewriting_caller() -> Result<()> {
    if !available() {
        return Ok(());
    }
    let original = base()?;
    let mut files = original.files.clone();
    let source = "/// Amounts are in minor units. The fee cannot exceed the amount.\npub fn quote(amount: u32) -> (u32, u32) {\n    let fee = amount.min(tariff(amount));\n    (fee, amount - fee)\n}\n\nfn tariff(amount: u32) -> u32 {\n    if amount >= 5_000_000 { 10_000 } else { 15_000 }\n}\n";
    files.insert("src/fees.rs".into(), source.into());
    let current = Workspace::new(files.clone(), "")?;
    let proposal = sync::preview(
        &current,
        Some(&original),
        &edited_threshold(&original),
        BUDGET,
    )?;
    assert!(proposal.preview.ready, "{:#?}", proposal.preview.conflicts);
    let next = Workspace::new(proposal.plan.inverse().inputs, "")?;
    let result = &next.files["src/fees.rs"];
    assert_eq!(result, &source.replace("5_000_000", "6_000_000"));
    assert!(
        proposal
            .preview
            .after
            .checks
            .iter()
            .any(|c| c.node == "fees::quote" && c.status == Status::Proved)
    );
    assert!(
        sync::preview(&next, None, &Edit::default(), BUDGET)?
            .plan
            .changes
            .is_empty()
    );
    for (amount, fee) in [
        (4_999_999, 15_000),
        (5_000_000, 15_000),
        (5_999_999, 15_000),
        (6_000_000, 10_000),
    ] {
        let inputs = BTreeMap::from([("amount".into(), Value::U32(amount))]);
        let result = execute(
            &next.view.schema,
            "fees::quote",
            &inputs,
            &Options::default(),
        );
        let expected = vec![Value::U32(fee), Value::U32(amount - fee)];
        assert!(matches!(result.outcome, Outcome::Returned { values } if values == expected));
    }
    Ok(())
}

#[test]
fn renamed_symbol_rebinds_stable_id_and_preserves_callers() -> Result<()> {
    if !available() {
        return Ok(());
    }
    let original = base()?;
    let mut files = original.files.clone();
    for (path, from, to) in [
        ("src/fees.rs", "fn quote(", "fn quote_new("),
        ("src/lib.rs", "fees::quote(", "fees::quote_new("),
    ] {
        let text = files.get_mut(path).unwrap();
        assert!(text.contains(from));
        *text = text.replace(from, to);
    }
    let current = Workspace::new(files.clone(), "")?;
    let proposal = sync::preview(
        &current,
        Some(&original),
        &Edit {
            from: FromSide::Both,
            ..Default::default()
        },
        BUDGET,
    )?;
    assert!(proposal.preview.ready, "{:#?}", proposal.preview.conflicts);
    let next = Workspace::new(proposal.plan.inverse().inputs, "")?;
    assert_eq!(next.files["src/fees.rs"], files["src/fees.rs"]);
    assert_eq!(next.files["src/lib.rs"], files["src/lib.rs"]);
    let node = next.view.schema.node("fees::quote").unwrap();
    assert_eq!(node.symbol(), "fees::quote_new");
    assert!(next.view.schema.node("fees::quote_new").is_none());
    assert!(
        sync::preview(&next, None, &Edit::default(), BUDGET)?
            .plan
            .changes
            .is_empty()
    );
    Ok(())
}

#[test]
fn manual_change_requires_adoption_and_never_overwrites_body() -> Result<()> {
    if !available() {
        return Ok(());
    }
    let original = base()?;
    let mut files = original.files.clone();
    let body = "pub fn adjust(net: u32) -> u32 { net.saturating_sub(10) }\n";
    files.insert("src/partner.rs".into(), body.into());
    let current = Workspace::new(files, "")?;
    let proposed = sync::preview(
        &current,
        Some(&original),
        &Edit {
            from: FromSide::Both,
            ..Default::default()
        },
        BUDGET,
    )?;
    assert!(!proposed.preview.ready);
    assert!(
        proposed
            .preview
            .conflicts
            .iter()
            .any(|s| s.contains("partner::adjust")),
        "{:#?}",
        proposed.preview.conflicts
    );
    let adopted = sync::preview(
        &current,
        Some(&original),
        &Edit {
            from: FromSide::Both,
            adopt: vec!["partner::adjust".into()],
            ..Default::default()
        },
        BUDGET,
    )?;
    assert!(adopted.preview.ready, "{:#?}", adopted.preview.conflicts);
    assert_eq!(adopted.plan.inverse().inputs["src/partner.rs"], body);
    assert!(
        adopted
            .preview
            .schema
            .node("partner::adjust")
            .unwrap()
            .is_manual()
    );
    Ok(())
}
