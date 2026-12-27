use circuit_lift::{Index, lift};
use circuit_model::FileMap;

fn files(src: &str) -> FileMap {
    [("src/lib.rs".into(), src.into())].into_iter().collect()
}

#[test]
fn associated_calls_use_the_module_and_inherent_type_scope() {
    let src = r#"
pub fn default_entry(x: u32) -> u32 { math::Calc::run(x) }
mod math {
    const BASE: u32 = 3;
    fn bump(x: u32) -> u32 { x + BASE }
    #[derive(Clone, Copy)]
    pub struct Calc;
    impl Calc {
        fn helper(x: u32) -> u32 { bump(x) }
        pub fn run(x: u32) -> u32 { Self::helper(x) }
    }
}
"#;
    let fs = files(src);
    let index = Index::new(&fs);
    let default = index.lift("").unwrap();
    assert_eq!(default.schema.entry, "default_entry");
    let r = index.lift("math::Calc::run").unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.schema.nodes.len(), 3);
    assert!(r.schema.node("math::Calc::helper").is_some());
    assert!(r.schema.node("math::bump").is_some());
    let run = r.schema.node("math::Calc::run").unwrap();
    assert_eq!(run.callees(), ["math::Calc::helper"]);
    let sym = r
        .symbols
        .iter()
        .find(|s| s.id == "math::Calc::run")
        .unwrap();
    assert_eq!(
        sym.references[0].target.as_deref(),
        Some("math::Calc::helper")
    );
    assert_eq!(
        &src[sym.references[0].span.start..sym.references[0].span.end],
        "Self::helper"
    );
    assert!(r.expressions.iter().any(|e| e.node == "math::Calc::run"));
}

