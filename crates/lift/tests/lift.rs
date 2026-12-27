use circuit_lift::lift;
use circuit_model::{Expr, FileMap};

fn files(items: &[(&str, &str)]) -> FileMap {
    items
        .iter()
        .map(|(p, s)| (p.to_string(), s.to_string()))
        .collect()
}
#[test]
fn quote_and_spans() {
    let src = "/// Выплата\npub fn quote(amount: u32) -> (u32,u32) {\n let fee = if amount < 15_000 { amount } else if amount < 5_000_000 { 15_000 } else { 10_000 };\n (fee, amount - fee)\n}";
    let result = lift(&files(&[("src/lib.rs", src)]), "quote").unwrap();
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let n = result.schema.entry_node().unwrap();
    assert_eq!(n.results.len(), 2);
    let op = result
        .expressions
        .iter()
        .find(|x| {
            x.binding == "fee"
                && x.operator
                    .as_ref()
                    .is_some_and(|s| &src[s.start..s.end] == "<")
        })
        .unwrap();
    assert_eq!(&src[op.whole.start..op.whole.end], "amount < 15_000");
}
#[test]
fn shadowing_and_files() {
    let src = files(&[
        (
            "src/lib.rs",
            "mod math; pub fn outer(x:u32)->u32 { let x = math::twice(x); let x = x + 1; x }",
        ),
        ("src/math.rs", "pub fn twice(x:u32)->u32 { x * 2 }"),
    ]);
    let r = lift(&src, "outer").unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.schema.nodes.len(), 2);
    let n = r.schema.entry_node().unwrap();
    assert!(
        n.bindings
            .iter()
            .any(|b| b.args.iter().any(|a| matches!(a,Expr::Ref(s) if s=="x_1")))
    );
}
#[test]
fn unsupported_is_visible() {
    let r = lift(
        &files(&[("src/lib.rs", "pub fn f(x:u32)->u32 { while x > 0 {} x }")]),
        "f",
    )
    .unwrap();
    assert_eq!(r.schema.entry_node().unwrap().kind, "opaque");
    assert_eq!(r.diagnostics.len(), 1);
    assert!(r.expressions.is_empty());
}
#[test]
fn cfg_and_ambiguous() {
    let r = lift(
        &files(&[(
            "src/lib.rs",
            "#[cfg(feature=\"x\")] pub fn f(x:u32)->u32{x}",
        )]),
        "f",
    )
    .unwrap();
    assert_eq!(r.schema.entry_node().unwrap().kind, "opaque");
    let f = files(&[
        ("src/a.rs", "pub fn f()->u32{1}"),
        ("src/b.rs", "pub fn f()->u32{2}"),
    ]);
    assert!(lift(&f, "f").is_err());
}

#[test]
fn tuples_imports_constants_and_utf8() {
    let text =
        "/// сумма\npub fn run(x:u32)->(u32,u32) { let q=compute(x); let paid=q.1; (q.0, paid) }";
    let f = files(&[
        ("src/lib.rs", "mod payout; mod calc;"),
        (
            "src/payout.rs",
            &format!("use crate::calc::quote as compute;\n{text}"),
        ),
        (
            "src/calc.rs",
            "const FEE:u32=10; pub fn quote(x:u32)->(u32,u32){ (FEE.min(x), x - FEE.min(x)) }",
        ),
        ("src/broken.rs", "fn unfinished("),
    ]);
    let index = circuit_lift::Index::new(&f);
    let result = index.lift("payout::run").unwrap();
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.schema.nodes.len(), 2);
    assert_eq!(result.schema.entry_node().unwrap().results.len(), 2);
    assert!(result.symbols.iter().any(|s| {
        s.id == "payout::run"
            && s.references
                .iter()
                .any(|r| r.target.as_deref() == Some("calc::quote"))
    }));
    let src = &f["src/payout.rs"];
    for e in &result.expressions {
        if e.whole.file == "src/payout.rs" {
            assert!(src.is_char_boundary(e.whole.start) && src.is_char_boundary(e.whole.end));
        }
    }
    assert!(index.lift("calc::quote").is_ok());
}
#[test]
fn opaque_keeps_navigation() {
    let f = files(&[(
        "src/lib.rs",
        "fn helper()->u32{1} pub async fn run()->u32 { helper() }",
    )]);
    let r = lift(&f, "run").unwrap();
    let s = r.symbols.iter().find(|s| s.id == "run").unwrap();
    assert_eq!(s.references[0].target.as_deref(), Some("helper"));
    assert_eq!(r.schema.entry_node().unwrap().kind, "opaque");
}
#[test]
fn checked_generator_and_literal_spans() {
    let src = "pub fn calc(x:u32)->u32 { (x).checked_add(2_u32).expect(\"arithmetic overflow\") }";
    let r = lift(&files(&[("src/lib.rs", src)]), "calc").unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.schema.entry_node().unwrap().bindings[0].op, "add_exact");
}

