//! Compare regexes extracted from the two pinned ripgrep revisions.
//! The current linked native matcher cannot replay the historical implementation.
use circuit_globs::{Budget, Rules, compare};

fn main() -> anyhow::Result<()> {
    let before: Rules = serde_json::from_str(include_str!("../fixtures/issue-2745-base.json"))?;
    let after: Rules = serde_json::from_str(include_str!("../fixtures/issue-2745-head.json"))?;
    let report = compare(&before, &after, &Budget::default(), true);
    println!("{}", serde_json::to_string_pretty(&report)?);
    anyhow::ensure!(report.status == "REFUTED", "expected a regex difference");
    Ok(())
}
