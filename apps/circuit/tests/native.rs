use anyhow::Result;
use circuit::{native, project::Workspace, verify::Inputs};
use circuit_execute::Outcome;
use circuit_mir::{Configuration, compile_with};
use circuit_model::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[test]
fn mir_min_max_require_the_actual_standard_definition() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let root = scratch.path();
    fs::create_dir(root.join("src"))?;
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname='ord-fixture'\nversion='0.1.0'\nedition='2024'\n[workspace]\n",
    )?;
    let source = root.join("src/lib.rs");
    fs::write(
        &source,
        "pub fn fake_std(a:u32,b:u32)->u32 {if a < b {a} else {b}}\npub fn fake_ord(a:u32,b:u32)->u32 {if a > b {a} else {b}}\npub fn real_std(a:u32,b:u32)->u32 {if a < b {a} else {b}}\npub fn real_ord(a:u32,b:u32)->u32 {if a > b {a} else {b}}\n",
    )?;
    assert!(
        Command::new("cargo")
            .current_dir(root)
            .args(["generate-lockfile", "--offline"])
            .status()?
            .success()
    );
    let invoke = |args: &[&str], driver: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_circuit"));
        command.current_dir(root).args(args);
        if !driver {
            command.env_remove("CIRCUIT_RUSTC");
        }
        command.output()
    };
    let lift = invoke(
        &[
            "lift",
            "--entry",
            "fake_std",
            "--entry",
            "fake_ord",
            "--entry",
            "real_std",
            "--entry",
            "real_ord",
            "--out",
            "circuit.json",
        ],
        false,
    )?;
    assert!(
        lift.status.success(),
        "{}",
        String::from_utf8_lossy(&lift.stderr)
    );
    fs::write(
        &source,
        r#"#![no_std]
pub mod std { pub mod cmp { pub fn min<T:Copy>(a:T,_:T)->T {a} } }
trait Ord { fn max(self, other:Self)->Self; }
impl Ord for u32 { fn max(self,_:Self)->Self {self} }
pub fn fake_std(a:u32,b:u32)->u32 {std::cmp::min(a,b)}
pub fn fake_ord(a:u32,b:u32)->u32 {Ord::max(a,b)}
pub fn real_std(a:u32,b:u32)->u32 {::core::cmp::min(a,b)}
pub fn real_ord(a:u32,b:u32)->u32 {<u32 as ::core::cmp::Ord>::max(a,b)}
"#,
    )?;
    for driver in [false, true] {
        if driver && std::env::var_os("CIRCUIT_RUSTC").is_none() {
            continue;
        }
        let output = invoke(&["verify", "--mir", "--json"], driver)?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout)?;
        let status = |name: &str| {
            report["checks"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["node"] == name)
                .unwrap()["status"]
                .clone()
        };
        assert_eq!(status("fake_std"), "open", "{report}");
        assert_eq!(status("fake_ord"), "open", "{report}");
        for name in ["real_std", "real_ord"] {
            assert_eq!(
                status(name),
                if driver { "proved" } else { "open" },
                "{report}"
            );
        }
    }
    Ok(())
}

fn payouts() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/payouts"
    ))
}

#[test]
fn replays_real_payouts_and_uses_native_feedback() -> Result<()> {
    let root = payouts();
    let mut w = Workspace::open(root, "")?;
    let scratch = tempfile::tempdir()?;
    let b = compile_with(
        root,
        "payouts",
        &scratch.path().join("target"),
        &Configuration::default(),
    )?;
    let input = Inputs::from([("amount".into(), Value::U32(5_000_000))]);
    let original = native::check(root, &w, &b, "fees::quote", None, Some(&input))?;
    assert_eq!(original.observations.len(), 1);
    assert_eq!(original.observations[0].differs, Some(false));
    w.view.schema.node_mut("fees::quote").unwrap().bindings[0].op = "gt".into();
    let changed = native::check(root, &w, &b, "fees::quote", None, Some(&input))?;
    assert_eq!(changed.observations[0].differs, Some(true));
    let batch = native::check(root, &w, &b, "run", None, None)?;
    assert_eq!(batch.observations.len(), 2);
    assert_eq!(batch.observations[0].differs, Some(true));
    assert_eq!(batch.observations[1].inputs["remaining"], Value::U32(0));
    assert_eq!(batch.observations[1].differs, Some(false));
    w.view
        .schema
        .node_mut("fees::quote")
        .unwrap()
        .implementation
        .as_mut()
        .unwrap()
        .file = Some("src/limits.rs".into());
    assert!(native::check(root, &w, &b, "fees::quote", None, Some(&input)).is_err());
    Ok(())
}

