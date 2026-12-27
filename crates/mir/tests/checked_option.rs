use circuit_execute::{Options, Outcome, execute};
use circuit_model::Value;
use std::{collections::BTreeMap, fs, process::Command};

#[expect(
    clippy::manual_unwrap_or,
    clippy::manual_unwrap_or_default,
    reason = "These match and if-let forms must produce their own rustc MIR, distinct from unwrap_or"
)]
#[path = "fixtures/checked_option.rs"]
mod native;

fn mir(optimized: bool) -> String {
    compile(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/checked_option.rs"
        ),
        optimized,
    )
}

fn compile(source: &str, optimized: bool) -> String {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("option.mir");
    let mut command = Command::new("rustc");
    command.args(["--crate-type", "lib", "--edition=2024", "--emit=mir"]);
    if optimized {
        command.arg("-O");
    }
    assert!(
        command
            .arg(source)
            .arg("-o")
            .arg(&output)
            .status()
            .unwrap()
            .success()
    );
    fs::read_to_string(output).unwrap()
}

#[test]
fn checked_options_match_native_over_the_entire_u8_domain() {
    for optimized in [false, true] {
        let text = mir(optimized);
        for (name, native) in [
            ("add_match", native::add_match as fn(u8, u8) -> u8),
            ("sub_if_let", native::sub_if_let),
            ("mul_unwrap_or", native::mul_unwrap_or),
        ] {
            let parsed = circuit_mir::parse(&text, name);
            assert!(parsed.schema.is_some(), "{name}: {:?}", parsed.diagnostics);
            let schema = parsed.schema.unwrap();
            for x in 0..=u8::MAX {
                for y in 0..=u8::MAX {
                    let inputs = BTreeMap::from([
                        ("arg0".into(), Value::U8(x)),
                        ("arg1".into(), Value::U8(y)),
                    ]);
                    let result = execute(&schema, name, &inputs, &Options::default());
                    assert!(
                        matches!(result.outcome, Outcome::Returned { ref values } if values == &vec![Value::U8(native(x,y))]),
                        "{name}({x}, {y}): {:?}",
                        result.outcome
                    );
                }
            }
        }
    }
}

#[test]
fn signed_checked_options_and_rejected_mir() {
    let text = mir(false);
    for (name, native) in [
        ("signed_add", native::signed_add as fn(i8, i8) -> i8),
        ("signed_sub", native::signed_sub),
        ("signed_mul", native::signed_mul),
    ] {
        let parsed = circuit_mir::parse(&text, name);
        assert!(parsed.schema.is_some(), "{name}: {:?}", parsed.diagnostics);
        let schema = parsed.schema.unwrap();
        for x in i8::MIN..=i8::MAX {
            for y in i8::MIN..=i8::MAX {
                let result = execute(
                    &schema,
                    name,
                    &BTreeMap::from([("arg0".into(), Value::I8(x)), ("arg1".into(), Value::I8(y))]),
                    &Options::default(),
                );
                assert!(
                    matches!(result.outcome, Outcome::Returned { ref values } if values == &vec![Value::I8(native(x,y))]),
                    "{name}({x}, {y}): {:?}",
                    result.outcome
                );
            }
        }
    }
    for (bad, name) in [
        (text.replace("checked_add", "unknown_add"), "add_match"),
        (
            text.replace(
                "core::num::<impl u8>::checked_add",
                "core::num::<impl i8>::checked_add",
            ),
            "add_match",
        ),
        (text.replace("0: bb", "2: bb"), "add_match"),
        (text.replace(" as Some", " as None"), "add_match"),
    ] {
        let parsed = circuit_mir::parse(&bad, name);
        assert!(parsed.schema.is_none(), "{name}: {:?}", parsed.diagnostics);
    }
}

#[test]
fn user_option_methods_and_reachable_opaque_calls_stay_open() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("fake.rs");
    fs::write(
        &source,
        r#"
pub struct Option<T>(T);
impl<T> Option<T> {
    pub fn unwrap_or(_: std::option::Option<T>, fallback: T) -> T { fallback }
}
pub fn fake(x:u8, y:u8) -> u8 {
    Option::<u8>::unwrap_or(x.checked_add(y), 17)
}
pub fn opaque(x:u8, y:u8) -> u8 {
    x.checked_add(y).unwrap_or(std::hint::black_box(17))
}
"#,
    )
    .unwrap();
    let text = compile(source.to_str().unwrap(), false);
    for name in ["fake", "opaque"] {
        let parsed = circuit_mir::parse(&text, name);
        assert!(parsed.schema.is_none(), "{name}: {:?}", parsed.diagnostics);
    }
    fs::write(
        &source,
        r#"
pub struct Option<T>(T);
impl<T> Option<T> {
    pub fn unwrap_or(_: std::option::Option<u8>, _: u8) -> T { panic!() }
}
pub fn fake(x:u8, y:u8) -> u8 {
    Option::<u8>::unwrap_or(x.checked_add(y), 17)
}
"#,
    )
    .unwrap();
    let parsed = circuit_mir::parse(&compile(source.to_str().unwrap(), false), "fake");
    assert!(parsed.schema.is_none(), "{:?}", parsed.diagnostics);
}

