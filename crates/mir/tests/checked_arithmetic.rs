use circuit_execute::{Options, Outcome, execute};
use circuit_mir::parse;
use circuit_model::Value;
use std::{
    collections::BTreeMap,
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn checked_arithmetic_panics_only_at_expect() {
    let root = std::env::temp_dir().join(format!(
        "circuit-mir-checked-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    let src = root.join("lib.rs");
    let mir = root.join("lib.mir");
    let source = r#"
pub fn add(x:u32,y:u32)->u32 { x.checked_add(y).expect("overflow") }
pub fn sub(x:u32,y:u32)->u32 { x.checked_sub(y).expect("overflow") }
pub fn mul(x:u32,y:u32)->u32 { x.checked_mul(y).expect("overflow") }
pub fn div(x:u32,y:u32)->u32 { x.checked_div(y).expect("undefined") }
pub fn rem(x:u32,y:u32)->u32 { x.checked_rem(y).expect("undefined") }
pub fn ceil(x:u32,y:u32)->u32 { x.div_ceil(y) }
pub fn signed_div(x:i32,y:i32)->i32 { x.checked_div(y).expect("undefined") }
pub fn signed_rem(x:i32,y:i32)->i32 { x.checked_rem(y).expect("undefined") }
pub fn signed(x:i32,y:i32)->i32 { x.checked_sub(y).expect("overflow") }
pub fn ignored(x:u32,y:u32)->u32 { let _ = x.checked_sub(y); x }
pub fn rebate(x:u32)->u32 {
    if x >= 300 { x.checked_sub(300).expect("arithmetic overflow") } else { 0 }
}
"#;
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
    for name in ["add", "sub", "mul", "div", "rem", "ceil", "ignored"] {
        let extracted = parse(&text, name);
        assert!(
            extracted.schema.is_some(),
            "{name}: {:?}",
            extracted.diagnostics
        );
        let schema = extracted.schema.unwrap();
        for (x, y) in [
            (0, 0),
            (0, 1),
            (1, 0),
            (300, 299),
            (u32::MAX, 1),
            (u32::MAX, u32::MAX),
        ] {
            let expected = match name {
                "add" => x.checked_add(y),
                "sub" => x.checked_sub(y),
                "mul" => x.checked_mul(y),
                "div" => x.checked_div(y),
                "rem" => x.checked_rem(y),
                "ceil" => x.checked_div(y).map(|quotient| {
                    if x.checked_rem(y) == Some(0) {
                        quotient
                    } else {
                        quotient + 1
                    }
                }),
                "ignored" => Some(x),
                _ => unreachable!(),
            };
            let inputs = BTreeMap::from([
                ("arg0".into(), Value::U32(x)),
                ("arg1".into(), Value::U32(y)),
            ]);
            let result = execute(&schema, name, &inputs, &Options::default());
            match expected {
                Some(v) => assert!(
                    matches!(result.outcome, Outcome::Returned { ref values } if values == &vec![Value::U32(v)]),
                    "{name} {x} {y}: {:?}",
                    result.outcome
                ),
                None => assert!(
                    matches!(result.outcome, Outcome::Panic { .. }),
                    "{name} {x} {y}: {:?}",
                    result.outcome
                ),
            }
        }
    }
    for name in ["signed", "signed_div", "signed_rem"] {
        let cases = [
            (i32::MIN, 1),
            (i32::MAX, -1),
            (0, 1),
            (i32::MIN, -1),
            (1, 0),
            (-7, 3),
            (7, -3),
        ];
        let extracted = parse(&text, name);
        assert!(
            extracted.schema.is_some(),
            "{name}: {:?}",
            extracted.diagnostics
        );
        let schema = extracted.schema.unwrap();
        for (x, y) in cases {
            let inputs = BTreeMap::from([
                ("arg0".into(), Value::I32(x)),
                ("arg1".into(), Value::I32(y)),
            ]);
            let result = execute(&schema, name, &inputs, &Options::default());
            let expected = match name {
                "signed" => x.checked_sub(y),
                "signed_div" => x.checked_div(y),
                "signed_rem" => x.checked_rem(y),
                _ => unreachable!(),
            };
            match expected {
                Some(v) => assert!(
                    matches!(result.outcome, Outcome::Returned { ref values } if values == &vec![Value::I32(v)])
                ),
                None => assert!(matches!(result.outcome, Outcome::Panic { .. })),
            }
        }
    }
    let extracted = parse(&text, "rebate");
    assert!(extracted.schema.is_some(), "{:?}", extracted.diagnostics);
    for x in [0, 299, 300, 301, u32::MAX] {
        let result = execute(
            extracted.schema.as_ref().unwrap(),
            "rebate",
            &BTreeMap::from([("arg0".into(), Value::U32(x))]),
            &Options::default(),
        );
        assert!(
            matches!(result.outcome, Outcome::Returned { ref values } if values == &vec![Value::U32(x.saturating_sub(300))])
        );
    }
    let wrong_type = text.replace(
        "core::num::<impl u32>::checked_sub",
        "core::num::<impl i32>::checked_sub",
    );
    assert!(parse(&wrong_type, "sub").schema.is_none());
    let wrong_method = text.replace("core::num::<impl u32>::checked_sub", "Other::checked_sub");
    assert!(parse(&wrong_method, "sub").schema.is_none());
    let cleanup = text.replace("unwind continue", "unwind: bb99");
    assert!(parse(&cleanup, "sub").schema.is_none());

    fs::write(
        &src,
        r#"
pub struct Option<T>(T);
impl Option<u32> {
    pub fn expect(_:std::option::Option<u32>, _: &str)->u32 { 42 }
}
pub fn fake(x:u32,y:u32)->u32 { Option::<u32>::expect(x.checked_sub(y), "overflow") }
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
    let result = parse(&fs::read_to_string(&mir).unwrap(), "fake");
    assert!(result.schema.is_none(), "{:?}", result.schema);
    assert!(
        result.diagnostics[0].message.contains("Option::expect"),
        "{:?}",
        result.diagnostics
    );
    fs::remove_dir_all(root).unwrap();
}
