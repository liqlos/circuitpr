use circuit_mir::parse;

#[test]
fn quote_and_local_calls() {
    for (mir, entry, count) in [
        (include_str!("fixtures/quote.mir"), "quote", 1),
        (include_str!("fixtures/calls.mir"), "caller", 2),
    ] {
        let result = parse(mir, entry);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(result.schema.unwrap().nodes.len(), count);
    }
}

#[test]
fn ord_spellings_without_compiler_identity_are_not_proofs() {
    for entry in ["minimum", "free_minimum", "free_maximum"] {
        let result = parse(include_str!("fixtures/calls.mir"), entry);
        assert!(result.schema.is_none());
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.message.contains("compiler identity for Ord"))
        );
    }
}

#[test]
fn free_ord_call_rejects_inconsistent_operands() {
    let mir = "fn bad(_1: u32) -> u32 {\n    let mut _0: u32;\n    bb0: {\n        _0 = std::cmp::min::<u32>(copy _1, const 3_i32) -> [return: bb1, unwind continue];\n    }\n    bb1: {\n        return;\n    }\n}\n";
    let result = parse(mir, "bad");
    assert!(result.schema.is_none());
    assert!(result.diagnostics.iter().any(|diagnostic| {
        diagnostic
            .message
            .contains("inconsistent or unsupported Ord call")
    }));
}

#[test]
fn missing_reachable_source_mapping_fails_closed() {
    let sources = std::collections::BTreeMap::from([(
        "caller".into(),
        "pub fn caller(_1: u32) -> (u32, u32) { (0, 0) }".into(),
    )]);
    let result =
        circuit_mir::parse_with_sources(include_str!("fixtures/calls.mir"), "caller", &sources);
    assert!(result.schema.is_none());
    assert!(result.diagnostics.iter().any(|diagnostic| {
        diagnostic
            .message
            .contains("missing source mapping for helper")
    }));
}

#[test]
fn external_fact_fingerprint_is_deterministic_and_sensitive() {
    let external = serde_json::json!({
        "external": "other::inc",
        "def": "other::inc",
        "body": "x + 1",
        "calls": [],
        "effects": []
    });
    let local = serde_json::json!({
        "name": "increment",
        "def": "increment",
        "body": "other::inc(x)",
        "calls": [],
        "effects": null
    });
    let facts = vec![external.clone(), local.clone()];
    let forward = circuit_mir::fingerprint_facts(&facts).unwrap();
    let mut reversed = facts.clone();
    reversed.reverse();
    assert_eq!(forward, circuit_mir::fingerprint_facts(&reversed).unwrap());
    let mut changed = facts;
    changed[0]["body"] = serde_json::json!("x + 2");
    assert_ne!(forward, circuit_mir::fingerprint_facts(&changed).unwrap());
}

#[test]
fn unsupported_and_cycles_are_not_proofs() {
    let mir = "fn bad(_1: u32) -> u32 {\n    bb0: {\n        _0 = opaque(copy _1) -> [return: bb1, unwind continue];\n    }\n    bb1: {\n        return;\n    }\n}\n";
    let result = parse(mir, "bad");
    assert!(result.schema.is_none());
    assert!(result.diagnostics[0].message.contains("opaque"));
    let looped = "fn f(_1: u32) -> u32 {\n    bb0: {\n        goto -> bb0;\n    }\n}\n";
    assert!(parse(looped, "f").schema.is_none());
}

#[test]
fn locates_utf8_and_rejects_ambiguity() {
    let src = "// сумма\nmod a { pub fn quote() {} }\nmod b { pub fn quote() {} }";
    assert!(circuit_mir::locate(src, "lib.rs", "quote").is_err());
    let span = circuit_mir::locate(src, "lib.rs", "a::quote")
        .unwrap()
        .unwrap();
    assert_eq!(&src[span.start..span.end], "quote");
    assert_eq!(span.line, 2);
}