#[test]
fn optimized_arithmetic_needs_the_guard_for_those_operands() {
    let text = mir(true);
    for (name, operation) in [
        ("add_match", "AddUnchecked"),
        ("sub_if_let", "SubUnchecked"),
    ] {
        let original = format!("{operation}(copy _1, copy _2)");
        let wrong = format!("{operation}(copy _2, copy _2)");
        for changed in [
            text.replacen(&original, &wrong, 1),
            text.replace(") -> [0: bb", ") -> [1: bb"),
        ] {
            assert_ne!(text, changed);
            let parsed = circuit_mir::parse(&changed, name);
            assert!(parsed.schema.is_none(), "{name}: {:?}", parsed.diagnostics);
        }
    }
}

#[test]
fn propagated_options_match_native_and_reject_ambiguous_try() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("question.rs");
    let body = "pub fn restore(x:i8,y:i8)->Option<i8>{let z=x.checked_sub(y)?; Some(z.checked_add(y)?.wrapping_add(1))}";
    fs::write(&source, format!("#![no_std]\n{body}")).unwrap();
    for optimized in [false, true] {
        let text = compile(source.to_str().unwrap(), optimized);
        let index = circuit_mir::Index::new(&text, None).unwrap();
        let result = index.for_source("restore", body, None);
        let schema = result
            .schema
            .unwrap_or_else(|| panic!("{:?}", result.diagnostics));
        for x in i8::MIN..=i8::MAX {
            for y in i8::MIN..=i8::MAX {
                let expected = x
                    .checked_sub(y)
                    .and_then(|n| n.checked_add(y))
                    .map(|v| v.wrapping_add(1));
                let inputs =
                    BTreeMap::from([("arg0".into(), Value::I8(x)), ("arg1".into(), Value::I8(y))]);
                let actual = execute(&schema, "restore", &inputs, &Options::default()).outcome;
                assert!(
                    matches!(&actual, Outcome::Returned{values} if *values==[Value::Bool(expected.is_some()),Value::I8(expected.unwrap_or_default())]),
                    "({x},{y}): {actual:?}"
                );
            }
        }
        if optimized && text.contains("assume(move ") {
            let changed = text.replace(", const 0_isize)", ", const 1_isize)");
            assert_ne!(changed, text);
            assert!(
                circuit_mir::Index::new(&changed, None)
                    .unwrap()
                    .for_source("restore", body, None)
                    .schema
                    .is_none()
            );
        }
    }
    let fake = r#"pub fn fake(a:u8,b:u8)->Option<u8>{
        let v=a.checked_sub(b)?;
        match v.checked_add(b).branch(){
            std::ops::ControlFlow::Continue(n)=>Some(n),
            std::ops::ControlFlow::Break(_)=>None
        }
    }"#;
    let user_trait = r#"pub trait Try {fn branch(self)->std::ops::ControlFlow<Option<std::convert::Infallible>,u8>;}
    impl Try for Option<u8> {
        fn branch(self)->std::ops::ControlFlow<Option<std::convert::Infallible>,u8> {std::ops::ControlFlow::Continue(17)}
    }"#;
    fs::write(&source, format!("{user_trait}\n{fake}")).unwrap();
    let text = compile(source.to_str().unwrap(), false);
    let index = circuit_mir::Index::new(&text, None).unwrap();
    assert!(index.for_source("fake", fake, None).schema.is_none());
}

#[test]
fn joined_option_paths_preserve_early_exit_and_adjusted_value() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("choices.rs");
    let mut body = String::from("pub fn choices(x:u32,flags:u32)->Option<u32>{let mut v=x;\n");
    for i in 0..u32::BITS {
        body.push_str(&format!("let t{i} = if flags & {} == 0 {{v.checked_sub(1)}} else {{v.checked_add(1)}}; v=t{i}?;\n",1u32<<i));
    }
    body.push_str("Some(v)}");
    fs::write(&source, &body).unwrap();
    for optimized in [false, true] {
        let text = compile(source.to_str().unwrap(), optimized);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let index = circuit_mir::Index::new(&text, Some(deadline)).unwrap();
        let parsed = index.for_source("choices", &body, Some(deadline));
        let schema = parsed
            .schema
            .unwrap_or_else(|| panic!("{:?}", parsed.diagnostics));
        for flags in [
            0,
            1,
            0xaaaa_aaaa,
            0x5555_5555,
            0xffff_0000,
            0x00ff_3cce,
            u32::MAX,
        ] {
            for x in [
                0,
                1,
                15,
                16,
                31,
                32,
                33,
                u32::MAX / 2,
                u32::MAX - 32,
                u32::MAX - 1,
                u32::MAX,
            ] {
                let expected = (0..u32::BITS).try_fold(x, |v, i| {
                    if flags & (1 << i) == 0 {
                        v.checked_sub(1)
                    } else {
                        v.checked_add(1)
                    }
                });
                let inputs = BTreeMap::from([
                    ("arg0".into(), Value::U32(x)),
                    ("arg1".into(), Value::U32(flags)),
                ]);
                let actual = execute(&schema, "choices", &inputs, &Options::default()).outcome;
                assert!(
                    matches!(&actual,Outcome::Returned{values} if *values==[Value::Bool(expected.is_some()),Value::U32(expected.unwrap_or_default())]),
                    "x={x} flags={flags}: {actual:?}"
                );
            }
        }
    }
}
