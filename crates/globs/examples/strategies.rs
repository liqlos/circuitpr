//! Run with RULES PATHS. The native implementation remains open beyond these samples.
use circuit_globs::{Budget, Rules, strategies};
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "usage: strategies RULES PATHS");
    let rules = Rules::import(&std::fs::read_to_string(&args[1])?)?;
    let paths = std::fs::read_to_string(&args[2])?
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let budget = Budget {
        milliseconds: 120_000,
        ..Budget::default()
    };
    let report = strategies(&rules, &paths, &budget)?;
    println!(
        "native={} paths={} singleton={} aggregate={} model_proved={} model_open={} mismatches={} ms={}",
        report.native_status,
        report.paths_checked,
        report.singleton_checks,
        report.aggregate_checks,
        report
            .models
            .iter()
            .filter(|m| m.status == "PROVED_MODEL")
            .count(),
        report.models.iter().filter(|m| m.status == "OPEN").count(),
        report.mismatches.len(),
        report.elapsed_ms
    );
    for mismatch in &report.mismatches {
        eprintln!("{mismatch}");
    }
    anyhow::ensure!(report.mismatches.is_empty(), "strategy mismatch");
    Ok(())
}
