use circuit_execute::{Options, Outcome, execute};
use circuit_model::Value;
use std::{collections::BTreeMap, fs, process::Command};

#[test]
fn optimized_struct_option_and_const_function() {
    let root = std::env::temp_dir().join(format!("circuit-struct-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let source = r#"
pub struct Pair { narrow: i32, wide: i64 }
impl Pair {
    pub const fn make(wide: i64, narrow: u32) -> Option<Self> {
        if wide < -9 || wide > 7 || narrow > 100
            || (wide == -9 && narrow < 3) || (wide == 7 && narrow > 5) {
            None
        } else {
            Some(Self { wide, narrow: narrow as i32 })
        }
    }
}
pub fn probe(wide: i64, narrow: u32) -> (bool, i64, i32) {
    match Pair::make(wide, narrow) {
        Some(p) => (true, p.wide, p.narrow),
        None => (false, 0, 0),
    }
}
"#;
    let src = root.join("lib.rs");
    let mir = root.join("lib.mir");
    fs::write(&src, source).unwrap();
    assert!(
        Command::new("rustc")
            .args([
                "--edition",
                "2024",
                "--crate-type",
                "lib",
                "-O",
                "--emit=mir"
            ])
            .arg(&src)
            .arg("-o")
            .arg(&mir)
            .status()
            .unwrap()
            .success()
    );
    let text = fs::read_to_string(mir).unwrap();
    let result = circuit_mir::parse(&text, "probe");
    assert!(result.schema.is_some(), "{:?}", result.diagnostics);
    let schema = result.schema.unwrap();
    for wide in [i64::MIN, -10, -9, -8, 0, 6, 7, 8, i64::MAX] {
        for narrow in [0, 2, 3, 5, 6, 100, 101, u32::MAX] {
            let valid = (-9..=7).contains(&wide)
                && narrow <= 100
                && (wide != -9 || narrow >= 3)
                && (wide != 7 || narrow <= 5);
            let expected = Value::Tuple(vec![
                Value::Bool(valid),
                Value::I64(if valid { wide } else { 0 }),
                Value::I32(if valid { narrow as i32 } else { 0 }),
            ]);
            let result = execute(
                &schema,
                "probe",
                &BTreeMap::from([
                    ("arg0".into(), Value::I64(wide)),
                    ("arg1".into(), Value::U32(narrow)),
                ]),
                &Options::default(),
            );
            assert!(
                matches!(result.outcome, Outcome::Returned { ref values } if values == &vec![expected.clone()]),
                "{wide} {narrow}: {:?} expected {expected:?}",
                result.outcome
            );
        }
    }
    if text.contains("// MIR FOR CTFE") {
        let without_marker = text.replace("// MIR FOR CTFE", "");
        let parsed = circuit_mir::parse(&without_marker, "probe");
        assert!(parsed.schema.is_some(), "{:?}", parsed.diagnostics);
        let duplicated = parsed
            .symbols
            .iter()
            .find(|name| parsed.symbols.iter().filter(|s| *s == *name).count() > 1);
        assert!(duplicated.is_some());
        let ambiguous = circuit_mir::parse(&without_marker, duplicated.unwrap());
        assert!(ambiguous.schema.is_none());
        assert!(ambiguous.diagnostics[0].message.contains("ambiguous"));
    }
    if text.contains(" as Some") {
        assert!(
            circuit_mir::parse(&text.replace(" as Some", " as None"), "probe")
                .schema
                .is_none()
        );
    }
    fs::remove_dir_all(root).unwrap();
}