#[test]
fn conditional_trait_generic_and_qualified_calls_are_conservative() {
    let src = r#"
pub struct A;
pub struct B;
impl A { pub fn run(x: u32) -> u32 { x } }
trait T { fn run(x: u32) -> u32; }
impl T for B { fn run(x: u32) -> u32 { x + 1 } }
impl B { #[cfg(feature = "x")] pub fn gated(x: u32) -> u32 { x } }
pub fn via_trait(x: u32) -> u32 { <B as T>::run(x) }
pub fn via_cfg(x: u32) -> u32 { B::gated(x) }
pub struct G<T>(T);
impl<T> G<T> { pub fn other(x: u32) -> u32 { x } }
"#;
    let fs = files(src);
    let index = Index::new(&fs);
    assert!(index.lift("B::run").is_err());
    assert!(index.lift("G::other").is_err());
    assert_eq!(
        index
            .lift("B::gated")
            .unwrap()
            .schema
            .entry_node()
            .unwrap()
            .kind,
        "opaque"
    );
    assert_eq!(
        index
            .lift("via_trait")
            .unwrap()
            .schema
            .entry_node()
            .unwrap()
            .kind,
        "opaque"
    );
    let gated = index.lift("via_cfg").unwrap();
    assert_eq!(gated.schema.entry_node().unwrap().kind, "opaque");
}

#[test]
fn duplicate_conditional_impls_do_not_pick_a_winner() {
    let src = r#"
pub struct A;
#[cfg(feature = "x")] impl A { pub fn f(x: u32) -> u32 { x } }
#[cfg(not(feature = "x"))] impl A { pub fn f(x: u32) -> u32 { x + 1 } }
pub fn run(x: u32) -> u32 { A::f(x) }
"#;
    let fs = files(src);
    let index = Index::new(&fs);
    assert!(index.lift("A::f").is_err());
    assert_eq!(
        index.lift("run").unwrap().schema.entry_node().unwrap().kind,
        "opaque"
    );
}

#[test]
fn shared_receiver_projects_declared_scalar_fields() {
    let src = r#"
pub struct A { n: u32, enabled: bool }
impl A {
    fn add(x: u32) -> u32 { x + 1 }
    pub fn f(&self, x: u32) -> u32 {
        let n = self.n;
        if self.enabled { Self::add(n + x) } else { n }
    }
}
"#;
    let r = lift(&files(src), "A::f").unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let node = r.schema.entry_node().unwrap();
    assert_eq!(node.kind, "pure");
    assert_eq!(
        node.inputs
            .iter()
            .map(|p| (p.id.as_str(), p.ty.as_str()))
            .collect::<Vec<_>>(),
        [("self.n", "u32"), ("self.enabled", "bool"), ("x", "u32")]
    );
    assert_eq!(node.callees(), ["A::add"]);
    let sym = r.symbols.iter().find(|s| s.id == "A::f").unwrap();
    assert_eq!(sym.owner.as_deref(), Some("A"));
    let fields = &sym.receiver.as_ref().unwrap().fields;
    assert_eq!(fields[0].name, "n");
    assert_eq!(fields[0].ty, "u32");
    assert_eq!(fields[0].port, "self.n");
    assert_eq!(&src[fields[0].span.start..fields[0].span.end], "n: u32");
    let loc = r.locations.iter().find(|l| l.node == "A::f").unwrap();
    assert_eq!(loc.parameters[0].start, fields[0].span.start);
}

#[test]
fn receiver_effects_aliases_and_conditional_fields_are_opaque() {
    let src = r#"
pub struct A { n: u32 }
impl A {
    pub fn mutate(&mut self) -> u32 { self.n += 1; self.n }
    pub fn call(&self) -> u32 { self.mutate() }
    pub fn alias(&self) -> u32 { let x = &self.n; *x }
    pub fn explicit(self: &Self) -> u32 { self.n }
}

pub struct B { #[cfg(feature = "x")] n: u32 }
impl B { pub fn f(&self) -> u32 { self.n } }
pub struct C<T> { n: T }
impl<T> C<T> { pub fn f(&self) -> u32 { 1 } }
"#;
    let fs = files(src);
    let index = Index::new(&fs);
    for id in ["A::mutate", "A::call", "A::alias", "A::explicit", "B::f"] {
        let r = index.lift(id).unwrap();
        assert_eq!(r.schema.entry_node().unwrap().kind, "opaque", "{id}");
    }
    assert!(index.lift("C::f").is_err());
}

#[test]
fn aliases_and_local_items_do_not_mislink_associated_calls() {
    let src = r#"
mod m {
    pub struct A;
    impl A { pub fn f(x: u32) -> u32 { x } }
}
use crate::m::A as Alias;
pub fn via_alias(x: u32) -> u32 { Alias::f(x) }
pub fn shadow(x: u32) -> u32 {
    struct Alias;
    impl Alias { fn f(x: u32) -> u32 { x + 1 } }
    Alias::f(x)
}
"#;
    let r = lift(&files(src), "via_alias").unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.schema.entry_node().unwrap().callees(), ["m::A::f"]);
    let r = lift(&files(src), "shadow").unwrap();
    assert_eq!(r.schema.entry_node().unwrap().kind, "opaque");
    let sym = r.symbols.iter().find(|s| s.id == "shadow").unwrap();
    assert!(
        sym.references
            .iter()
            .find(|r| r.spelling == "Alias::f")
            .unwrap()
            .target
            .is_none()
    );
}

#[test]
fn shadowed_field_types_and_qualified_values_are_not_projected() {
    let src = r#"
mod m {
    type u32 = u64;
    pub struct A { n: u32 }
    impl A { pub fn f(&self) -> u32 { self.n } }
}
pub struct B;
impl B { const N: u64 = 2; }
pub fn qualified() -> u64 { <B>::N }
"#;
    let fs = files(src);
    let index = Index::new(&fs);
    for id in ["m::A::f", "qualified"] {
        assert_eq!(
            index.lift(id).unwrap().schema.entry_node().unwrap().kind,
            "opaque"
        );
    }
}

#[test]
fn nested_unqualified_imports_do_not_bind_to_the_crate_root() {
    let src = r#"
mod a {
    pub struct A;
    impl A { pub fn f(x: u32) -> u32 { x } }
}
mod nested {
    mod a {
        pub struct A;
        impl A { pub fn f(x: u32) -> u32 { x + 1 } }
    }
    use a::A as Alias;
    pub fn run(x: u32) -> u32 { Alias::f(x) }
}
"#;
    let r = lift(&files(src), "nested::run").unwrap();
    assert_eq!(r.schema.entry_node().unwrap().kind, "opaque");
    let symbol = r.symbols.iter().find(|s| s.id == "nested::run").unwrap();
    assert!(symbol.references[0].target.is_none());
}

#[test]
fn conditional_custom_derive_keeps_source_projection_opaque() {
    let src = r#"
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct RxDroppedCount {
    pub(in crate::m) software_channel: u32,
    pub(in crate::m) hardware_fifo: u32,
}
impl RxDroppedCount {
    pub fn total(&self) -> u32 { self.software_channel + self.hardware_fifo }
}
"#;
    let r = lift(&files(src), "RxDroppedCount::total").unwrap();
    assert_eq!(r.schema.entry_node().unwrap().kind, "opaque");
    let symbol = r
        .symbols
        .iter()
        .find(|s| s.id == "RxDroppedCount::total")
        .unwrap();
    assert_eq!(symbol.receiver.as_ref().unwrap().fields.len(), 2);
}
