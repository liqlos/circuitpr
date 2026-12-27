//! Audit a gitignore file against a newline-delimited list of relative paths.
use circuit_globs::{Rules, audit};
use std::{env, fs};

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = env::args().collect();
    anyhow::ensure!(args.len() == 3, "usage: audit RULES PATHS");
    let rules = Rules::import(&fs::read_to_string(&args[1])?)?;
    let paths: Vec<_> = fs::read_to_string(&args[2])?
        .lines()
        .map(str::to_owned)
        .collect();
    let result = audit(&rules, &paths, true)?;
    println!(
        "{} checks, {} mismatches",
        result.checked,
        result.mismatches.len()
    );
    for mismatch in &result.mismatches {
        eprintln!("{mismatch:?}");
    }
    anyhow::ensure!(
        result.mismatches.is_empty(),
        "native and regex results differ"
    );
    Ok(())
}