#[test]
fn external_fact_fingerprint_changes_build_identity() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let build = compile_with(
        payouts(),
        "payouts",
        &scratch.path().join("target"),
        &Configuration::default(),
    )?;
    let mut current_build = build.clone();
    current_build.facts_fingerprint = Some("external revision".into());
    let current = circuit::verify::Compiled::from(&current_build);
    let mut changed = current_build.clone();
    changed.facts_fingerprint = Some("changed revision".into());
    assert_ne!(
        circuit::verify::Compiled::from(&changed).mir_id,
        current.mir_id
    );
    assert!(current.matches(&current_build));
    assert!(!current.matches(&changed));
    let mut legacy_build = current_build.clone();
    legacy_build.facts_fingerprint = None;
    let legacy = circuit::verify::Compiled::from(&legacy_build);
    assert!(legacy.matches(&legacy_build));
    assert!(!legacy.matches(&current_build));
    assert!(!legacy.matches(&changed));
    let mut incomplete = current_build.clone();
    incomplete.facts_complete = false;
    assert!(!current.matches(&incomplete));
    let incomplete_wire = serde_json::to_value(&incomplete)?;
    let decoded_incomplete: circuit_mir::Build = serde_json::from_value(incomplete_wire)?;
    assert!(!decoded_incomplete.facts_complete);
    let mut wire = serde_json::to_value(&current_build)?;
    wire.as_object_mut().unwrap().remove("facts_fingerprint");
    let decoded: circuit_mir::Build = serde_json::from_value(wire)?;
    assert!(decoded.facts_fingerprint.is_none());
    assert!(decoded.facts_complete);
    assert_eq!(
        circuit::verify::Compiled::from(&decoded).mir_id,
        legacy.mir_id
    );
    Ok(())
}

#[test]
fn legacy_native_replay_accepts_pre_fingerprint_reports() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let path = scratch.path().join("legacy-report.json");
    let generated = Command::new(env!("CARGO_BIN_EXE_circuit"))
        .arg("-C")
        .arg(payouts())
        .args(["verify", "--mir", "--strict", "--json", "--report"])
        .arg(&path)
        .env_remove("CIRCUIT_RUSTC")
        .output()?;
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let mut report: circuit::verify::Verification = serde_json::from_slice(&fs::read(&path)?)?;
    let check = report
        .checks
        .iter_mut()
        .find(|check| check.node == "fees::quote")
        .unwrap();
    check.proof.as_mut().unwrap().witness =
        Some(Inputs::from([("amount".into(), Value::U32(5_000_000))]));
    fs::write(&path, serde_json::to_vec(&report)?)?;
    let output = Command::new(env!("CARGO_BIN_EXE_circuit"))
        .arg("-C")
        .arg(payouts())
        .arg("replay")
        .arg("--report")
        .arg(&path)
        .args(["--case", "fees::quote", "--native"])
        .env_remove("CIRCUIT_RUSTC")
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

fn driver_workspace(
    root: &Path,
    encode_mir: bool,
    alpha_member: bool,
) -> Result<(PathBuf, PathBuf)> {
    let alpha = if alpha_member {
        root.join("alpha")
    } else {
        root.parent().expect("workspace parent").join("dependency")
    };
    let beta = root.join("beta");
    fs::create_dir_all(alpha.join("src"))?;
    fs::create_dir_all(beta.join("src"))?;
    let members = if alpha_member {
        "[\"alpha\", \"beta\"]"
    } else {
        "[\"beta\"]"
    };
    fs::write(
        root.join("Cargo.toml"),
        format!("[workspace]\nmembers = {members}\nresolver = \"3\"\n"),
    )?;
    fs::create_dir_all(root.join(".cargo"))?;
    let config = if encode_mir {
        "[build]\nrustflags = [\"-Zalways-encode-mir\"]\n[env]\nRUSTC_BOOTSTRAP = { value = \"1\", force = true }\n"
    } else {
        "[env]\nRUSTC_BOOTSTRAP = { value = \"1\", force = true }\n"
    };
    fs::write(root.join(".cargo/config.toml"), config)?;
    fs::write(
        alpha.join("Cargo.toml"),
        "[package]\nname = \"alpha\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )?;
    let dependency = if alpha_member {
        "../alpha"
    } else {
        "../../dependency"
    };
    fs::write(
        beta.join("Cargo.toml"),
        format!(
            "[package]\nname = \"beta\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\nalpha = {{ path = \"{dependency}\" }}\n"
        ),
    )?;
    fs::write(
        alpha.join("src/lib.rs"),
        "pub fn increment(x: u32) -> u32 { x + 1 }\n",
    )?;
    fs::write(
        beta.join("src/lib.rs"),
        "pub fn increment(x: u32) -> u32 { x + 1 }\npub fn external(x: u32) -> u32 { alpha::increment(x) }\n",
    )?;
    assert!(
        Command::new("cargo")
            .current_dir(root)
            .args(["generate-lockfile", "--offline"])
            .status()?
            .success()
    );
    Ok((alpha, beta))
}

#[test]
fn driver_external_revision_changes_replay_identity() -> Result<()> {
    if std::env::var_os("CIRCUIT_RUSTC").is_none() || std::env::var_os("CIRCUIT_Z3").is_none() {
        return Ok(());
    }
    let scratch = tempfile::tempdir()?;
    let root = scratch.path().join("workspace");
    let (alpha, beta) = driver_workspace(&root, true, true)?;
    let build = compile_with(
        &beta,
        "beta",
        &scratch.path().join("target"),
        &Configuration::default(),
    )?;
    assert!(build.facts_fingerprint.is_some());
    assert!(build.facts_complete);
    let original = circuit::verify::Compiled::from(&build);
    let w = Workspace::open(&beta, "increment")?;
    let mut report = circuit::verify::run(
        &w,
        &circuit::verify::Settings {
            mir: Some(&build),
            ..Default::default()
        },
        &mut Default::default(),
        |_, _| {},
    );
    report.compiled = Some(original.clone());
    let check = report
        .checks
        .iter_mut()
        .find(|check| check.node == "increment")
        .unwrap();
    check.proof.as_mut().unwrap().witness = Some(Inputs::from([("x".into(), Value::U32(1))]));
    let path = scratch.path().join("report.json");
    fs::write(&path, serde_json::to_vec(&report)?)?;
    let mut legacy_build = build.clone();
    legacy_build.facts_fingerprint = None;
    let mut legacy_report = report.clone();
    legacy_report.compiled = Some(circuit::verify::Compiled::from(&legacy_build));
    let legacy_path = scratch.path().join("legacy-report.json");
    fs::write(&legacy_path, serde_json::to_vec(&legacy_report)?)?;
    fs::write(
        alpha.join("src/lib.rs"),
        "pub fn increment(x: u32) -> u32 { x + 2 }\n",
    )?;
    let changed = compile_with(
        &beta,
        "beta",
        &scratch.path().join("target-changed"),
        &Configuration::default(),
    )?;
    assert_ne!(
        original.mir_id,
        circuit::verify::Compiled::from(&changed).mir_id
    );
    assert!(!original.matches(&changed));
    let output = Command::new(env!("CARGO_BIN_EXE_circuit"))
        .arg("-C")
        .arg(&beta)
        .arg("replay")
        .arg("--report")
        .arg(&path)
        .args(["--case", "increment", "--native"])
        .output()?;
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Сборка не совпала с отчётом"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let legacy_output = Command::new(env!("CARGO_BIN_EXE_circuit"))
        .arg("-C")
        .arg(&beta)
        .arg("replay")
        .arg("--report")
        .arg(&legacy_path)
        .args(["--case", "increment", "--native"])
        .output()?;
    assert_eq!(legacy_output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&legacy_output.stderr).contains("Сборка не совпала с отчётом"),
        "{}",
        String::from_utf8_lossy(&legacy_output.stderr)
    );
    Ok(())
}

