use circuit_execute::{Options, Outcome, execute};
use circuit_mir::{parse, parse_with_budget};
use circuit_model::Value;
use std::{
    collections::BTreeMap,
    fs,
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[test]
fn long_acyclic_control_flow_and_shared_values_are_not_capped() {
    let mut mir = String::from("fn chain(_1: u32) -> u32 {\n    let mut _0: u32;\n");
    for i in 0..6000 {
        mir.push_str(&format!(
            "    bb{i}: {{\n        goto -> bb{};\n    }}\n",
            i + 1
        ));
    }
    mir.push_str("    bb6000: {\n        _0 = copy _1;\n        return;\n    }\n}\n");
    let result = parse(&mir, "chain");
    assert!(result.schema.is_some(), "{:?}", result.diagnostics);

    let mut mir = String::from("fn double(_1: u32) -> u32 {\n    let mut _0: u32;\n");
    for i in 2..=5000 {
        mir.push_str(&format!("    let mut _{i}: u32;\n"));
    }
    mir.push_str("    bb0: {\n");
    for i in 2..=5000 {
        mir.push_str(&format!(
            "        _{i} = Add(copy _{}, copy _{});\n",
            i - 1,
            i - 1
        ));
    }
    mir.push_str("        _0 = copy _5000;\n        return;\n    }\n}\n");
    let result = parse(&mir, "double");
    let schema = result
        .schema
        .unwrap_or_else(|| panic!("{:?}", result.diagnostics));
    assert!(schema.nodes[0].bindings.len() < 5002);
    let result = execute(
        &schema,
        "double",
        &BTreeMap::from([("arg0".into(), Value::U32(1))]),
        &Options::default(),
    );
    assert!(
        matches!(result.outcome, Outcome::Returned { values } if values == vec![Value::U32(0)])
    );
}

#[test]
fn shared_branch_suffix_is_processed_once_and_zero_budget_is_open() {
    let dir = std::env::temp_dir().join(format!(
        "circuit-mir-diamonds-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("lib.rs");
    let mir = dir.join("lib.mir");
    let mut source = String::from("pub fn diamond(flag: bool, x: u32) -> u32 { let mut v=x;\n");
    for _ in 0..40 {
        source.push_str("v = if flag { v.wrapping_add(1) } else { v.wrapping_sub(1) };\n");
    }
    source.push_str("v }\n");
    fs::write(&src, source).unwrap();
    assert!(
        Command::new("rustc")
            .args(["--crate-type", "lib", "--edition=2024", "--emit"])
            .arg(format!("mir={}", mir.display()))
            .arg(&src)
            .status()
            .unwrap()
            .success()
    );
    let text = fs::read_to_string(&mir).unwrap();
    let zero = parse_with_budget(&text, "diamond", Some(Duration::ZERO));
    assert!(zero.schema.is_none());
    assert!(zero.diagnostics[0].message.contains("wall-time"));
    let extracted = parse_with_budget(&text, "diamond", Some(Duration::from_secs(5)));
    let schema = extracted
        .schema
        .unwrap_or_else(|| panic!("{:?}", extracted.diagnostics));
    assert!(schema.nodes[0].bindings.len() < 2000);
    for flag in [false, true] {
        let inputs = BTreeMap::from([
            ("arg0".into(), Value::Bool(flag)),
            ("arg1".into(), Value::U32(100)),
        ]);
        let result = execute(&schema, "diamond", &inputs, &Options::default());
        assert!(
            matches!(result.outcome, Outcome::Returned { values } if values == vec![Value::U32(if flag {140} else {60})])
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn joined_paths_preserve_overflow_and_early_returns() {
    fn reference(flag: bool, x: u32) -> u32 {
        let y = if flag { x + 1 } else { x - 1 };
        if y == 7 {
            return 42;
        }
        if flag {
            y.wrapping_add(3)
        } else {
            y.wrapping_sub(3)
        }
    }
    let dir = std::env::temp_dir().join(format!(
        "circuit-mir-join-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("lib.rs");
    let mir = dir.join("lib.mir");
    fs::write(
        &src,
        r#"
pub fn joined(flag: bool, x: u32) -> u32 {
    let y = if flag { x + 1 } else { x - 1 };
    if y == 7 { return 42; }
    let z = if flag { y.wrapping_add(3) } else { y.wrapping_sub(3) };
    z
}
"#,
    )
    .unwrap();
    assert!(
        Command::new("rustc")
            .args(["--crate-type", "lib", "--edition=2024", "--emit"])
            .arg(format!("mir={}", mir.display()))
            .arg(&src)
            .status()
            .unwrap()
            .success()
    );
    let extracted = parse_with_budget(
        &fs::read_to_string(&mir).unwrap(),
        "joined",
        Some(Duration::from_secs(5)),
    );
    let schema = extracted
        .schema
        .unwrap_or_else(|| panic!("{:?}", extracted.diagnostics));
    for flag in [false, true] {
        for x in [0, 1, 6, 7, 8, 9, u32::MAX - 1, u32::MAX] {
            let expected = std::panic::catch_unwind(|| reference(flag, x));
            let inputs = BTreeMap::from([
                ("arg0".into(), Value::Bool(flag)),
                ("arg1".into(), Value::U32(x)),
            ]);
            let got = execute(&schema, "joined", &inputs, &Options::default()).outcome;
            match expected {
                Ok(v) => assert!(
                    matches!(got, Outcome::Returned { values } if values == vec![Value::U32(v)]),
                    "{flag} {x}"
                ),
                Err(_) => assert!(matches!(got, Outcome::Panic { .. }), "{flag} {x}: {got:?}"),
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn record_fields_survive_independent_branch_joins() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("record.rs");
    let mir = dir.path().join("record.mir");
    let mut code = String::from(
        "struct Pair {x:u16,y:u16}\npub fn fold(flags:u64)->u16 {\nlet mut p=Pair{x:0,y:0};\n",
    );
    for bit in 0..40 {
        let mask = 1u64 << bit;
        code.push_str(&format!(
            "p=if flags & {mask} != 0 {{
            Pair{{x:p.x.wrapping_add(1), y:p.y.wrapping_add(2)}}
        }} else {{
            Pair{{x:p.x.wrapping_add(4), y:p.y.wrapping_add(8)}}
        }};\n"
        ));
    }
    code.push_str("p.x.wrapping_add(p.y) }\n");
    fs::write(&src, code).unwrap();
    assert!(
        Command::new("rustc")
            .args(["--crate-type=lib", "--edition=2024", "--emit=mir", "-o"])
            .arg(&mir)
            .arg(&src)
            .status()
            .unwrap()
            .success()
    );
    let text = fs::read_to_string(&mir).unwrap();
    let result = parse_with_budget(&text, "fold", Some(Duration::from_secs(5)));
    let schema = result
        .schema
        .unwrap_or_else(|| panic!("{:?}", result.diagnostics));
    for flags in [0, 1, 1 << 39, 0xabcdef1234, u64::MAX] {
        let set = (flags & ((1 << 40) - 1)).count_ones() as u16;
        let expected = 3 * set + 12 * (40 - set);
        let result = execute(
            &schema,
            "fold",
            &BTreeMap::from([("arg0".into(), Value::U64(flags))]),
            &Options::default(),
        );
        assert!(
            matches!(result.outcome,Outcome::Returned {values} if values==vec![Value::U16(expected)])
        );
    }
}
