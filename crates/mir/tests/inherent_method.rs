use circuit_execute::{Options, Outcome, execute};
use circuit_model::Value;
use std::{collections::BTreeMap, fs, path::Path, process::Command};

fn fixture() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/inherent_method.rs"
    ))
}

fn parse_method(text: &str, entry: &str, source: &Path) -> circuit_mir::Extraction {
    circuit_mir::parse_method(
        text,
        entry,
        source.to_str().unwrap(),
        &fs::read_to_string(source).unwrap(),
        None,
    )
}

fn compile(source: &Path) -> String {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("method.mir");
    assert!(
        Command::new("rustc")
            .args(["--crate-type", "lib", "--edition=2024", "--emit=mir"])
            .arg(source)
            .arg("-o")
            .arg(&output)
            .status()
            .unwrap()
            .success()
    );
    fs::read_to_string(output).unwrap()
}

fn result(schema: &circuit_model::Schema, inputs: &[(&str, Value)]) -> Outcome {
    let inputs = inputs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect::<BTreeMap<_, _>>();
    execute(schema, &schema.entry, &inputs, &Options::default()).outcome
}

#[test]
fn source_bound_methods_use_owner_fields_and_static_arguments() {
    let text = compile(fixture());
    let parsed = parse_method(&text, "RxDroppedCount::total", fixture());
    assert!(parsed.schema.is_some(), "{:?}", parsed.diagnostics);
    let schema = parsed.schema.unwrap();
    assert_eq!(schema.entry, "RxDroppedCount::total");
    assert_eq!(
        schema.nodes[0]
            .inputs
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>(),
        ["arg0.fifo", "arg0.software"]
    );
    for (a, b) in [(0, 0), (1, 2), (u32::MAX, 0), (u32::MAX, 1)] {
        let output = result(
            &schema,
            &[
                ("arg0.fifo", Value::U32(a)),
                ("arg0.software", Value::U32(b)),
            ],
        );
        match a.checked_add(b) {
            Some(v) => assert!(
                matches!(output, Outcome::Returned { ref values } if values == &[Value::U32(v)])
            ),
            None => assert!(matches!(output, Outcome::Panic { .. })),
        }
    }
    for (entry, inputs, expected) in [
        ("Other::total", vec![("arg0.count", Value::U32(8))], 8),
        (
            "Pair::second",
            vec![("arg0.0", Value::U16(9)), ("arg0.1", Value::U32(7))],
            7,
        ),
        ("RxDroppedCount::doubled", vec![("arg0", Value::U32(4))], 8),
        (
            "flexcan::classic::asynchronous::RxDroppedCount::total",
            vec![
                ("arg0.hardware", Value::U32(3)),
                ("arg0.software", Value::U32(5)),
            ],
            8,
        ),
    ] {
        let parsed = parse_method(&text, entry, fixture());
        assert!(parsed.schema.is_some(), "{entry}: {:?}", parsed.diagnostics);
        assert!(
            matches!(result(&parsed.schema.unwrap(), &inputs), Outcome::Returned { ref values } if values == &[Value::U32(expected)])
        );
    }
}

#[test]
fn conditional_or_aliased_source_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("conditional.rs");
    for text in [
        "pub struct Owner { #[cfg(all())] pub a: u32 } impl Owner { pub fn total(&self) -> u32 { self.a } }",
        "pub struct Owner { pub a: u32 } #[cfg(all())] impl Owner { pub fn total(&self) -> u32 { self.a } }",
        "#[cfg_attr(all(), repr(C))] pub struct Owner { pub a: u32 } impl Owner { pub fn total(&self) -> u32 { self.a } }",
        "pub struct Owner { pub a: u32 } impl Owner { pub fn total(&mut self) -> u32 { let ptr = &mut self.a; *ptr += 1; *ptr } }",
        "pub struct Owner { pub a: u32 } impl Owner { pub fn total(&self) -> u32 { std::hint::black_box(self.a) } }",
    ] {
        fs::write(&source, text).unwrap();
        let mir = compile(&source);
        let parsed = parse_method(&mir, "Owner::total", &source);
        assert!(parsed.schema.is_none(), "{text}: {:?}", parsed.diagnostics);
    }
}

#[test]
fn snapshots_paths_spans_and_budgets_are_checked() {
    let text = compile(fixture());
    let source = fs::read_to_string(fixture()).unwrap();
    let name = fixture().to_str().unwrap();
    let parsed = circuit_mir::parse_method(
        &text,
        "RxDroppedCount::total",
        name,
        &source,
        Some(std::time::Duration::ZERO),
    );
    assert!(parsed.schema.is_none());
    let bad_span = text.replace(":6:1: 6:20", ":6:2: 6:20");
    assert_ne!(bad_span, text);
    assert!(
        circuit_mir::parse_method(&bad_span, "RxDroppedCount::total", name, &source, None)
            .schema
            .is_none()
    );
    let wrong_name = format!("{name}.other");
    assert!(
        circuit_mir::parse_method(&text, "RxDroppedCount::total", &wrong_name, &source, None)
            .schema
            .is_none()
    );
    let duplicate =
        format!("{source}\nimpl RxDroppedCount {{ pub fn total(&self) -> u32 {{ 0 }} }}");
    assert!(
        circuit_mir::parse_method(&text, "RxDroppedCount::total", name, &duplicate, None)
            .schema
            .is_none()
    );
    let reordered = source.replace(
        "    pub fifo: u32,\n    pub software: u32,",
        "    pub software: u32,\n    pub fifo: u32,",
    );
    assert_ne!(source, reordered);
    assert!(
        circuit_mir::parse_method(&text, "RxDroppedCount::total", name, &reordered, None)
            .schema
            .is_none()
    );
}