#[test]
fn driver_dependency_body_changes_without_encoded_mir() -> Result<()> {
    if std::env::var_os("CIRCUIT_RUSTC").is_none() {
        return Ok(());
    }
    let scratch = tempfile::tempdir()?;
    let root = scratch.path().join("workspace");
    let (alpha, beta) = driver_workspace(&root, false, true)?;
    let first = compile_with(
        &beta,
        "beta",
        &scratch.path().join("target-without-mir"),
        &Configuration::default(),
    )?;
    assert!(first.facts_fingerprint.is_some());
    assert!(first.facts_complete);
    let original = circuit::verify::Compiled::from(&first);
    fs::write(
        alpha.join("src/lib.rs"),
        "pub fn increment(x: u32) -> u32 { x + 2 }\n",
    )?;
    let changed = compile_with(
        &beta,
        "beta",
        &scratch.path().join("target-without-mir-changed"),
        &Configuration::default(),
    )?;
    assert!(changed.facts_complete);
    assert_ne!(
        original.mir_id,
        circuit::verify::Compiled::from(&changed).mir_id
    );
    assert!(!original.matches(&changed));
    Ok(())
}

#[test]
fn driver_incomplete_dependency_facts_fail_closed() -> Result<()> {
    if std::env::var_os("CIRCUIT_RUSTC").is_none() {
        return Ok(());
    }
    let scratch = tempfile::tempdir()?;
    let root = scratch.path().join("workspace");
    let (_, beta) = driver_workspace(&root, false, false)?;
    let build = compile_with(
        &beta,
        "beta",
        &scratch.path().join("target-incomplete"),
        &Configuration::default(),
    )?;
    assert!(build.facts_fingerprint.is_some());
    assert!(!build.facts_complete);
    let compiled = circuit::verify::Compiled::from(&build);
    assert!(!compiled.matches(&build));
    Ok(())
}

#[test]
fn same_mir_on_another_target_cannot_resume_or_run_locally() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let b = compile_with(payouts(), "payouts", tmp.path(), &Configuration::default())?;
    let host = circuit::verify::Compiled::from(&b);
    assert!(b.is_host() && !host.target.is_empty());
    let mut other = b;
    other.target = format!("other-{}", host.target);
    assert_ne!(circuit::verify::Compiled::from(&other).mir_id, host.mir_id);
    let w = Workspace::open(payouts(), "")?;
    let err = native::check(payouts(), &w, &other, "run", None, None).unwrap_err();
    assert!(err.to_string().contains(&other.target));
    let report = tmp.path().join("report.json");
    let mut r = circuit::verify::run(
        &w,
        &circuit::verify::Settings {
            mir: Some(&other),
            ..Default::default()
        },
        &mut Default::default(),
        |_, _| {},
    );
    assert_eq!(r.compiled.as_ref().unwrap().target, other.target);
    fs::write(&report, serde_json::to_vec(&r)?)?;
    let resume = || {
        Command::new(env!("CARGO_BIN_EXE_circuit"))
            .arg("-C")
            .arg(payouts())
            .args(["verify", "--mir", "--resume"])
            .arg(&report)
            .output()
    };
    let wrong = resume()?;
    assert_eq!(wrong.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("Цель Cargo"));
    r.compiled = Some(host);
    fs::write(&report, serde_json::to_vec(&r)?)?;
    let same = resume()?;
    assert!(
        same.status.success(),
        "{}",
        String::from_utf8_lossy(&same.stderr)
    );
    Ok(())
}

