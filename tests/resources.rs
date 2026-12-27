use circuit::{
    project::Workspace,
    verify::{Cache, Settings, run},
};
use circuit_prove::Status;
use serde_json::{Value, json};
use std::{fs, process::Command};

fn make_project(width: usize, depth: usize) -> anyhow::Result<tempfile::TempDir> {
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join("src"))?;
    let mut source = String::new();
    let mut nodes = Vec::new();
    for i in 0..width {
        let id = format!("rule_{i}");
        source += &format!("pub fn {id}(x:bool)->bool {{ {}x }}\n", "!".repeat(depth));
        nodes.push(json!({
            "id":id,"kind":"pure","inputs":[{"id":"x","type":"bool"}],
            "outputs":[{"id":"result","type":"bool"}],
            "bindings":[{"id":"result","op":"not","args":["x"]}],
            "results":[{"ref":"result"}]
        }));
    }
    let input = format!(
        r#"{}"x"{}"#,
        r#"{"op":"not","args":["#.repeat(depth - 1),
        "]}".repeat(depth - 1)
    );
    let schema = json!({"format":6,"entry":"rule_0","nodes":nodes})
        .to_string()
        .replace(r#""args":["x"]"#, &format!(r#""args":[{input}]"#));
    fs::write(dir.path().join("circuit.json"), schema)?;
    fs::write(dir.path().join("src/lib.rs"), source)?;
    Ok(dir)
}

#[test]
fn wide_model_reuses_every_unchanged_block() -> anyhow::Result<()> {
    let dir = make_project(310, 1)?;
    let mut w = Workspace::open(dir.path(), "")?;
    let mut cache = Cache::default();
    let first = run(&w, &Settings::default(), &mut cache, |_, _| {});
    assert_eq!(first.checks.len(), 310);
    assert!(first.checks.iter().all(|c| c.status == Status::Proved));
    w.view.schema.node_mut("rule_0").unwrap().results[0].r#ref = "x".into();
    let next = run(&w, &Settings::default(), &mut cache, |_, _| {});
    assert_eq!(next.checks.iter().filter(|c| c.reused).count(), 309);
    let changed = next.checks.iter().find(|c| c.node == "rule_0").unwrap();
    assert!(!changed.reused && changed.status != Status::Proved);
    Ok(())
}

