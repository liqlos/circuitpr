use anyhow::Result;
use circuit::{
    generate::standalone,
    project::Workspace,
    verify::{Cache, Settings, run, solver},
};
use circuit_prove::Status;
use std::{path::Path, process::Command};

#[test]
fn compile_and_reimport_with_partner_module() -> Result<()> {
    let w = Workspace::open(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/payouts"
        )),
        "",
    )?;
    let files = standalone(&w.view.schema, &w.files)?;
    assert_eq!(files["src/partner.rs"], w.files["src/partner.rs"]);
    let temp = tempfile::tempdir()?;
    circuit_patch::apply(
        temp.path(),
        &circuit_patch::Plan::between(&Default::default(), &files)?,
    )?;
    let build = Command::new("cargo")
        .current_dir(temp.path())
        .args(["check", "--offline"])
        .output()?;
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let new = Workspace::open(temp.path(), "")?;
    if Command::new(solver())
        .arg("-version")
        .output()
        .is_ok_and(|x| x.status.success())
    {
        let proof = run(&new, &Settings::default(), &mut Cache::default(), |_, _| {});
        assert_eq!(proof.checks.len(), 4);
        for c in proof.checks {
            assert_eq!(
                c.status,
                Status::Proved,
                "{} {} {:?}",
                c.node,
                c.reason,
                new.view.diagnostics
            );
        }
    }
    Ok(())
}

#[test]
fn specialized_models_match_their_sources() -> Result<()> {
    for name in ["examples/dispatch", "examples/chunks"] {
        if name.contains("chunks") && Command::new(solver()).arg("-version").output().is_err() {
            continue;
        }
        let w = Workspace::open(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(name),
            "",
        )?;
        let r = run(&w, &Settings::default(), &mut Cache::default(), |_, _| {});
        assert!(!r.checks.is_empty());
        for c in r.checks {
            assert_eq!(c.status, Status::Proved, "{} {}", c.node, c.reason);
        }
    }
    Ok(())
}