#[test]
fn native_overflow_depends_on_the_build() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let root = scratch.path().join("project");
    fs::create_dir_all(root.join("src"))?;
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"overflow-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[workspace]\n",
    )?;
    fs::write(
        root.join("src/lib.rs"),
        "pub fn increment(x: u32) -> u32 { x + 1 }\n",
    )?;
    assert!(
        Command::new("cargo")
            .current_dir(&root)
            .args(["generate-lockfile", "--offline"])
            .status()?
            .success()
    );
    let w = Workspace::open(&root, "increment")?;
    let input = Inputs::from([("x".into(), Value::U32(u32::MAX))]);
    for checks in [true, false] {
        let cfg = Configuration {
            overflow_checks: Some(checks),
            ..Default::default()
        };
        let b = compile_with(
            &root,
            "overflow-fixture",
            &scratch.path().join("target"),
            &cfg,
        )?;
        let result = native::check(&root, &w, &b, "increment", None, Some(&input))?;
        let observation = &result.observations[0];
        assert_eq!(observation.differs, Some(!checks));
        if checks {
            assert!(matches!(observation.actual, Outcome::Panic { .. }));
        } else {
            assert!(
                matches!(&observation.actual, Outcome::Returned { values } if values == &[Value::U32(0)])
            );
        }
    }
    Ok(())
}

#[test]
fn mir_uses_the_actual_definition_and_replays_receiver_inputs() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    fs::create_dir(root.join("src"))?;
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname=\"actual-definition\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[workspace]\n",
    )?;
    let file = root.join("src/lib.rs");
    let source = r#"
        pub struct Counter { pub first:u8, pub second:u8 }
        impl Counter {
            pub fn total(&self)->u8 { self.first + self.second }
            pub fn next(x:u8)->u8 { x+1 }
        }
        pub mod m { pub fn f(x:u8)->u8 {x+1} }
        pub fn capped(x:u8,y:u8)->u8 {if x > 255u8-y {0} else {x+y}}
    "#;
    fs::write(&file, source)?;
    assert!(
        Command::new("cargo")
            .current_dir(root)
            .args(["generate-lockfile", "--offline"])
            .status()?
            .success()
    );
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_circuit"))
            .current_dir(root)
            .args(args)
            .output()
    };
    let lift = invoke(&[
        "lift",
        "--entry",
        "Counter::total",
        "--entry",
        "Counter::next",
        "--entry",
        "m::f",
        "--entry",
        "capped",
        "--out",
        "circuit.json",
    ])?;
    assert!(
        lift.status.success(),
        "{}",
        String::from_utf8_lossy(&lift.stderr)
    );
    let path = root.join("circuit.json");
    let mut spec: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    spec["scenarios"] = serde_json::json!([
        {"node":"Counter::total","name":"fields","rows":[{"self.first":{"u8":100},"self.second":{"u8":7}}]},
        {"node":"Counter::next","name":"static","rows":[{"x":{"u8":3}}]},
        {"node":"m::f","name":"module","rows":[{"x":{"u8":2}}]},
        {"node":"capped","name":"checked","rows":[{"x":{"u8":254},"y":{"u8":1}},{"x":{"u8":255},"y":{"u8":1}}]}
    ]);
    fs::write(path, serde_json::to_string(&spec)?)?;
    let check = |args: &[&str]| -> Result<serde_json::Value> {
        let r = invoke(args)?;
        let data = serde_json::from_slice::<serde_json::Value>(&r.stdout)?;
        Ok(data["checks"].clone())
    };
    fs::write(
        &file,
        source.replace(
            "if x > 255u8-y {0} else {x+y}",
            "match x.checked_add(y) {Some(z)=>z,None=>0}",
        ) + "pub fn f(x:u8)->u8 {x+2} pub fn holder(){let _b=Box::new(1u8);}",
    )?;
    let good = check(&["verify", "--mir", "--native", "--json"])?;
    assert_eq!(good.as_array().unwrap().len(), 4);
    for c in good.as_array().unwrap() {
        assert_eq!(c["status"], "proved", "{} {}", c["node"], c["reason"]);
        assert!(
            c["native"]["observations"]
                .as_array()
                .is_some_and(|xs| !xs.is_empty() && xs.iter().all(|s| s["differs"] == false)),
            "{}",
            c["native_error"]
        );
    }
    fs::write(&file, source.replace("first +", "first -"))?;
    let diff = check(&[
        "verify",
        "--mir",
        "--native",
        "--entry",
        "Counter::total",
        "--json",
    ])?;
    assert_eq!(diff[0]["status"], "refuted");
    assert!(
        diff[0]["native"]["observations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["differs"] == true)
    );
    fs::write(
        &file,
        source.replace("pub first:u8, pub second:u8", "pub second:u8, pub first:u8"),
    )?;
    let reordered = check(&["verify", "--mir", "--entry", "Counter::total", "--json"])?;
    assert_eq!(reordered[0]["status"], "open");
    for module in [
        "pub mod m { #[cfg(any())] pub fn f(x:u8)->u8 {x+2} }",
        "#[cfg(any())] pub mod m { pub fn f(x:u8)->u8 {x+2} }",
        "#[cfg(any())] pub mod m;",
    ] {
        fs::write(root.join("src/m.rs"), "pub fn f(x:u8)->u8 {x+2}")?;
        fs::write(
            &file,
            format!(
                "macro_rules! make {{ () => {{ pub fn f(x:u8)->u8 {{x+1}} }}; }} make!(); {module}"
            ),
        )?;
        let conditional = check(&["verify", "--mir", "--entry", "m::f", "--json"])?;
        assert_eq!(conditional[0]["status"], "open", "{module} · {conditional}");
    }
    Ok(())
}