#[test]
fn unicode_before_operator_uses_byte_offsets() {
    let src = "/* сумма 💶 */ pub fn f(x:u32)->bool { x < 42 }";
    let r = lift(&files(&[("src/lib.rs", src)]), "f").unwrap();
    let op = r
        .expressions
        .iter()
        .find_map(|e| e.operator.as_ref())
        .unwrap();
    assert_eq!(&src[op.start..op.end], "<");
}

#[test]
fn checked_shift_roundtrip() {
    let s = "pub fn f(x:u32,y:u32)->u32 { (x).checked_shl(u32::try_from(y).expect(\"invalid shift\")).expect(\"shift overflow\") }";
    let r = lift(&files(&[("src/lib.rs", s)]), "f").unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.schema.entry_node().unwrap().bindings[0].op, "shl");
}

#[test]
fn module_tree_excludes_unreachable_targets_and_propagates_cfg() {
    let f = files(&[
        (
            "src/lib.rs",
            "mod real; #[cfg(feature = \"x\")] mod optional; mod nested { pub fn run()->u32 { crate::real::f() } }",
        ),
        ("src/real.rs", "pub fn f()->u32 { 1 }"),
        ("src/optional.rs", "pub fn f()->u32 { 2 }"),
        ("src/unlisted.rs", "pub fn f()->u32 { 3 }"),
        ("tests/real.rs", "pub fn f()->u32 { 4 }"),
        ("examples/real.rs", "pub fn f()->u32 { 5 }"),
        ("vendor/copy/src/lib.rs", "pub fn f()->u32 { 6 }"),
    ]);
    let index = circuit_lift::Index::new(&f);
    let run = index.lift("nested::run").unwrap();
    assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
    assert_eq!(run.symbols.len(), 3);
    assert_eq!(run.schema.nodes.len(), 2);
    assert_eq!(
        index
            .lift("optional::f")
            .unwrap()
            .schema
            .entry_node()
            .unwrap()
            .kind,
        "opaque"
    );
    assert!(index.lift("unlisted::f").is_err());
}

#[test]
fn byte_classification_and_unknown_calls() {
    let f = files(&[(
        "src/lib.rs",
        "fn classify(b: &u8)->bool { match *b { b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'_' => true, _ => false } } fn bad(b:u8)->bool { b.unrecognized() } fn raw(b:&u8)->bool { b == 1 }",
    )]);
    let index = circuit_lift::Index::new(&f);
    let r = index.lift("classify").unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert!(r.schema.entry_node().unwrap().note.is_some());
    for name in ["bad", "raw"] {
        let r = index.lift(name).unwrap();
        assert_eq!(r.schema.entry_node().unwrap().kind, "opaque");
        assert!(!r.diagnostics.is_empty());
    }
}

#[test]
#[ignore = "requires the local research/ripgrep checkout"]
fn ripgrep_source_tree() {
    fn read_dir(dir: &std::path::Path, root: &std::path::Path, files: &mut FileMap) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                read_dir(&path, root, files);
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    std::fs::read_to_string(path).unwrap(),
                );
            }
        }
    }
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/ripgrep/work/head");
    let mut files = FileMap::new();
    for krate in ["globset", "matcher"] {
        read_dir(&root.join(format!("crates/{krate}/src")), &root, &mut files);
    }
    let index = circuit_lift::Index::new(&files);
    let r = index
        .lift("matcher::interpolate::is_valid_cap_letter")
        .unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.schema.entry_node().unwrap().kind, "pure");
    assert_eq!(
        r.symbols
            .iter()
            .find(|s| s.id == "globset::glob::starts_with")
            .unwrap()
            .file,
        "crates/globset/src/glob.rs"
    );
    assert_eq!(
        index
            .lift("globset::glob::starts_with")
            .unwrap()
            .schema
            .entry_node()
            .unwrap()
            .kind,
        "opaque"
    );
}

#[test]
fn nested_attributes_never_become_pure() {
    let cases = [
        "pub fn quote(x:u32)->u32 { let y=x; #[cfg(any())] let y=x.wrapping_add(1); y }",
        "pub fn quote(#[cfg(any())] x:u32)->u32 { x }",
        "pub fn quote(x:u32)->u32 { #[cfg(any())] { x } }",
        "pub fn quote(x:u32)->u32 { if x > 1 { #[cfg(any())] x } else { 0 } }",
    ];
    for src in cases {
        let r =
            lift(&files(&[("src/lib.rs", src)]), "quote").unwrap_or_else(|e| panic!("{src}: {e}"));
        assert_eq!(r.schema.entry_node().unwrap().kind, "opaque", "{src}");
        assert!(!r.diagnostics.is_empty(), "{src}");
        assert!(r.expressions.is_empty(), "{src}");
    }
}