#[test]
fn deeply_nested_rules_compare_without_a_solver_when_total_and_identical() -> anyhow::Result<()> {
    let dir = make_project(1, 144)?;
    let output = Command::new(env!("CARGO_BIN_EXE_circuit"))
        .env("CIRCUIT_Z3", dir.path().join("missing-z3"))
        .arg("-C")
        .arg(dir.path())
        .args(["verify", "--strict", "--json"])
        .output()?;
    assert!(
        output.status.success(),
        "{} {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let r: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(r["checks"][0]["status"], "proved");
    Ok(())
}

#[test]
fn large_formula_detects_a_single_negation_difference() -> anyhow::Result<()> {
    let available = Command::new(circuit::verify::solver())
        .arg("-version")
        .output()
        .is_ok_and(|r| r.status.success());
    if !available && std::env::var_os("CIRCUIT_REQUIRE_Z3").is_none() {
        return Ok(());
    }
    let dir = make_project(1, 4096)?;
    for (body, status, exit) in [("x", "proved", 0), ("!x", "refuted", 1)] {
        fs::write(
            dir.path().join("src/lib.rs"),
            format!("pub fn rule_0(x: bool) -> bool {{ {body} }}"),
        )?;
        let output = Command::new(env!("CARGO_BIN_EXE_circuit"))
            .arg("-C")
            .arg(dir.path())
            .args(["verify", "--strict", "--json"])
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(exit),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let r: Value = serde_json::from_slice(&output.stdout)?;
        let check = &r["checks"][0];
        assert_eq!(check["status"], status, "{}", check["reason"]);
        if status == "refuted" {
            assert_eq!(check["example"]["differs"], true);
        }
    }
    Ok(())
}

#[test]
fn zero_time_skips_compiling_and_running_the_project() -> anyhow::Result<()> {
    let dir = make_project(1, 1)?;
    let output = Command::new(env!("CARGO_BIN_EXE_circuit"))
        .arg("-C")
        .arg(dir.path())
        .args([
            "verify", "--strict", "--mir", "--native", "--budget", "0", "--json",
        ])
        .output()?;
    assert_eq!(
        output.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let r: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(r["checks"][0]["status"], "open");
    assert_eq!(r["build_ms"], 0);
    assert_eq!(r["native_ms"], 0);
    assert!(!dir.path().join("target").exists());
    Ok(())
}

#[test]
fn projection_never_hides_a_difference_in_a_counter() -> anyhow::Result<()> {
    if !Command::new(circuit::verify::solver())
        .arg("-version")
        .output()
        .is_ok_and(|r| r.status.success())
        && std::env::var_os("CIRCUIT_REQUIRE_Z3").is_none()
    {
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::create_dir(root.join("src"))?;
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname='odometer'\nversion='0.1.0'\nedition='2024'\n[workspace]\n",
    )?;
    let lib = root.join("src/lib.rs");
    let source = r#"
        pub struct Counter { pub ticks:u64, pub occupied:u8 }
        impl Counter {
            pub fn new() -> Self { Self {ticks:0,occupied:0} }
            pub fn push(&mut self) -> bool {
                self.ticks=self.ticks.wrapping_add(1);
                if self.occupied>=2 { return false; }
                self.occupied+=1;
                true
            }
            pub fn release(&mut self) -> bool {
                self.ticks=self.ticks.wrapping_add(1);
                if self.occupied==0 {return false;}
                self.occupied-=1;
                true
            }
        }
    "#;
    fs::write(&lib, source)?;
    assert!(
        Command::new("cargo")
            .args(["generate-lockfile", "--offline"])
            .current_dir(root)
            .status()?
            .success()
    );
    let run = |args: &[&str], exit| -> anyhow::Result<Value> {
        let output = Command::new(env!("CARGO_BIN_EXE_circuit"))
            .current_dir(root)
            .args(args)
            .args(["--overflow", "checked"])
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(exit),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(serde_json::from_slice(&output.stdout)?)
    };
    let push = "Counter::push";
    let release = "Counter::release";
    let rule = run(&["lift", "--mir", "--entry", push, "--entry", release], 0)?;
    fs::write(root.join("circuit.json"), rule.to_string())?;
    let mut actions = vec![
        "explore",
        "--from",
        "Counter::new",
        "--step",
        push,
        "--step",
        release,
    ];
    // The changed branch differs only at an occupancy which new/push/release cannot reach.
    fs::write(
        &lib,
        source.replace("self.occupied>=2", "self.occupied>=2 && self.occupied!=255"),
    )?;
    let all = run(
        &["verify", "--mir", "--strict", "--json", "--entry", push],
        1,
    )?;
    assert_eq!(
        all["checks"][0]["example"]["inputs"]["self.occupied"],
        json!({"u8":255})
    );
    let finite = run(&actions, 0)?;
    let evidence = &finite["check"]["evidence"];
    assert_eq!(evidence["omitted_from_key"], json!(["self.ticks"]));
    assert_eq!(evidence["states"], 3);
    // Neither the return nor the occupancy changes on the fifth call. Only the counter differs.
    fs::write(
        &lib,
        source.replace(
            "if self.occupied>=2",
            "if self.ticks==5 {self.ticks=0;} if self.occupied>=2",
        ),
    )?;
    let reduced = run(&actions, 1)?;
    assert_eq!(
        reduced["check"]["evidence"]["omitted_from_key"],
        json!(["self.occupied"])
    );
    actions.push("--concrete");
    let full = run(&actions, 1)?;
    for report in [&reduced, &full] {
        assert_eq!(report["check"]["evidence"]["path"], json!(vec![push; 5]));
        assert_eq!(
            report["check"]["example"]["inputs"]["self.ticks"],
            json!({"u64":"4"})
        );
    }
    Ok(())
}