#[test]
fn compiled_workspace_lift_preserves_fields_dependencies_and_drop_boundaries() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::create_dir_all(root.join("display/lib"))?;
    fs::create_dir_all(root.join("other/src"))?;
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nresolver='3'\nmembers=['display','other']\n",
    )?;
    fs::write(
        root.join("other/Cargo.toml"),
        "[package]\nname='other'\nversion='0.1.0'\nedition='2024'\n",
    )?;
    fs::write(root.join("other/src/lib.rs"), "pub fn inc(x:u8)->u8{x+1}")?;
    fs::write(
        root.join("display/Cargo.toml"),
        "[package]\nname='display-kit'\nversion='0.1.0'\nedition='2024'\n[lib]\nname='screen'\npath='lib/base.rs'\n[dependencies]\nother={path='../other'}\n",
    )?;
    fs::write(
        root.join("display/lib/base.rs"),
        "mod frame; pub use frame::{View as Panel, Slot}; pub fn inc(x:u8)->u8 {x+2} pub fn external(x:u8)->u8 {other::inc(x)}",
    )?;
    fs::write(
        root.join("display/lib/frame.rs"),
        r#"
        pub struct View {pub a:u8,pub b:u8,pub c:u8,pub d:u8,pub e:u8,pub f:u8,pub g:u8,pub h:u8,pub i:u8}
        impl View {
            pub const fn new(x:u8)->Self {Self {a:1,b:2,c:3,d:4,e:5,f:6,g:7,h:8,i:x}}
            pub fn total(self)->u8 { self.a.saturating_add(self.i) }
        }
        pub struct Slot {pub x:u8}
        impl Drop for Slot {fn drop(&mut self) { panic!("caller dropped the slot") }}
        impl Slot {
            pub fn read(&self)->u8 { self.x }
            pub fn take(self)->u8 { self.x }
        }
    "#,
    )?;
    assert!(
        Command::new("cargo")
            .args(["generate-lockfile", "--offline"])
            .current_dir(root)
            .status()?
            .success()
    );
    let invoke = |args: &[&str]| -> Result<serde_json::Value> {
        let out = Command::new(env!("CARGO_BIN_EXE_circuit"))
            .args(args)
            .current_dir(root)
            .output()?;
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(serde_json::from_slice(&out.stdout)?)
    };
    let mut spec = invoke(&[
        "lift",
        "--mir",
        "--package",
        "display-kit",
        "--entry",
        "screen::frame::View::new",
        "--entry",
        "frame::View::total",
        "--entry",
        "frame::Slot::read",
        "--entry",
        "frame::Slot::take",
        "--entry",
        "inc",
    ])?;
    let nodes = spec["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 5);
    assert_eq!(nodes[3]["kind"], "opaque", "{:?}", nodes[3]);
    assert_eq!(nodes[0]["outputs"][8]["id"], "result.i");
    let mut full = serde_json::Map::new();
    for ch in 'a'..='i' {
        full.insert(format!("self.{ch}"), serde_json::json!({"u8":200}));
    }
    spec["scenarios"] = serde_json::json!([
        {"name":"ctor","node":"screen::frame::View::new","rows":[{"x":{"u8":42}}]},
        {"name":"sum","node":"screen::frame::View::total","rows":[full]},
        {"name":"borrow","node":"screen::frame::Slot::read","rows":[{"self.x":{"u8":42}}]},
        {"name":"own crate","node":"screen::inc","rows":[{"x":{"u8":4}}]},
    ]);
    let write = |data: &serde_json::Value| fs::write(root.join("circuit.json"), data.to_string());
    write(&spec)?;
    let report = invoke(&[
        "verify",
        "--mir",
        "--native",
        "--package",
        "display-kit",
        "--json",
    ])?;
    for c in report["checks"].as_array().unwrap() {
        let id = c["node"].as_str().unwrap();
        if id.ends_with("::take") {
            assert_eq!(c["status"], "open");
            continue;
        }
        assert_eq!(c["status"], "proved", "{id} {}", c["reason"]);
        let rows = c["native"]["observations"]
            .as_array()
            .unwrap_or_else(|| panic!("{id} {}", c["native_error"]));
        assert!(rows.iter().all(|r| r["differs"] == false), "{id} {rows:?}");
        let observation = rows
            .iter()
            .find(|r| r["actual"]["status"] == "returned")
            .unwrap();
        let values = &observation["actual"]["values"];
        let (i, expected) = match id {
            "screen::frame::View::new" => (8, 42),
            "screen::frame::View::total" => (0, 255),
            "screen::frame::Slot::read" => (0, 42),
            "screen::inc" => (0, 6),
            _ => panic!("{id}"),
        };
        assert_eq!(values[i]["u8"], expected, "{id} {observation}");
    }
    spec["nodes"][0]["outputs"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    write(&spec)?;
    let changed = invoke(&[
        "verify",
        "--mir",
        "--package",
        "display-kit",
        "--json",
        "--entry",
        "screen::frame::View::new",
    ])?;
    assert_eq!(changed["checks"][0]["status"], "open");
    assert!(
        changed["checks"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("полями результата")
    );

    let lib = root.join("display/lib/base.rs");
    let source = "pub struct Pixel {pub x:u8}
        impl Pixel { pub fn new(x:u8)->Self {Self{x}} }
        pub fn size()->u8 {1} pub mod screen {pub fn size()->u8 {2}}";
    fs::write(&lib, source)?;
    let ambiguous = Command::new(env!("CARGO_BIN_EXE_circuit"))
        .args([
            "lift",
            "--mir",
            "--package",
            "display-kit",
            "--entry",
            "screen::size",
        ])
        .current_dir(root)
        .output()?;
    assert!(!ambiguous.status.success());
    assert!(String::from_utf8_lossy(&ambiguous.stderr).contains("Неоднозначный путь"));
    let pixel = invoke(&[
        "lift",
        "--mir",
        "--package",
        "display-kit",
        "--entry",
        "Pixel::new",
    ])?;
    assert_eq!(pixel["nodes"][0]["outputs"][0]["id"], "result.x");
    write(&pixel)?;
    fs::write(&lib, source.replace("->Self {Self{x}}", "->u8 {x}"))?;
    let scalar = invoke(&["verify", "--mir", "--package", "display-kit", "--json"])?;
    assert_eq!(scalar["checks"][0]["status"], "open", "{scalar}");
    assert!(
        scalar["checks"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("полями результата")
    );
    Ok(())
}

#[test]
fn compiled_record_arguments_keep_their_own_names_and_field_order() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    fs::create_dir(root.join("src"))?;
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname='screen'\nversion='0.1.0'\nedition='2024'\n",
    )?;
    let lib = root.join("src/lib.rs");
    let size = root.join("src/size.rs");
    let fields = "pub struct Size {pub width:u8,pub height:u8}";
    fs::write(&size, fields)?;
    let source = r#"
        mod size;
        pub use size::Size;
        mod frame {
            use crate::Size;
            pub struct Frame { pub x:u8, pub y:u8 }
            impl Frame {
                pub fn merge(self, first:Size, cap:u8, last:Size)->Self {
                    Self {x:first.width.saturating_add(cap).saturating_add(last.height), ..self}
                }
            }
        }
        pub use frame::Frame;
    "#;
    fs::write(&lib, source)?;
    assert!(
        Command::new("cargo")
            .args(["generate-lockfile", "--offline"])
            .current_dir(root)
            .status()?
            .success()
    );
    let invoke = |args: &[&str]| -> Result<serde_json::Value> {
        let out = Command::new(env!("CARGO_BIN_EXE_circuit"))
            .args(args)
            .current_dir(root)
            .output()?;
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(serde_json::from_slice(&out.stdout)?)
    };
    let name = "frame::Frame::merge";
    let mut rule = invoke(&["lift", "--mir", "--entry", name])?;
    assert_eq!(rule["nodes"][0]["kind"], "pure", "{rule}");
    let inputs = rule["nodes"][0]["inputs"].as_array().unwrap();
    let row = inputs
        .iter()
        .zip([1, 2, 3, 4, 5, 6, 7])
        .map(|(p, v)| {
            (
                p["id"].as_str().unwrap().to_owned(),
                serde_json::json!({"u8":v}),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    rule["scenarios"] = serde_json::json!([{"name":"mixed","node":name,"rows":[row]}]);
    fs::write(root.join("circuit.json"), rule.to_string())?;
    let report = invoke(&["verify", "--mir", "--native", "--json"])?;
    let c = &report["checks"][0];
    assert_eq!(c["status"], "proved", "{c}");
    let row = &c["native"]["observations"][0];
    assert_eq!(
        row["actual"]["values"],
        serde_json::json!([{"u8":15},{"u8":2}]),
        "{c}"
    );
    assert_eq!(row["differs"], false);
    fs::write(&size, "pub struct Size {pub height:u8,pub width:u8}")?;
    let r = invoke(&["verify", "--mir", "--json"])?;
    assert_eq!(r["checks"][0]["status"], "open", "{r}");
    fs::write(&size, fields)?;
    fs::write(
        &lib,
        source
            .replace("first:Size", "width:u8, _h:u8")
            .replace("first.width", "width"),
    )?;
    let r = invoke(&["verify", "--mir", "--json"])?;
    assert_eq!(r["checks"][0]["status"], "open", "{r}");
    Ok(())
}

#[test]
fn exclusive_borrow_preserves_the_post_state_even_on_unwind() -> Result<()> {
    use serde_json::{Value as Json, json};
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    fs::create_dir(root.join("src"))?;
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname='meter'\nversion='0.1.0'\nedition='2024'\n[workspace]\n",
    )?;
    let source = r#"
        pub mod meter {
            pub struct Counter { pub armed:bool, pub count:u8 }
            impl Counter {
                pub fn new()->Self { Self{armed:true,count:0} }
                pub fn arm(&mut self){self.armed=true;}
                pub fn send(&mut self, amount:u8)->Result<u8,u8>{
                    if !self.armed {return Err(0);}
                    self.armed=false;
                    if amount==0 {return Err(self.count);}
                    self.count+=amount;
                    Ok(self.count)
                }
                pub fn step(&mut self, amount:u8)->u8 {
                    if !self.armed { return 0; }
                    self.armed=false;
                    self.count += amount;
                    self.count
                }
                pub fn clear(&mut self){self.count=0;}
                pub fn take(&mut self, amount:u8)->Option<u8>{
                    self.armed=false;
                    self.count=self.count.checked_sub(amount)?;
                    Some(amount)
                }
            }
        }
    "#;
    let lib = root.join("src/lib.rs");
    fs::write(&lib, source)?;
    assert!(
        Command::new("cargo")
            .args(["generate-lockfile", "--offline"])
            .current_dir(root)
            .status()?
            .success()
    );
    let invoke = |args: &[&str], expected| -> Result<Json> {
        let output = Command::new(env!("CARGO_BIN_EXE_circuit"))
            .current_dir(root)
            .args(args)
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(serde_json::from_slice(&output.stdout)?)
    };
    let step = "meter::Counter::step";
    let clear = "meter::Counter::clear";
    let arm = "meter::Counter::arm";
    let mut spec = invoke(
        &[
            "lift",
            "--mir",
            "--overflow",
            "checked",
            "--entry",
            step,
            "--entry",
            clear,
            "--entry",
            arm,
        ],
        0,
    )?;
    let mut rows = vec![];
    for (armed, count, amount) in [(false, 255, 1), (true, 8, 4), (true, 255, 1)] {
        rows.push(
            json!({"self.armed":{"bool":armed},"self.count":{"u8":count},"amount":{"u8":amount}}),
        );
    }
    spec["scenarios"] = json!([{"name":"step","node":step,"rows":rows},{"name":"clear","node":clear,
        "rows":[{"self.armed":{"bool":true},"self.count":{"u8":7}}]}]);
    let file = root.join("circuit.json");
    fs::write(&file, spec.to_string())?;
    let args = [
        "verify",
        "--mir",
        "--overflow",
        "checked",
        "--native",
        "--strict",
        "--json",
    ];
    let report = invoke(&args, 0)?;
    let checks = report["checks"].as_array().unwrap();
    let find = |name: &str| checks.iter().find(|c| c["node"] == name).unwrap();
    let samples = &find(step)["native"]["observations"];
    for (i, (panic, value, armed, count)) in [
        (false, 0, false, 255),
        (false, 12, false, 12),
        (true, 0, false, 255),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            samples[i]["actual"]["values"],
            json!([{"bool":panic},{"u8":value},{"bool":armed},{"u8":count}])
        );
        assert_eq!(samples[i]["differs"], false);
    }
    assert_eq!(
        find(clear)["native"]["observations"][0]["actual"]["values"],
        json!([{"bool":false},{"bool":true},{"u8":0}])
    );
    // Move the same write past a potentially panicking operation.
    fs::write(
        &lib,
        source.replace("self.armed=false;", "").replace(
            "self.count += amount;",
            "self.count += amount; self.armed=false;",
        ),
    )?;
    let r = invoke(&args, 1)?;
    let c = r["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["node"] == step)
        .unwrap();
    assert_eq!(c["status"], "refuted", "{c}");
    let diff = c["native"]["observations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["differs"] == true)
        .unwrap();
    assert_eq!(diff["expected"]["values"][0], json!({"bool":true}));
    assert_eq!(diff["actual"]["values"][0], json!({"bool":true}));
    assert_ne!(diff["expected"]["values"][2], diff["actual"]["values"][2]);
    let action = r#"meter::Counter::step={"amount":128}"#;
    let mut explore = vec![
        "explore",
        "--overflow",
        "checked",
        "--from",
        "meter::Counter::new",
        "--step",
        action,
    ];
    let r = invoke(&explore, 0)?;
    assert_eq!(r["check"]["evidence"]["states"], 2);
    explore.extend(["--step", arm]);
    let r = invoke(&explore, 1)?;
    assert_eq!(r["check"]["evidence"]["path"], json!([action, arm, action]));
    assert_eq!(
        r["check"]["example"]["inputs"]["self.count"],
        json!({"u8":128})
    );
    explore.extend([
        "--step",
        r#"meter::Counter::step={"amount":128,"self.count":0}"#,
    ]);
    assert_eq!(invoke(&explore, 3)?["check"]["status"], "open");
    fs::write(&lib, source)?;
    spec["nodes"][0]["outputs"]
        .as_array_mut()
        .unwrap()
        .swap(2, 3);
    fs::write(&file, spec.to_string())?;
    let bad = invoke(
        &["verify", "--mir", "--entry", step, "--strict", "--json"],
        3,
    )?;
    assert_eq!(bad["checks"][0]["status"], "open");

    let send = "meter::Counter::send";
    let mut choice = invoke(
        &["lift", "--mir", "--overflow", "checked", "--entry", send],
        0,
    )?;
    choice["nodes"][0]["observe"] = json!({"reply":{"op":"tuple","args":["panicked","variant.is_ok","variant.ok","variant.err"]}});
    choice["scenarios"] = json!([{"name":"send","node":send,"rows":[
        {"self.armed":{"bool":true},"self.count":{"u8":7},"amount":{"u8":0}},
        {"self.armed":{"bool":true},"self.count":{"u8":0},"amount":{"u8":1}},
        {"self.armed":{"bool":false},"self.count":{"u8":0},"amount":{"u8":0}},
        {"self.armed":{"bool":true},"self.count":{"u8":255},"amount":{"u8":1}}
    ]}]);
    fs::write(&file, choice.to_string())?;
    let good = invoke(&args, 0)?;
    let rows = &good["checks"][0]["native"]["observations"];
    for (i, (panic, ok, value, error, count)) in [
        (false, false, 0, 7, 7),
        (false, true, 1, 0, 1),
        (false, false, 0, 0, 0),
        (true, false, 0, 0, 255),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            rows[i]["actual"]["values"],
            json!([{"bool":panic},{"bool":ok},{"u8":value},{"u8":error},{"bool":false},{"u8":count}])
        );
    }
    fs::write(
        &lib,
        source.replace(
            "self.armed=false;\n                    if amount==0 {return Err(self.count);}",
            "if amount==0 {return Err(self.count);} self.armed=false;",
        ),
    )?;
    let example = |r: &Json, index: usize| {
        r["checks"][0]["native"]["observations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["inputs"] == choice["scenarios"][0]["rows"][index])
            .unwrap()
            .clone()
    };
    let r = invoke(&args, 1)?;
    assert_eq!(r["checks"][0]["observables"][0]["status"], "proved");
    let observed = example(&r, 0);
    assert_eq!(observed["differs"], true);
    assert_eq!(observed["actual"]["values"][4], json!({"bool":true}));
    assert_eq!(observed["actual"]["values"][3], json!({"u8":7}));
    fs::write(&lib, source.replace("return Err(0);", "return Ok(0);"))?;
    let r = invoke(&args, 1)?;
    assert_eq!(r["checks"][0]["observables"][0]["status"], "refuted");
    let observed = example(&r, 2);
    assert_eq!(observed["differs"], true);
    assert_eq!(observed["actual"]["values"][1], json!({"bool":true}));
    assert_eq!(observed["expected"]["values"][1], json!({"bool":false}));

    fs::write(&lib, source)?;
    let take = "meter::Counter::take";
    let mut spec = invoke(&["lift", "--mir", "--entry", take], 0)?;
    spec["scenarios"] = json!([{"node":take,"name":"take","rows":[
        {"self.armed":{"bool":true},"self.count":{"u8":2},"amount":{"u8":3}},
        {"self.armed":{"bool":true},"self.count":{"u8":2},"amount":{"u8":0}}
    ]}]);
    fs::write(&file, spec.to_string())?;
    let mut optimized = args.to_vec();
    optimized.push("--release");
    for profile in [&args[..], &optimized[..]] {
        let report = invoke(profile, 0)?;
        let obs = &report["checks"][0]["native"]["observations"];
        assert_eq!(
            obs[0]["actual"]["values"],
            json!([{"bool":false},{"bool":false},{"u8":0},{"bool":false},{"u8":2}])
        );
        assert_eq!(
            obs[1]["actual"]["values"],
            json!([{"bool":false},{"bool":true},{"u8":0},{"bool":false},{"u8":2}])
        );
    }
    fs::write(
        &lib,
        source.replace(
            "self.armed=false;\n                    self.count=self.count.checked_sub(amount)?;",
            "self.count=self.count.checked_sub(amount)?; self.armed=false;",
        ),
    )?;
    let report = invoke(&optimized, 1)?;
    let obs = report["checks"][0]["native"]["observations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["inputs"] == spec["scenarios"][0]["rows"][0])
        .unwrap();
    assert_eq!(obs["differs"], true);
    assert_eq!(
        obs["actual"]["values"],
        json!([{"bool":false},{"bool":false},{"u8":0},{"bool":true},{"u8":2}])
    );
    Ok(())
}