#[test]
fn primitive_and_builtin_shadowing_is_not_treated_as_std() {
    let cases = [
        "#![allow(non_camel_case_types)] type u32=u8; pub fn quote(x:u32)->u32 { x.wrapping_add(1) }",
        "#![allow(non_camel_case_types)] struct u32; pub fn quote(x:u32)->u32 { x }",
        "mod std { pub mod cmp { pub fn min(a:u32,_:u32)->u32 { a } } } pub fn quote(x:u32)->u32 { std::cmp::min(x,1) }",
        "mod fake { pub mod u32 {} } use fake::u32::{self}; pub fn quote(x:u32)->u32 { x }",
        "mod fake { pub type u32=u8; } use fake::*; pub fn quote(x:u32)->u32 { x }",
        "macro_rules! make { () => { type u32=u8; } } make!(); pub fn quote(x:u32)->u32 { x }",
    ];
    for src in cases {
        let r =
            lift(&files(&[("src/lib.rs", src)]), "quote").unwrap_or_else(|e| panic!("{src}: {e}"));
        assert_eq!(r.schema.entry_node().unwrap().kind, "opaque", "{src}");
    }
}

#[test]
fn conditional_imports_and_constants_are_not_resolved_as_unconditional() {
    let cases = [
        "mod a { pub fn f()->u32 { 1 } } mod b { pub fn f()->u32 { 2 } } #[cfg(any())] use a::f; #[cfg(not(any()))] use b::f; pub fn quote()->u32 { f() }",
        "#[cfg(any())] const K:u32=1; pub fn quote()->u32 { K }",
        "mod a { pub const K:u32=1; } #[cfg(any())] use a::K; pub fn quote()->u32 { K }",
    ];
    for src in cases {
        let r =
            lift(&files(&[("src/lib.rs", src)]), "quote").unwrap_or_else(|e| panic!("{src}: {e}"));
        assert_eq!(r.schema.entry_node().unwrap().kind, "opaque", "{src}");
    }
}

#[test]
fn cargo_target_paths_identify_the_actual_crate() {
    let f = files(&[
        (
            "Cargo.toml",
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n[lib]\npath = \"custom/root.rs\"\n",
        ),
        (
            "custom/root.rs",
            "mod rule; pub fn run()->u32 { rule::f() }",
        ),
        ("custom/rule.rs", "pub fn f()->u32 { 1 }"),
        ("src/lib.rs", "pub fn decoy()->u32 { 2 }"),
    ]);
    let r = lift(&f, "run").unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert!(r.symbols.iter().all(|s| s.crate_root == "custom/root.rs"));
    assert!(lift(&f, "decoy").is_err());
}

#[test]
fn unexpanded_attribute_macros_cannot_inject_primitive_aliases() {
    let f = files(&[(
        "src/lib.rs",
        "#[inject] struct X; pub fn quote(x:u32)->u32 { x }",
    )]);
    let r = lift(&f, "quote").unwrap();
    assert_eq!(r.schema.entry_node().unwrap().kind, "opaque");
}

#[test]
fn library_and_binary_roots_are_distinct() {
    let f = files(&[
        (
            "Cargo.toml",
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n[[bin]]\nname = \"worker\"\npath = \"tools/worker.rs\"\n",
        ),
        ("src/lib.rs", "pub fn run()->u32 { 1 }"),
        ("src/main.rs", "fn main() {}"),
        ("tools/worker.rs", "pub fn work()->u32 { 2 }"),
    ]);
    let r = lift(&f, "__bin::worker::work").unwrap();
    assert_eq!(
        r.symbols
            .iter()
            .find(|s| s.name == "work")
            .unwrap()
            .crate_root,
        "tools/worker.rs"
    );
    assert_eq!(
        r.symbols
            .iter()
            .find(|s| s.name == "run")
            .unwrap()
            .crate_root,
        "src/lib.rs"
    );
    assert_eq!(
        r.symbols
            .iter()
            .find(|s| s.name == "main")
            .unwrap()
            .crate_root,
        "src/main.rs"
    );
}

#[test]
#[ignore = "requires the local payouts example"]
fn payouts_manifest_and_sources() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/payouts");
    let mut f = FileMap::new();
    for p in [
        "Cargo.toml",
        "src/lib.rs",
        "src/fees.rs",
        "src/limits.rs",
        "src/partner.rs",
    ] {
        f.insert(p.into(), std::fs::read_to_string(root.join(p)).unwrap());
    }
    let r = lift(&f, "run").unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.schema.nodes.len(), 4);
    assert!(r.symbols.iter().all(|s| s.crate_root == "src/lib.rs"));
}

#[test]
fn normalized_target_names_cannot_cross_bind_packages() {
    let f = files(&[
        ("crates/foo-bar/src/lib.rs", "pub fn first()->u32 { 1 }"),
        ("crates/foo_bar/src/lib.rs", "pub fn second()->u32 { 2 }"),
    ]);
    assert!(lift(&f, "foo_bar::first").is_err());
    assert!(lift(&f, "foo_bar::second").is_err());
}