#[test]
fn mismatched_source_owner_span_field_and_mutation_stay_open() {
    let text = compile(fixture());
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("other.rs");
    let original = fs::read_to_string(fixture()).unwrap();
    fs::write(&source, &original).unwrap();
    assert!(
        parse_method(&text, "RxDroppedCount::total", &source)
            .schema
            .is_none()
    );
    assert!(
        parse_method(&text, "Missing::total", fixture())
            .schema
            .is_none()
    );
    assert!(
        parse_method(&text, "wrong::RxDroppedCount::total", fixture())
            .schema
            .is_none()
    );

    let bad_type = text.replace("((*_1).0: u32)", "((*_1).0: u16)");
    assert_ne!(bad_type, text);
    assert!(
        parse_method(&bad_type, "RxDroppedCount::total", fixture())
            .schema
            .is_none()
    );
    let write = text.replacen("_2 = copy ((*_1).0: u32);", "(*_1).0 = const 1_u32;", 1);
    assert_ne!(write, text);
    assert!(
        parse_method(&write, "RxDroppedCount::total", fixture())
            .schema
            .is_none()
    );
    let opaque = text.replacen(
        "_2 = copy ((*_1).0: u32);",
        "_2 = mystery() -> [return: bb1, unwind continue];",
        1,
    );
    assert_ne!(opaque, text);
    assert!(
        parse_method(&opaque, "RxDroppedCount::total", fixture())
            .schema
            .is_none()
    );
}

#[test]
fn associated_literals_are_bound_to_their_impl_and_declared_shape() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("constants.rs");
    fs::write(
        &src,
        r#"
        pub struct Tile { pub x:u8, pub y:u8 }
        impl Tile {
            pub const FALLBACK:Self=Self{y:9,x:7};
            pub fn choose(enabled:bool)->Self {
                if enabled {Self::FALLBACK} else {Self{x:1,y:2}}
            }
        }
        pub struct Other { pub x:u8, pub y:u8 }
        impl Other { pub const FALLBACK:Self = Self{x:3,y:5}; }
    "#,
    )
    .unwrap();
    let mir = compile(&src);
    let parse = |s: &str| parse_method(s, "Tile::choose", &src);
    let parsed = parse(&mir);
    let schema = parsed
        .schema
        .unwrap_or_else(|| panic!("{:?}", parsed.diagnostics));
    for (enabled, x, y) in [(true, 7, 9), (false, 1, 2)] {
        let outcome = result(&schema, &[("arg0", Value::Bool(enabled))]);
        assert!(matches!(outcome,Outcome::Returned{values} if values==[Value::U8(x),Value::U8(y)]));
    }
    for changed in [
        mir.replace("::FALLBACK: Tile =", "::UNRELATED: Tile ="),
        mir.replace("x: const 7_u8", "z: const 7_u8"),
        mir.replace("x: const 7_u8", "x: const 7_u16"),
    ] {
        assert_ne!(mir, changed);
        assert!(parse(&changed).schema.is_none());
    }
}

#[test]
fn composed_methods_are_bound_to_their_actual_receiver_and_callee() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("calls.rs");
    fs::write(
        &src,
        r#"
        #[derive(Copy,Clone)]
        pub struct Block { pub x:u8, pub y:u8 }
        impl Block {
            pub fn extent(self)->u8 { self.x.saturating_add(self.y) }
            pub fn twice(self)->u8 { self.extent().wrapping_add(self.extent()) }
            pub fn fits(self, available:u8)->bool { self.twice() <= available }
            pub fn same_signature(self)->u8 { self.y }
            pub fn unmodelled(self)->u8 { std::hint::black_box(self.x) }
            pub fn indirect(self)->u8 { self.unmodelled() }
            pub fn circle(self)->u8 { if self.x == 0 { 0 } else { self.circle() } }
        }
        pub struct Other;
        impl Other { pub fn extent(self)->u8 { 0 } }
    "#,
    )
    .unwrap();
    let mir = compile(&src);
    let parse = |text: &str| parse_method(text, "Block::fits", &src);
    let parsed = parse(&mir);
    let graph = parsed
        .schema
        .unwrap_or_else(|| panic!("{:?}", parsed.diagnostics));
    assert_eq!(graph.nodes.len(), 3);
    assert!(circuit_execute::validate(&graph).is_empty());
    for (available, expected) in [(253, false), (254, true)] {
        let answer = result(
            &graph,
            &[
                ("arg0.x", Value::U8(254)),
                ("arg0.y", Value::U8(9)),
                ("arg1", Value::U8(available)),
            ],
        );
        assert!(matches!(answer,Outcome::Returned{values} if values==[Value::Bool(expected)]));
    }
    for changed in [
        mir.replacen("Block::extent(", "Block::same_signature(", 1),
        mir.replacen("Block::extent(", "Other::extent(", 1),
        mir.replacen("Block::extent(copy _1)", "Block::extent(copy _2)", 1),
        mir.replacen(">::extent(_1: Block)", ">::different(_1: Block)", 1),
    ] {
        assert_ne!(mir, changed);
        assert!(parse(&changed).schema.is_none());
    }
    for id in ["Block::circle", "Block::indirect"] {
        assert!(parse_method(&mir, id, &src).schema.is_none(), "{id}")
    }
}