#[test]
fn explicit_cargo_build_uses_separate_target() {
    use std::{fs, process::Command};
    let root = std::env::temp_dir().join(format!("circuit-mir-build-test-{}", std::process::id()));
    fs::create_dir_all(root.join("project/src")).unwrap();
    fs::write(
        root.join("project/Cargo.toml"),
        "[package]\nname='mir-fixture'\nversion='0.1.0'\nedition='2024'\n",
    )
    .unwrap();
    fs::write(
        root.join("project/src/lib.rs"),
        "pub fn quote(x:u32)->u32 { if x<3 {x} else {3} }",
    )
    .unwrap();
    let status = Command::new("cargo")
        .current_dir(root.join("project"))
        .args(["generate-lockfile", "--offline"])
        .status()
        .unwrap();
    assert!(status.success());
    let build =
        circuit_mir::compile(&root.join("project"), "mir-fixture", &root.join("target")).unwrap();
    assert!(circuit_mir::parse(&build.mir, "quote").schema.is_some());
    assert!(!root.join("project/target").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn real_payouts_module_calls_and_tuple() {
    use std::{collections::BTreeMap, path::Path};
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/payouts");
    let target =
        std::env::temp_dir().join(format!("circuit-mir-payout-test-{}", std::process::id()));
    let build = circuit_mir::compile(&project, "payouts", &target).unwrap();
    let sources = BTreeMap::from([
        (
            "run".into(),
            include_str!("../../../examples/payouts/src/lib.rs").into(),
        ),
        (
            "fees::quote".into(),
            include_str!("../../../examples/payouts/src/fees.rs").into(),
        ),
        (
            "limits::allows".into(),
            include_str!("../../../examples/payouts/src/limits.rs").into(),
        ),
        (
            "partner::adjust".into(),
            include_str!("../../../examples/payouts/src/partner.rs").into(),
        ),
    ]);
    for entry in ["run", "fees::quote", "limits::allows", "partner::adjust"] {
        let extracted = circuit_mir::parse_with_sources(&build.mir, entry, &sources);
        assert!(
            extracted.diagnostics.is_empty(),
            "{entry}: {:?}",
            extracted.diagnostics
        );
        let schema = extracted.schema.unwrap();
        assert_eq!(schema.entry, entry);
        if entry == "run" {
            let mut ids = schema
                .nodes
                .iter()
                .map(|n| n.id.as_str())
                .collect::<Vec<_>>();
            ids.sort();
            assert_eq!(
                ids,
                ["fees::quote", "limits::allows", "partner::adjust", "run"]
            );
            let calls = schema.entry_node().unwrap().callees();
            assert!(calls.contains(&"fees::quote"));
            assert!(calls.contains(&"limits::allows"));
            assert!(calls.contains(&"partner::adjust"));
            use circuit_execute::{Options, Outcome, execute};
            use circuit_model::Value;
            let mut x = 0x12345678u32;
            let mut cases = vec![
                (0, 0),
                (1, 1),
                (14999, 0),
                (15000, 0),
                (5000000, 4990000),
                (5000001, 4990001),
                (u32::MAX, u32::MAX),
            ];
            for _ in 0..1000 {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                let amount = x;
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                cases.push((amount, x));
            }
            for (amount, remaining) in cases {
                let (fee, sent, accepted, left) = payouts::run(amount, remaining);
                let inputs = BTreeMap::from([
                    ("arg0".into(), Value::U32(amount)),
                    ("arg1".into(), Value::U32(remaining)),
                ]);
                let result = execute(&schema, "run", &inputs, &Options::default());
                let expected = Value::Tuple(vec![
                    Value::U32(fee),
                    Value::U32(sent),
                    Value::Bool(accepted),
                    Value::U32(left),
                ]);
                assert!(
                    matches!(result.outcome,Outcome::Returned{ref values} if values==&vec![expected.clone()]),
                    "{amount} {remaining}: {:?}",
                    result.outcome
                );
            }
        }
    }
    std::fs::remove_dir_all(target).unwrap();
}

#[test]
fn qualified_names_require_explicit_unambiguous_sources() {
    use std::collections::BTreeMap;
    let mir = include_str!("fixtures/quote.mir");
    let source = "pub fn quote(x: u32) -> u32 { x }";
    let sources = BTreeMap::from([
        ("a::quote".into(), source.into()),
        ("b::quote".into(), source.into()),
    ]);
    let result = circuit_mir::parse_with_sources(mir, "a::quote", &sources);
    assert!(result.schema.is_none());
    assert!(result.diagnostics[0].message.contains("ambiguous"));
    let result = circuit_mir::parse_with_sources(mir, "wrong::quote", &BTreeMap::new());
    assert!(result.schema.is_none());
    assert!(result.diagnostics[0].message.contains("missing"));
}

#[test]
fn build_selects_workspace_package_and_custom_library_path() {
    use std::{
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("circuit-mir-metadata-{nonce}"));
    let project = root.join("workspace");
    fs::create_dir_all(project.join("alpha/src")).unwrap();
    fs::create_dir_all(project.join("beta/custom")).unwrap();
    fs::write(
        project.join("Cargo.toml"),
        "[workspace]\nmembers=['alpha','beta']\nresolver='3'\n",
    )
    .unwrap();
    fs::write(
        project.join("alpha/Cargo.toml"),
        "[package]\nname='alpha-package'\nversion='0.1.0'\nedition='2024'\n",
    )
    .unwrap();
    fs::write(project.join("alpha/src/lib.rs"), "pub fn f(x:u32)->u32 {x}").unwrap();
    fs::write(project.join("beta/Cargo.toml"),"[package]\nname='beta-package'\nversion='0.1.0'\nedition='2024'\n[lib]\nname='custom_library'\npath='custom/entry.rs'\n").unwrap();
    let source = project.join("beta/custom/entry.rs");
    fs::write(&source, "pub fn f(x:u32)->u32 {x}").unwrap();
    assert!(
        Command::new("cargo")
            .current_dir(&project)
            .args(["generate-lockfile", "--offline"])
            .status()
            .unwrap()
            .success()
    );
    let target = root.join("target");
    let alpha = circuit_mir::compile(&project, "alpha-package", &target).unwrap();
    let beta = circuit_mir::compile(&project, "beta-package", &target).unwrap();
    assert_eq!(alpha.lib_file, "alpha/src/lib.rs");
    assert_eq!(alpha.target_name, "alpha_package");
    assert_eq!(beta.lib_file, "beta/custom/entry.rs");
    assert_eq!(beta.target_name, "custom_library");
    assert_ne!(alpha.package_id, beta.package_id);
    fs::write(
        &source,
        "pub fn f(x:u32)->u32 { if x < 3 { x } else { 3 } }",
    )
    .unwrap();
    let changed = circuit_mir::compile(&project, "beta-package", &target).unwrap();
    assert_ne!(beta.mir, changed.mir);
    fs::write(&source, "this is invalid Rust").unwrap();
    assert!(circuit_mir::compile(&project, "beta-package", &target).is_err());
    assert!(circuit_mir::compile(&project, "missing", &target).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn configuration_matches_mir_and_linked_library() {
    use circuit_mir::{Configuration, compile_with};
    use std::{
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("circuit-mir-config-{nonce}"));
    let project = root.join("project");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(project.join("Cargo.toml"),"[package]\nname='overflow-fixture'\nversion='0.1.0'\nedition='2024'\n[features]\ndefault=['bonus']\nbonus=[]\n").unwrap();
    fs::write(
        project.join("src/lib.rs"),
        r#"
pub fn increment(x:u32)->u32 { x + 1 }
#[cfg(feature="bonus")] pub fn feature_value()->u32 { 42 }
#[cfg(not(feature="bonus"))] pub fn feature_value()->u32 { 7 }
"#,
    )
    .unwrap();
    assert!(
        Command::new("cargo")
            .current_dir(&project)
            .args(["generate-lockfile", "--offline"])
            .status()
            .unwrap()
            .success()
    );
    let target = root.join("target");
    for (release, checks, bonus, expected) in [
        (false, Some(true), true, "true 42"),
        (false, Some(false), false, "false 7"),
        (true, None, true, "false 42"),
        (true, Some(true), false, "true 7"),
    ] {
        let config = Configuration {
            release,
            overflow_checks: checks,
            features: if bonus { vec!["bonus".into()] } else { vec![] },
            no_default_features: true,
        };
        let build = compile_with(&project, "overflow-fixture", &target, &config).unwrap();
        assert_eq!(build.config, config);
        let checked = checks.unwrap_or(!release);
        assert_eq!(build.mir.contains("AddWithOverflow"), checked);
        let rlib = build.rlib.as_ref().unwrap();
        let main = root.join("witness.rs");
        fs::write(&main,r#"fn main() {
            let result=std::panic::catch_unwind(||subject::increment(std::hint::black_box(u32::MAX)));
            print!("{} {}",result.is_err(),subject::feature_value());
        }"#).unwrap();
        let exe = root.join("witness");
        let deps = target.join(if release {
            "release/deps"
        } else {
            "debug/deps"
        });
        let status = Command::new("rustc")
            .arg(&main)
            .arg("--edition=2024")
            .arg("--extern")
            .arg(format!("subject={}", rlib.display()))
            .arg("-L")
            .arg(format!("dependency={}", deps.display()))
            .arg("-o")
            .arg(&exe)
            .status()
            .unwrap();
        assert!(status.success());
        let output = Command::new(&exe).output().unwrap();
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn optimized_payouts_and_qualified_same_named_functions() {
    use circuit_execute::{Options, Outcome, execute};
    use circuit_mir::{Configuration, compile_with, parse_with_sources};
    use circuit_model::Value;
    use std::{
        collections::BTreeMap,
        fs,
        path::Path,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("circuit-mir-optimized-{nonce}"));
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/payouts");
    let config = Configuration {
        release: true,
        overflow_checks: Some(true),
        ..Configuration::default()
    };
    let build = compile_with(&project, "payouts", &root.join("target"), &config).unwrap();
    let sources = BTreeMap::from([
        (
            "run".into(),
            include_str!("../../../examples/payouts/src/lib.rs").into(),
        ),
        (
            "fees::quote".into(),
            include_str!("../../../examples/payouts/src/fees.rs").into(),
        ),
        (
            "limits::allows".into(),
            include_str!("../../../examples/payouts/src/limits.rs").into(),
        ),
        (
            "partner::adjust".into(),
            include_str!("../../../examples/payouts/src/partner.rs").into(),
        ),
    ]);
    let extracted = parse_with_sources(&build.mir, "run", &sources);
    assert!(extracted.schema.is_some(), "{:?}", extracted.diagnostics);
    let schema = extracted.schema.unwrap();
    for (amount, remaining) in [
        (0, 0),
        (14999, 0),
        (15000, 1),
        (4999999, 4984999),
        (5000000, 4990000),
        (5000001, 4989999),
        (u32::MAX, u32::MAX),
    ] {
        let (fee, sent, accepted, left) = payouts::run(amount, remaining);
        let inputs = BTreeMap::from([
            ("arg0".into(), Value::U32(amount)),
            ("arg1".into(), Value::U32(remaining)),
        ]);
        let result = execute(&schema, "run", &inputs, &Options::default());
        let expected = Value::Tuple(vec![
            Value::U32(fee),
            Value::U32(sent),
            Value::Bool(accepted),
            Value::U32(left),
        ]);
        assert!(
            matches!(result.outcome,Outcome::Returned{ref values} if values==&vec![expected]),
            "{amount} {remaining}: {:?}",
            result.outcome
        );
    }
    fs::create_dir_all(&root).unwrap();
    let source = "pub mod a { pub fn f(x:u32)->u32 {x+1} }\npub mod b { pub fn f(x:u32)->u32 {x+2} }\npub fn run(x:u32)->u32 {a::f(x)+b::f(x)}";
    let src = root.join("lib.rs");
    fs::write(&src, source).unwrap();
    let mir = root.join("lib.mir");
    assert!(
        Command::new("rustc")
            .args(["--crate-type", "lib", "-C", "overflow-checks=yes", "--emit"])
            .arg(format!("mir={}", mir.display()))
            .arg(&src)
            .status()
            .unwrap()
            .success()
    );
    let text = fs::read_to_string(mir).unwrap();
    let sources = BTreeMap::from([
        ("run".into(), source.into()),
        ("a::f".into(), source.into()),
        ("b::f".into(), source.into()),
    ]);
    for (name, expected) in [("a::f", 11), ("b::f", 12), ("run", 23)] {
        let extracted = parse_with_sources(&text, name, &sources);
        assert!(
            extracted.schema.is_some(),
            "{name}: {:?}",
            extracted.diagnostics
        );
        let result = execute(
            &extracted.schema.unwrap(),
            name,
            &BTreeMap::from([("arg0".into(), Value::U32(10))]),
            &Options::default(),
        );
        assert!(
            matches!(result.outcome,Outcome::Returned{ref values} if values==&vec![Value::U32(expected)]),
            "{name}: {:?}",
            result.outcome
        );
    }
    let wrong = BTreeMap::from([("c::f".into(), source.into())]);
    assert!(parse_with_sources(&text, "c::f", &wrong).schema.is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn target_pointer_types_are_normalized() {
    use std::{
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("circuit-mir-target-{nonce}"));
    let project = root.join("project");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("Cargo.toml"),
        "[package]\nname=\"pointer-test\"\nversion=\"0.1.0\"\nedition=\"2024\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/lib.rs"),
        "pub fn increment(x: usize) -> usize { x + 1 }\npub fn usize_helper(x: usize) -> usize { x + 1 }\npub fn usize(usize: usize) -> usize { usize + 1 }\npub fn option_helper(x: usize) -> Option<usize> { Some(x) }\n",
    )
    .unwrap();
    let status = Command::new("cargo")
        .current_dir(&project)
        .args(["generate-lockfile", "--offline"])
        .status()
        .unwrap();
    assert!(status.success());
    let build = circuit_mir::compile(&project, "pointer-test", &root.join("target")).unwrap();
    let extracted = circuit_mir::Index::new_for_target(&build.mir, &build.target, None)
        .unwrap()
        .for_binding("increment", None);
    assert!(extracted.schema.is_some(), "{:?}", extracted.diagnostics);
    let schema = extracted.schema.unwrap();
    let entry = schema.entry_node().unwrap();
    let cfg = Command::new("rustc")
        .args(["--print", "cfg", "--target", &build.target])
        .output()
        .unwrap();
    assert!(cfg.status.success());
    let cfg = String::from_utf8(cfg.stdout).unwrap();
    let width = cfg
        .lines()
        .find_map(|line| {
            line.strip_prefix("target_pointer_width=\"")?
                .strip_suffix('"')?
                .parse::<u32>()
                .ok()
        })
        .unwrap();
    let expected = if width == 32 { "u32" } else { "u64" };
    assert_eq!(entry.inputs[0].ty, expected);
    assert_eq!(entry.outputs[0].ty, expected);
    let narrow = circuit_mir::Index::new_for_target(&build.mir, "i686-unknown-linux-gnu", None)
        .unwrap()
        .for_binding("increment", None);
    let narrow_schema = narrow.schema.unwrap();
    assert_eq!(narrow_schema.entry_node().unwrap().inputs[0].ty, "u32");
    assert_eq!(narrow_schema.entry_node().unwrap().outputs[0].ty, "u32");
    for (input, expected) in [
        (0, Some(1)),
        (u32::MAX - 1, Some(u32::MAX)),
        (u32::MAX, None),
    ] {
        let result = circuit_execute::execute(
            &narrow_schema,
            "increment",
            &std::collections::BTreeMap::from([("arg0".into(), circuit_model::Value::U32(input))]),
            &Default::default(),
        );
        if let Some(expected) = expected {
            assert!(
                matches!(result.outcome, circuit_execute::Outcome::Returned { ref values } if values == &vec![circuit_model::Value::U32(expected)]),
                "{input}: {:?}",
                result.outcome
            );
        } else {
            assert!(matches!(
                result.outcome,
                circuit_execute::Outcome::Panic { .. }
            ));
        }
    }
    for name in ["usize_helper", "usize", "option_helper"] {
        let extracted = circuit_mir::Index::new_for_target(&build.mir, &build.target, None)
            .unwrap()
            .for_binding(name, None);
        assert!(
            extracted.schema.is_some(),
            "{name}: {:?}",
            extracted.diagnostics
        );
        assert_eq!(extracted.schema.unwrap().entry, name);
    }
    let unicode = format!("// │\n{}", build.mir);
    assert!(circuit_mir::Index::new_for_target(&unicode, &build.target, None).is_ok());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn primitive_scalar_methods_match_native_and_do_not_capture_local_names() {
    use circuit_execute::{Options, Outcome, execute};
    use circuit_mir::parse_with_sources;
    use circuit_model::Value;
    use std::{
        collections::BTreeMap,
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("circuit-mir-methods-{nonce}"));
    fs::create_dir_all(&root).unwrap();
    let source = r#"
pub fn sub(x:u32)->u32 { x.saturating_sub(10) }
pub fn add(x:u32,y:u32)->u32 { x.saturating_add(y) }
pub fn wrap(x:u32,y:u32)->u32 { x.wrapping_add(y).wrapping_sub(3).wrapping_mul(2) }
pub fn mul(x:u32,y:u32)->u32 { x.saturating_mul(y) }
pub fn local(x:u32)->u32 { saturating_sub(x,10) }
pub fn saturating_sub(x:u32,y:u32)->u32 { x ^ y }
"#;
    let src = root.join("lib.rs");
    fs::write(&src, source).unwrap();
    let sources: BTreeMap<String, String> =
        ["sub", "add", "wrap", "mul", "local", "saturating_sub"]
            .into_iter()
            .map(|name| (name.into(), source.into()))
            .collect();
    for level in ["0", "3"] {
        let mir = root.join(format!("lib-{level}.mir"));
        assert!(
            Command::new("rustc")
                .args([
                    "--crate-type",
                    "lib",
                    "-C",
                    &format!("opt-level={level}"),
                    "--emit"
                ])
                .arg(format!("mir={}", mir.display()))
                .arg(&src)
                .status()
                .unwrap()
                .success()
        );
        let text = fs::read_to_string(mir).unwrap();
        let cases = ["sub", "add", "wrap", "local", "mul"];
        for name in cases {
            let extracted = parse_with_sources(&text, name, &sources);
            assert!(
                extracted.schema.is_some(),
                "{level} {name}: {:?}",
                extracted.diagnostics
            );
            let schema = extracted.schema.unwrap();
            for (x, y) in [
                (0u32, 0u32),
                (1, 3),
                (10, 10),
                (u32::MAX, 2),
                (u32::MAX, u32::MAX),
            ] {
                let mut inputs = BTreeMap::from([("arg0".into(), Value::U32(x))]);
                if matches!(name, "add" | "wrap" | "mul") {
                    inputs.insert("arg1".into(), Value::U32(y));
                }
                let expected = match name {
                    "sub" => x.saturating_sub(10),
                    "add" => x.saturating_add(y),
                    "wrap" => x.wrapping_add(y).wrapping_sub(3).wrapping_mul(2),
                    "mul" => x.saturating_mul(y),
                    "local" => x ^ 10,
                    _ => unreachable!(),
                };
                let result = execute(&schema, name, &inputs, &Options::default());
                assert!(
                    matches!(result.outcome,Outcome::Returned{ref values} if values==&vec![Value::U32(expected)]),
                    "{level} {name} {x} {y}: {:?}",
                    result.outcome
                );
            }
        }
        if level == "0" {
            let invalid = text.replace(
                "core::num::<impl u32>::saturating_sub",
                "core::num::<impl i32>::saturating_sub",
            );
            let result = parse_with_sources(&invalid, "sub", &sources);
            assert!(result.schema.is_none());
            assert!(
                result.diagnostics[0]
                    .message
                    .contains("scalar method types")
            );
            let opaque = text.replace(
                "core::num::<impl u32>::saturating_sub",
                "other::num::<impl u32>::saturating_sub",
            );
            assert!(
                parse_with_sources(&opaque, "sub", &sources)
                    .schema
                    .is_none()
            );
        }
    }
    fs::remove_dir_all(root).unwrap();
}
