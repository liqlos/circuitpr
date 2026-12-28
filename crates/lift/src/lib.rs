//! Source indexing and conservative extraction of Rust scalar functions.
//! Source spans use UTF-8 byte offsets. Unsupported syntax remains diagnostic.
mod path;
use anyhow::{Result, anyhow};
use circuit_model::{
    Binding, Expr, FileMap, Implementation, Mode, Node, Output, Port, RecordArgument, Schema,
    SourceSpan, Value,
};
pub use path::{ExprPath, pack_paths};
use proc_macro2::{LineColumn, Span};
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use syn::{BinOp, Expr as SExpr, Item, Type};

fn grow<T>(f: impl FnOnce() -> T) -> T {
    stacker::maybe_grow(256 * 1024, 2 * 1024 * 1024, f)
}

// syn and its visitors recurse internally. Reserve a stack based on the
// nesting of the source before entering them, where we cannot grow it.
fn with_source_stack<T>(size: usize, f: impl FnOnce() -> T) -> T {
    if stacker::remaining_stack().is_some_and(|remaining| remaining >= size) {
        f()
    } else {
        stacker::grow(size, f)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Symbol {
    pub id: String,
    pub file: String,
    #[serde(default)]
    pub crate_root: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub crate_prefix: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_path: Option<String>,
    #[serde(default)]
    pub conditional: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver: Option<ReceiverProjection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<RecordArgument>,
    pub span: SourceSpan,
    #[serde(default)]
    pub references: Vec<Reference>,
}
impl Symbol {
    pub fn record_inputs(&self) -> impl Iterator<Item = (usize, &RecordArgument)> {
        let mut fields = self.receiver.as_ref().map_or(0, |r| r.fields.len());
        let receiver = usize::from(self.receiver.is_some());
        self.records.iter().enumerate().map(move |(prior, a)| {
            let start = fields + (a.index - receiver - prior);
            fields += a.fields.len();
            (start, a)
        })
    }

    pub fn in_crate(&self) -> &str {
        self.id
            .strip_prefix(&self.crate_prefix)
            .and_then(|s| s.strip_prefix("::"))
            .unwrap_or(&self.id)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReceiverProjection {
    #[serde(default)]
    pub by_value: bool,
    #[serde(default)]
    pub mutable: bool,
    pub fields: Vec<ReceiverField>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReceiverField {
    pub name: String,
    pub ty: String,
    pub port: String,
    pub span: SourceSpan,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reference {
    pub spelling: String,
    pub target: Option<String>,
    pub span: SourceSpan,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Location {
    pub node: String,
    pub function: SourceSpan,
    pub body: SourceSpan,
    pub parameters: Vec<SourceSpan>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExprLocation {
    pub node: String,
    pub binding: String,
    pub path: ExprPath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    pub whole: SourceSpan,
    pub operator: Option<SourceSpan>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub node: String,
    pub message: String,
    pub span: SourceSpan,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lifted {
    pub schema: Schema,
    pub symbols: Vec<Symbol>,
    pub locations: Vec<Location>,
    pub expressions: Vec<ExprLocation>,
    pub diagnostics: Vec<Diagnostic>,
}

const LOOP_SUMMARY: &str = "Unsigned countdown summary:";

/// Summaries describe the whole loop, so source edits need a separate mapping.
pub fn has_loop_summary(node: &Node) -> bool {
    node.note
        .as_ref()
        .is_some_and(|note| note.contains(LOOP_SUMMARY))
}

struct Source<'a> {
    file: &'a str,
    text: &'a str,
    lines: Vec<usize>,
}
impl<'a> Source<'a> {
    fn new(file: &'a str, text: &'a str) -> Self {
        let mut lines = vec![0];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                lines.push(i + 1);
            }
        }
        Self { file, text, lines }
    }
    fn offset(&self, p: LineColumn) -> usize {
        let base = self
            .lines
            .get(p.line.saturating_sub(1))
            .copied()
            .unwrap_or(self.text.len());
        // proc_macro2 columns count characters, not UTF-8 bytes.
        let tail = &self.text[base..];
        base + tail
            .char_indices()
            .nth(p.column)
            .map_or_else(|| tail.len(), |(i, _)| i)
    }
    fn span(&self, s: Span) -> SourceSpan {
        let a = s.start();
        let b = s.end();
        SourceSpan {
            file: self.file.into(),
            start: self.offset(a),
            end: self.offset(b),
            line: a.line,
            end_line: b.line,
            column: a.column + 1,
        }
    }
}
struct Function<'a> {
    src: usize,
    id: String,
    item: syn::ItemFn,
    conditional: bool,
    owner: Option<String>,
    receiver_fields: Option<Vec<syn::Field>>,
    _life: std::marker::PhantomData<&'a ()>,
}
fn join_scope(scope: &str, name: &str) -> String {
    if scope.is_empty() {
        name.to_owned()
    } else {
        format!("{scope}::{name}")
    }
}

fn is_conditional(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        !a.path().is_ident("doc")
            && !a.path().is_ident("allow")
            && !a.path().is_ident("warn")
            && !a.path().is_ident("deny")
            && !a.path().is_ident("forbid")
            && !(matches!(a.style, syn::AttrStyle::Inner(_)) && a.path().is_ident("no_std"))
    })
}
#[derive(Default)]
struct SignificantAttributes(Option<Span>);
impl<'ast> syn::visit::Visit<'ast> for SignificantAttributes {
    fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
        if is_conditional(std::slice::from_ref(attr)) && self.0.is_none() {
            self.0 = Some(attr.span());
        }
    }
}

fn significant_in(visit: impl FnOnce(&mut SignificantAttributes)) -> Option<Span> {
    let mut attrs = SignificantAttributes::default();
    visit(&mut attrs);
    attrs.0
}

fn gather_shadowed_scopes(items: &[Item], scope: &str, out: &mut BTreeSet<String>) {
    fn use_names(
        tree: &syn::UseTree,
        prefix: Option<&syn::Ident>,
        names: &mut Vec<String>,
        glob: &mut bool,
    ) {
        match tree {
            syn::UseTree::Path(p) => use_names(&p.tree, Some(&p.ident), names, glob),
            syn::UseTree::Name(n) => {
                if n.ident == "self" {
                    if let Some(prefix) = prefix {
                        names.push(prefix.to_string());
                    } else {
                        *glob = true;
                    }
                } else {
                    names.push(n.ident.to_string());
                }
            }
            syn::UseTree::Rename(r) => names.push(r.rename.to_string()),
            syn::UseTree::Group(g) => {
                for t in &g.items {
                    use_names(t, prefix, names, glob);
                }
            }
            syn::UseTree::Glob(_) => *glob = true,
        }
    }
    fn sensitive(name: &str) -> bool {
        matches!(
            name,
            "bool"
                | "u8"
                | "u16"
                | "u32"
                | "u64"
                | "i8"
                | "i16"
                | "i32"
                | "i64"
                | "std"
                | "core"
                | "TryFrom"
                | "Clone"
                | "Copy"
                | "Debug"
                | "Default"
                | "Eq"
                | "PartialEq"
                | "Ord"
                | "PartialOrd"
                | "Hash"
        )
    }
    fn item_attributes(item: &Item) -> &[syn::Attribute] {
        match item {
            Item::Const(i) => &i.attrs,
            Item::Enum(i) => &i.attrs,
            Item::ExternCrate(i) => &i.attrs,
            Item::Fn(i) => &i.attrs,
            Item::ForeignMod(i) => &i.attrs,
            Item::Impl(i) => &i.attrs,
            Item::Macro(i) => &i.attrs,
            Item::Mod(i) => &i.attrs,
            Item::Static(i) => &i.attrs,
            Item::Struct(i) => &i.attrs,
            Item::Trait(i) => &i.attrs,
            Item::TraitAlias(i) => &i.attrs,
            Item::Type(i) => &i.attrs,
            Item::Union(i) => &i.attrs,
            Item::Use(i) => &i.attrs,
            _ => &[],
        }
    }
    fn may_expand_items(attr: &syn::Attribute) -> bool {
        let p = attr.path();
        if p.is_ident("derive") {
            let parser = syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated;
            return attr.parse_args_with(parser).map_or(true, |paths| {
                paths.iter().any(|p| {
                    ![
                        "Clone",
                        "Copy",
                        "Debug",
                        "Default",
                        "Eq",
                        "PartialEq",
                        "Ord",
                        "PartialOrd",
                        "Hash",
                    ]
                    .iter()
                    .any(|name| p.is_ident(name))
                })
            });
        }
        ![
            "doc",
            "allow",
            "warn",
            "deny",
            "forbid",
            "cfg",
            "inline",
            "must_use",
            "cold",
            "track_caller",
            "deprecated",
            "repr",
            "non_exhaustive",
            "test",
            "macro_export",
            "automatically_derived",
            "path",
        ]
        .iter()
        .any(|name| p.is_ident(name))
    }
    for item in items {
        if item_attributes(item).iter().any(may_expand_items) {
            out.insert(scope.into());
        }
        let mut names = Vec::new();
        let mut glob = false;
        match item {
            Item::Type(t) => names.push(t.ident.to_string()),
            Item::Struct(t) => names.push(t.ident.to_string()),
            Item::Enum(t) => names.push(t.ident.to_string()),
            Item::Union(t) => names.push(t.ident.to_string()),
            Item::Trait(t) => names.push(t.ident.to_string()),
            Item::TraitAlias(t) => names.push(t.ident.to_string()),
            Item::Mod(m) => {
                names.push(m.ident.to_string());
                if let Some((_, items)) = &m.content {
                    gather_shadowed_scopes(items, &join_scope(scope, &m.ident.to_string()), out);
                }
            }
            Item::ExternCrate(e) => {
                names.push(e.rename.as_ref().map_or(&e.ident, |(_, n)| n).to_string())
            }
            Item::Use(u) => {
                use_names(&u.tree, None, &mut names, &mut glob);
                // Conditional imports can change resolution even if their names are not primitives.
                if is_conditional(&u.attrs) {
                    out.insert(scope.into());
                }
            }
            Item::Macro(m) if m.ident.is_none() => glob = true,
            _ => {}
        }
        if glob || names.iter().any(|n| sensitive(n)) {
            out.insert(scope.into());
        }
    }
}
fn plain_type_attributes(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().all(|a| {
        let p = a.path();
        if p.is_ident("derive") {
            let parse = syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated;
            return a.parse_args_with(parse).is_ok_and(|paths| {
                paths.iter().all(|p| {
                    [
                        "Clone",
                        "Copy",
                        "Debug",
                        "Default",
                        "Eq",
                        "PartialEq",
                        "Ord",
                        "PartialOrd",
                        "Hash",
                    ]
                    .iter()
                    .any(|name| p.is_ident(name))
                })
            });
        }
        ["doc", "allow", "warn", "deny", "forbid", "repr"]
            .iter()
            .any(|name| p.is_ident(name))
    })
}

fn gather<'a>(
    items: &[Item],
    prefix: &str,
    src: usize,
    conditional: bool,
    out: &mut Vec<Function<'a>>,
) {
    for item in items {
        match item {
            Item::Fn(f) => {
                let name = f.sig.ident.to_string();
                let id = if prefix.is_empty() {
                    name
                } else {
                    format!("{prefix}::{name}")
                };
                let conditional = conditional
                    || f.attrs.iter().any(|a| {
                        a.path().is_ident("cfg")
                            || a.path().is_ident("cfg_attr")
                            || a.path().is_ident("test")
                            || a.path().is_ident("proc_macro_attribute")
                    });
                out.push(Function {
                    src,
                    id,
                    item: f.clone(),
                    conditional,
                    owner: None,
                    receiver_fields: None,
                    _life: std::marker::PhantomData,
                });
            }
            Item::Impl(i)
                if i.trait_.is_none()
                    && i.generics.params.is_empty()
                    && i.generics.where_clause.is_none() =>
            {
                let Type::Path(t) = i.self_ty.as_ref() else {
                    continue;
                };
                let Some(owner) = t.path.get_ident().filter(|_| t.qself.is_none()) else {
                    continue;
                };
                // Resolve only a type declared in this module. Aliases, imports,
                // generic types and trait impls require compiler name resolution.
                let declarations: Vec<_> = items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Struct(s) if s.ident == *owner => Some((&s.generics, &s.attrs)),
                        Item::Enum(e) if e.ident == *owner => Some((&e.generics, &e.attrs)),
                        _ => None,
                    })
                    .collect();
                let [(generics, attrs)] = declarations.as_slice() else {
                    continue;
                };
                if !generics.params.is_empty() || generics.where_clause.is_some() {
                    continue;
                }
                let owner = join_scope(prefix, &owner.to_string());
                let conditional =
                    conditional || is_conditional(&i.attrs) || !plain_type_attributes(attrs);
                for item in &i.items {
                    let syn::ImplItem::Fn(f) = item else { continue };
                    let item = syn::ItemFn {
                        attrs: f.attrs.clone(),
                        vis: f.vis.clone(),
                        sig: f.sig.clone(),
                        block: Box::new(f.block.clone()),
                    };
                    let receiver_fields = match f.sig.inputs.first() {
                        Some(syn::FnArg::Receiver(r))
                            if r.reference.as_ref().is_none_or(|(_, life)| life.is_none())
                                && (r.mutability.is_none() || r.reference.is_some())
                                && r.colon_token.is_none() =>
                        {
                            items.iter().find_map(|item| match item {
                                Item::Struct(s) if s.ident == *t.path.get_ident().unwrap() => {
                                    let syn::Fields::Named(fields) = &s.fields else {
                                        return None;
                                    };
                                    let mut names = BTreeSet::new();
                                    fields
                                        .named
                                        .iter()
                                        .all(|f| {
                                            f.ident
                                                .as_ref()
                                                .is_some_and(|n| names.insert(n.to_string()))
                                                && !is_conditional(&f.attrs)
                                                && ty(&f.ty).is_some()
                                        })
                                        .then(|| fields.named.iter().cloned().collect::<Vec<_>>())
                                }
                                _ => None,
                            })
                        }
                        _ => None,
                    };
                    out.push(Function {
                        src,
                        id: join_scope(&owner, &f.sig.ident.to_string()),
                        conditional: conditional
                            || f.defaultness.is_some()
                            || f.attrs.iter().any(|a| {
                                a.path().is_ident("cfg")
                                    || a.path().is_ident("cfg_attr")
                                    || a.path().is_ident("test")
                                    || a.path().is_ident("proc_macro_attribute")
                            }),
                        owner: Some(owner.clone()),
                        receiver_fields,
                        item,
                        _life: std::marker::PhantomData,
                    });
                }
            }
            Item::Mod(m) => {
                if let Some((_, items)) = &m.content {
                    let name = m.ident.to_string();
                    let next = if prefix.is_empty() {
                        name
                    } else {
                        format!("{prefix}::{name}")
                    };
                    gather(
                        items,
                        &next,
                        src,
                        conditional || is_conditional(&m.attrs),
                        out,
                    );
                }
            }
            _ => {}
        }
    }
}
fn gather_aliases(items: &[Item], scope: &str, root: &str, out: &mut BTreeMap<String, String>) {
    fn tree(
        t: &syn::UseTree,
        prefix: &str,
        scope: &str,
        root: &str,
        out: &mut BTreeMap<String, String>,
    ) {
        let join = |a: &str, b: &str| {
            if a.is_empty() {
                b.to_owned()
            } else {
                format!("{a}::{b}")
            }
        };
        match t {
            syn::UseTree::Path(p) => tree(
                &p.tree,
                &join(prefix, &p.ident.to_string()),
                scope,
                root,
                out,
            ),
            syn::UseTree::Group(g) => {
                for x in &g.items {
                    tree(x, prefix, scope, root, out)
                }
            }
            syn::UseTree::Name(n) => {
                let name = n.ident.to_string();
                let target = if name == "self" {
                    prefix.into()
                } else {
                    join(prefix, &name)
                };
                let alias = if name == "self" {
                    prefix.rsplit("::").next().unwrap_or(prefix)
                } else {
                    &name
                };
                out.insert(join(scope, alias), absolute_use(&target, scope, root));
            }
            syn::UseTree::Rename(r) => {
                out.insert(
                    join(scope, &r.rename.to_string()),
                    absolute_use(&join(prefix, &r.ident.to_string()), scope, root),
                );
            }
            syn::UseTree::Glob(_) => {}
        }
    }
    fn absolute_use(s: &str, scope: &str, root: &str) -> String {
        if let Some(s) = s.strip_prefix("crate::") {
            return join_scope(root, s);
        }
        if let Some(s) = s.strip_prefix("self::") {
            return if scope.is_empty() {
                s.into()
            } else {
                format!("{scope}::{s}")
            };
        }
        let mut scope = scope;
        let mut s = s;
        let mut relative = false;
        while let Some(rest) = s.strip_prefix("super::") {
            if scope == root {
                return "__unresolved_super".into();
            }
            relative = true;
            scope = scope.rsplit_once("::").map_or("", |(p, _)| p);
            s = rest;
        }
        if !relative && scope != root {
            // An unqualified use can refer to a local module or an extern
            // prelude item; its meaning also depends on the Rust edition.
            return "!unresolved_import".into();
        }
        join_scope(if relative { scope } else { root }, s)
    }
    for item in items {
        match item {
            Item::Use(u)
                if u.attrs
                    .iter()
                    .all(|a| a.path().is_ident("doc") || a.path().is_ident("allow")) =>
            {
                tree(&u.tree, "", scope, root, out)
            }
            Item::Mod(m)
                if m.attrs
                    .iter()
                    .all(|a| a.path().is_ident("doc") || a.path().is_ident("allow")) =>
            {
                if let Some((_, items)) = &m.content {
                    let name = if scope.is_empty() {
                        m.ident.to_string()
                    } else {
                        format!("{scope}::{}", m.ident)
                    };
                    gather_aliases(items, &name, root, out);
                }
            }
            _ => {}
        }
    }
}
// A type in a private module can be called from an external native harness
// via a public re-export. The definition path remains the only MIR identity.
fn gather_exports(items: &[Item], scope: &str, root: &str, out: &mut BTreeMap<String, String>) {
    let local = scope
        .strip_prefix(root)
        .unwrap_or(scope)
        .trim_start_matches("::");
    for item in items {
        match item {
            Item::Use(u) if matches!(u.vis, syn::Visibility::Public(_)) => {
                let syn::UseTree::Path(p) = &u.tree else {
                    continue;
                };
                if u.leading_colon.is_some() || !items.iter().any(|m| {
                    matches!(m, Item::Mod(m) if m.ident == p.ident && !is_conditional(&m.attrs))
                }) {
                    continue;
                }
                let mut names = BTreeMap::new();
                gather_aliases(std::slice::from_ref(item), "", "", &mut names);
                for (alias, target) in names {
                    out.insert(join_scope(scope, &target), join_scope(local, &alias));
                }
            }
            Item::Mod(m) if !is_conditional(&m.attrs) => {
                if let Some((_, inner)) = &m.content {
                    gather_exports(inner, &join_scope(scope, &m.ident.to_string()), root, out);
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct RecordIndex {
    imports: BTreeMap<String, String>,
    layouts: BTreeMap<String, (String, Option<Vec<Port>>)>,
    conditional_modules: BTreeSet<String>,
}

impl RecordIndex {
    fn fields(s: &syn::ItemStruct) -> Option<Vec<Port>> {
        fn inert(a: &syn::Attribute) -> bool {
            if a.path().is_ident("cfg_attr") {
                return a
                    .parse_args_with(
                        syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
                    )
                    .is_ok_and(|v| {
                        v.len() > 1 && v.iter().skip(1).all(|m| m.path().is_ident("derive"))
                    });
            }
            !is_conditional(std::slice::from_ref(a))
                || a.path().is_ident("derive")
                || a.path().is_ident("repr")
        }
        if !s.generics.params.is_empty()
            || s.generics.where_clause.is_some()
            || s.fields.is_empty()
            || !s.attrs.iter().all(inert)
        {
            return None;
        }
        s.fields
            .iter()
            .map(|field| {
                if is_conditional(&field.attrs) {
                    return None;
                }
                Some(Port::new(field.ident.as_ref()?.to_string(), ty(&field.ty)?))
            })
            .collect()
    }

    fn declarations(&mut self, items: &[Item], scope: &str, root: &str) {
        for item in items {
            match item {
                Item::Mod(m) => {
                    let child = join_scope(scope, &m.ident.to_string());
                    if is_conditional(&m.attrs) {
                        self.conditional_modules.insert(child);
                    } else if let Some((_, inner)) = &m.content {
                        self.declarations(inner, &child, root);
                    }
                }
                Item::Struct(s) => {
                    let path = join_scope(scope, &s.ident.to_string());
                    self.layouts
                        .entry(path)
                        .and_modify(|x| x.1 = None)
                        .or_insert_with(|| (root.into(), Self::fields(s)));
                }
                _ => {}
            }
        }
    }

    fn arguments(
        &self,
        f: &Function<'_>,
        exports: &BTreeMap<String, String>,
        reexports: &BTreeMap<String, String>,
    ) -> Vec<RecordArgument> {
        let Some(owner) = &f.owner else { return vec![] };
        let scope = owner.rsplit_once("::").map_or("", |(p, _)| p);
        f.item
            .sig
            .inputs
            .iter()
            .enumerate()
            .filter_map(|(index, arg)| {
                let syn::FnArg::Typed(p) = arg else {
                    return None;
                };
                let syn::Pat::Ident(param) = p.pat.as_ref() else {
                    return None;
                };
                let Type::Path(t) = p.ty.as_ref() else {
                    return None;
                };
                let ty = t
                    .path
                    .get_ident()
                    .filter(|_| t.qself.is_none())?
                    .to_string();
                let local = if ty == "Self" {
                    owner.clone()
                } else {
                    join_scope(scope, &ty)
                };
                let imported = self.imports.get(&local).unwrap_or(&local);
                let path = reexports.get(imported).unwrap_or(imported);
                let (root, fields) = self.layouts.get(path)?;
                let fields = fields.as_ref()?;
                let mut scope = path.as_str();
                while let Some((parent, _)) = scope.rsplit_once("::") {
                    if self.conditional_modules.contains(parent) {
                        return None;
                    }
                    scope = parent;
                }
                let local_path = path.strip_prefix(root)?.trim_start_matches("::");
                Some(RecordArgument {
                    index,
                    name: param.ident.to_string(),
                    path: local_path.into(),
                    native_path: exports
                        .get(path)
                        .cloned()
                        .unwrap_or_else(|| local_path.into()),
                    fields: fields.clone(),
                })
            })
            .collect()
    }
}

fn gather_constants(items: &[Item], prefix: &str, out: &mut BTreeMap<String, (syn::Expr, String)>) {
    for item in items {
        match item {
            Item::Const(c)
                if c.attrs
                    .iter()
                    .all(|a| a.path().is_ident("doc") || a.path().is_ident("allow"))
                    && significant_in(|v| syn::visit::Visit::visit_item_const(v, c)).is_none() =>
            {
                if let Some(t) = ty(&c.ty) {
                    let name = if prefix.is_empty() {
                        c.ident.to_string()
                    } else {
                        format!("{prefix}::{}", c.ident)
                    };
                    out.insert(name, ((*c.expr).clone(), t));
                }
            }
            Item::Mod(m)
                if m.attrs
                    .iter()
                    .all(|a| a.path().is_ident("doc") || a.path().is_ident("allow")) =>
            {
                if let Some((_, items)) = &m.content {
                    let next = if prefix.is_empty() {
                        m.ident.to_string()
                    } else {
                        format!("{prefix}::{}", m.ident)
                    };
                    gather_constants(items, &next, out);
                }
            }
            _ => {}
        }
    }
}
fn ty(t: &Type) -> Option<String> {
    match t {
        Type::Path(p)
            if p.qself.is_none()
                && p.path.leading_colon.is_none()
                && p.path.segments.len() == 1
                && p.path.segments[0].arguments.is_empty() =>
        {
            let s = p.path.segments[0].ident.to_string();
            if matches!(
                s.as_str(),
                "bool" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64"
            ) {
                Some(s)
            } else {
                None
            }
        }
        _ => None,
    }
}
fn returns(r: &syn::ReturnType) -> Option<Vec<String>> {
    let syn::ReturnType::Type(_, t) = r else {
        return Some(vec![]);
    };
    if let Type::Tuple(t) = t.as_ref() {
        t.elems.iter().map(ty).collect()
    } else {
        Some(vec![ty(t)?])
    }
}
fn value(l: &syn::LitInt, expected: Option<&str>) -> Result<Expr> {
    let t = if l.suffix().is_empty() {
        expected.unwrap_or("i32")
    } else {
        l.suffix()
    };
    let x = l.base10_parse::<i128>()?;
    let v = Value::integer(t, x).ok_or_else(|| anyhow!("integer {x} outside {t}"))?;
    Ok(Expr::Val(v))
}
fn resolve_name(
    current: &str,
    parent: &str,
    name: &str,
    symbols: &BTreeSet<String>,
    roots: &BTreeMap<String, String>,
) -> Option<String> {
    if let Some(root) = name.strip_prefix("crate::") {
        let full = join_scope(roots.get(current).map_or("", String::as_str), root);
        return symbols.contains(&full).then_some(full);
    }
    let (mut scope, mut n) = (parent, name);
    if let Some(rest) = n.strip_prefix("self::") {
        n = rest;
    }
    while let Some(rest) = n.strip_prefix("super::") {
        if scope == roots.get(current).map_or("", String::as_str) {
            return None;
        }
        scope = scope.rsplit_once("::").map_or("", |(p, _)| p);
        n = rest;
    }
    let local = if scope.is_empty() {
        n.into()
    } else {
        format!("{scope}::{n}")
    };
    if symbols.contains(&local) {
        return Some(local);
    }
    None
}

fn resolve_alias(
    current: &str,
    name: &str,
    ids: &BTreeSet<String>,
    aliases: &BTreeMap<String, String>,
    roots: &BTreeMap<String, String>,
    owners: &BTreeMap<String, String>,
) -> Option<String> {
    let owner = owners.get(current);
    let parent = match owner {
        Some(owner) => owner.rsplit_once("::").map_or("", |(p, _)| p),
        None => current.rsplit_once("::").map_or("", |(p, _)| p),
    };
    if let Some(method) = name.strip_prefix("Self::") {
        let full = join_scope(owner?, method);
        return ids.contains(&full).then_some(full);
    }
    if !name.starts_with("crate::") && !name.starts_with("self::") && !name.starts_with("super::") {
        let (first, tail) = name.split_once("::").unwrap_or((name, ""));
        let key = if parent.is_empty() {
            first.into()
        } else {
            format!("{parent}::{first}")
        };
        if let Some(target) = aliases.get(&key) {
            let full = if tail.is_empty() {
                target.clone()
            } else {
                format!("{target}::{tail}")
            };
            return ids.contains(&full).then_some(full);
        }
    }
    resolve_name(current, parent, name, ids, roots)
}
struct References<'a, 'b> {
    source: &'a Source<'b>,
    current: &'a str,
    symbols: &'a BTreeSet<String>,
    aliases: &'a BTreeMap<String, String>,
    roots: &'a BTreeMap<String, String>,
    owners: &'a BTreeMap<String, String>,
    locals: BTreeSet<String>,
    out: Vec<Reference>,
}
impl<'ast> syn::visit::Visit<'ast> for References<'_, '_> {
    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        if let SExpr::Path(p) = c.func.as_ref() {
            let spelling = p.path.to_token_stream().to_string().replace(' ', "");
            self.out.push(Reference {
                target: if p.qself.is_some()
                    || p.path.leading_colon.is_some()
                    || self.locals.contains("*")
                    || self
                        .locals
                        .contains(spelling.split("::").next().unwrap_or(""))
                {
                    None
                } else {
                    resolve_alias(
                        self.current,
                        &spelling,
                        self.symbols,
                        self.aliases,
                        self.roots,
                        self.owners,
                    )
                },
                spelling,
                span: self.source.span(p.span()),
            });
        }
        syn::visit::visit_expr_call(self, c);
    }
    fn visit_expr_method_call(&mut self, m: &'ast syn::ExprMethodCall) {
        self.out.push(Reference {
            target: None,
            spelling: m.method.to_string(),
            span: self.source.span(m.method.span()),
        });
        syn::visit::visit_expr_method_call(self, m);
    }
}
#[derive(Default)]
struct LocalNames(BTreeSet<String>);
impl<'ast> syn::visit::Visit<'ast> for LocalNames {
    fn visit_pat_ident(&mut self, p: &'ast syn::PatIdent) {
        self.0.insert(p.ident.to_string());
        syn::visit::visit_pat_ident(self, p);
    }
    fn visit_item(&mut self, item: &'ast Item) {
        let name = match item {
            Item::Fn(i) => Some(&i.sig.ident),
            Item::Struct(i) => Some(&i.ident),
            Item::Enum(i) => Some(&i.ident),
            Item::Type(i) => Some(&i.ident),
            Item::Mod(i) => Some(&i.ident),
            Item::Const(i) => Some(&i.ident),
            Item::Static(i) => Some(&i.ident),
            Item::Trait(i) => Some(&i.ident),
            _ => None,
        };
        if let Some(name) = name {
            self.0.insert(name.to_string());
        }
        if matches!(item, Item::Use(_) | Item::Macro(_)) {
            // A local import or macro may introduce names in either namespace.
            self.0.insert("*".into());
        }
        syn::visit::visit_item(self, item);
    }
    fn visit_stmt_macro(&mut self, _: &'ast syn::StmtMacro) {
        self.0.insert("*".into());
    }
}
struct Lower<'a> {
    source: &'a Source<'a>,
    node: String,
    env: BTreeMap<String, String>,
    borrowed: BTreeSet<String>,
    names: BTreeMap<String, String>,
    constants: &'a BTreeMap<String, (syn::Expr, String)>,
    constant_ids: &'a BTreeSet<String>,
    symbols: &'a BTreeSet<String>,
    aliases: &'a BTreeMap<String, String>,
    roots: &'a BTreeMap<String, String>,
    owners: &'a BTreeMap<String, String>,
    signatures: &'a BTreeMap<String, (Vec<String>, Vec<String>)>,
    locations: Vec<ExprLocation>,
    record_expressions: bool,
    binding: String,
    inferred: RefCell<BTreeMap<usize, Option<String>>>,
}
impl Lower<'_> {
    // A countdown has two independent updates. Its guard bounds the number
    // of iterations by MAX / decrement, which also bounds the increment.
    fn countdown(
        &mut self,
        w: &syn::ExprWhile,
        node: &mut Node,
        used: &mut BTreeSet<String>,
    ) -> Option<()> {
        fn ident(e: &SExpr) -> Option<String> {
            let SExpr::Path(p) = e else { return None };
            if !p.attrs.is_empty() || p.qself.is_some() {
                return None;
            }
            Some(p.path.get_ident()?.to_string())
        }
        fn literal(e: &SExpr, ty: &str) -> Option<u128> {
            let SExpr::Lit(l) = e else { return None };
            if !l.attrs.is_empty() {
                return None;
            }
            let syn::Lit::Int(i) = &l.lit else {
                return None;
            };
            if !i.suffix().is_empty() && i.suffix() != ty {
                return None;
            }
            i.base10_parse::<u128>().ok()
        }
        if !w.attrs.is_empty() || w.label.is_some() {
            return None;
        }
        let SExpr::Binary(cond) = w.cond.as_ref() else {
            return None;
        };
        if !cond.attrs.is_empty() || !matches!(cond.op, BinOp::Ge(_)) {
            return None;
        }
        let x = ident(&cond.left)?;
        let ty = self.env.get(&x)?.clone();
        let max = match ty.as_str() {
            "u8" => u8::MAX as u128,
            "u16" => u16::MAX as u128,
            "u32" => u32::MAX as u128,
            "u64" => u64::MAX as u128,
            _ => return None,
        };
        if self.borrowed.contains(&x) {
            return None;
        }
        let d = literal(&cond.right, &ty)?;
        if d == 0 || d > max || w.body.stmts.len() != 2 {
            return None;
        }
        let mut dec = false;
        let mut inc = None;
        for stmt in &w.body.stmts {
            let syn::Stmt::Expr(SExpr::Binary(b), Some(_)) = stmt else {
                return None;
            };
            if !b.attrs.is_empty() {
                return None;
            }
            let name = ident(&b.left)?;
            if matches!(b.op, BinOp::SubAssign(_)) && name == x && !dec {
                if literal(&b.right, &ty)? != d {
                    return None;
                }
                dec = true;
            } else if matches!(b.op, BinOp::AddAssign(_)) && name != x && inc.is_none() {
                if self.env.get(&name)? != &ty || self.borrowed.contains(&name) {
                    return None;
                }
                let k = literal(&b.right, &ty)?;
                if k == 0 || k > max {
                    return None;
                }
                inc = Some((name, k));
            } else {
                return None;
            }
        }
        if !dec {
            return None;
        }
        let (counter, k) = inc?;
        let old_x = self.names.get(&x).cloned().unwrap_or_else(|| x.clone());
        let old_c = self
            .names
            .get(&counter)
            .cloned()
            .unwrap_or_else(|| counter.clone());
        let initial = node.bindings.iter().find(|b| b.id == old_c)?;
        let [Expr::Val(v)] = initial.args.as_slice() else {
            return None;
        };
        if initial.op != "identity" || v.ty() != ty {
            return None;
        }
        let c0 = u128::try_from(v.as_int()?).ok()?;
        if c0.checked_add((max / d).checked_mul(k)?)? > max {
            return None;
        }
        let d = Expr::Val(Value::integer(&ty, d.try_into().ok()?)?);
        let k = Expr::Val(Value::integer(&ty, k.try_into().ok()?)?);
        let mut fresh = |name: &str| {
            let base = format!("{name}_after_loop");
            let mut id = base.clone();
            let mut i = 1;
            while !used.insert(id.clone()) {
                id = format!("{base}_{i}");
                i += 1;
            }
            id
        };
        let new_x = fresh(&x);
        let new_c = fresh(&counter);
        let iterations = Expr::op("div", vec![Expr::var(&old_x), d.clone()]);
        node.bindings.push(Binding::new(
            &new_x,
            Expr::op("rem", vec![Expr::var(&old_x), d]),
        ));
        node.bindings.push(Binding::new(
            &new_c,
            Expr::op(
                "add_exact",
                vec![
                    Expr::var(&old_c),
                    Expr::op("mul_exact", vec![iterations, k]),
                ],
            ),
        ));
        self.env.insert(new_x.clone(), ty.clone());
        self.env.insert(new_c.clone(), ty);
        self.names.insert(x, new_x);
        self.names.insert(counter, new_c);
        self.inferred.get_mut().clear();
        Some(())
    }

    fn receiver_port(&self, field: &syn::ExprField) -> Option<String> {
        let SExpr::Path(base) = field.base.as_ref() else {
            return None;
        };
        if base.qself.is_some() || !base.path.is_ident("self") {
            return None;
        }
        let syn::Member::Named(name) = &field.member else {
            return None;
        };
        let port = format!("self.{name}");
        self.env.contains_key(&port).then_some(port)
    }
    fn resolve(&self, name: &str) -> Option<String> {
        resolve_alias(
            &self.node,
            name,
            self.symbols,
            self.aliases,
            self.roots,
            self.owners,
        )
    }
    fn infer(&self, e: &SExpr) -> Option<String> {
        let key = std::ptr::from_ref(e) as usize;
        if let Some(t) = self.inferred.borrow().get(&key) {
            return t.clone();
        }
        let t = grow(|| self.infer_inner(e));
        self.inferred.borrow_mut().insert(key, t.clone());
        t
    }
    fn infer_inner(&self, e: &SExpr) -> Option<String> {
        match e {
            SExpr::Path(p) => {
                if p.qself.is_some() || p.path.leading_colon.is_some() {
                    return None;
                }
                let name = p.path.to_token_stream().to_string().replace(' ', "");
                self.env.get(&name).cloned().or_else(|| {
                    let id = resolve_alias(
                        &self.node,
                        &name,
                        self.constant_ids,
                        self.aliases,
                        self.roots,
                        self.owners,
                    )?;
                    Some(self.constants.get(&id)?.1.clone())
                })
            }
            SExpr::Lit(s) => match &s.lit {
                syn::Lit::Int(i) if !i.suffix().is_empty() => Some(i.suffix().into()),
                syn::Lit::Bool(_) => Some("bool".into()),
                syn::Lit::Byte(_) => Some("u8".into()),
                _ => None,
            },
            SExpr::Unary(u) => self.infer(&u.expr),
            SExpr::Match(m) => m.arms.iter().find_map(|a| self.infer(&a.body)),
            SExpr::Paren(p) => self.infer(&p.expr),
            SExpr::Group(p) => self.infer(&p.expr),
            SExpr::Binary(b) => {
                if matches!(
                    b.op,
                    BinOp::Eq(_)
                        | BinOp::Ne(_)
                        | BinOp::Lt(_)
                        | BinOp::Le(_)
                        | BinOp::Gt(_)
                        | BinOp::Ge(_)
                        | BinOp::And(_)
                        | BinOp::Or(_)
                ) {
                    Some("bool".into())
                } else {
                    self.infer(&b.left).or_else(|| self.infer(&b.right))
                }
            }
            SExpr::Cast(c) => ty(&c.ty),
            SExpr::If(i) => {
                let branch = i.then_branch.stmts.first().and_then(|s| match s {
                    syn::Stmt::Expr(e, None) => self.infer(e),
                    _ => None,
                });
                branch
                    .or_else(|| i.else_branch.as_ref().and_then(|(_, e)| self.infer(e)))
                    .or_else(|| match i.cond.as_ref() {
                        SExpr::Binary(b) => self
                            .infer(&b.left)
                            .or_else(|| self.infer(&b.right))
                            .filter(|t| t != "bool"),
                        _ => None,
                    })
            }
            SExpr::MethodCall(m) => self.infer(&m.receiver),
            SExpr::Call(c) => {
                let SExpr::Path(p) = c.func.as_ref() else {
                    return None;
                };
                if p.qself.is_some() || p.path.leading_colon.is_some() {
                    return None;
                }
                let name = p.path.to_token_stream().to_string().replace(' ', "");
                if matches!(
                    name.as_str(),
                    "std::cmp::min" | "core::cmp::min" | "std::cmp::max" | "core::cmp::max"
                ) {
                    return c.args.iter().find_map(|a| self.infer(a));
                }
                let id = self.resolve(&name)?;
                let ret = &self.signatures.get(&id)?.1;
                Some(if ret.len() == 1 {
                    ret[0].clone()
                } else {
                    format!("({})", ret.join(","))
                })
            }
            SExpr::Field(f) => {
                if let Some(port) = self.receiver_port(f) {
                    return self.env.get(&port).cloned();
                }
                let syn::Member::Unnamed(i) = &f.member else {
                    return None;
                };
                let t = self.infer(&f.base)?;
                let fields = t.strip_prefix('(')?.strip_suffix(')')?;
                fields.split(',').nth(i.index as usize).map(str::to_owned)
            }
            _ => None,
        }
    }
    fn lower(&mut self, e: &SExpr, expected: Option<&str>, path: &ExprPath) -> Result<Expr> {
        grow(|| self.inner(e, expected, path))
    }
    fn child(&mut self, e: &SExpr, t: Option<&str>, path: &ExprPath, i: usize) -> Result<Expr> {
        if self.record_expressions {
            self.lower(e, t, &path.child(i))
        } else {
            self.lower(e, t, path)
        }
    }
    fn inner(&mut self, e: &SExpr, expected: Option<&str>, path: &ExprPath) -> Result<Expr> {
        if self.record_expressions {
            let op_span = match e {
                SExpr::Binary(b) => Some(b.op.span()),
                SExpr::Unary(u) => Some(u.op.span()),
                SExpr::Cast(c) => Some(c.as_token.span),
                SExpr::MethodCall(m) => Some(m.method.span()),
                _ => None,
            };
            self.locations.push(ExprLocation {
                node: self.node.clone(),
                binding: self.binding.clone(),
                path: path.clone(),
                parent: None,
                whole: self.source.span(syn::spanned::Spanned::span(e)),
                operator: op_span.map(|s| self.source.span(s)),
            });
        }
        match e {
            SExpr::Lit(l) => match &l.lit {
                syn::Lit::Int(i) => value(i, expected),
                syn::Lit::Bool(b) => Ok(Expr::Val(Value::Bool(b.value))),
                syn::Lit::Byte(b) => Ok(Expr::Val(Value::U8(b.value()))),
                _ => Err(anyhow!("unsupported literal")),
            },
            SExpr::Path(p) => {
                if p.qself.is_some() || p.path.leading_colon.is_some() {
                    return Err(anyhow!(
                        "qualified or external value requires compiler resolution"
                    ));
                }
                let n = p.path.to_token_stream().to_string().replace(' ', "");
                if self.borrowed.contains(&n) {
                    return Err(anyhow!("borrowed value requires explicit dereference"));
                }
                if self.env.contains_key(&n) {
                    return Ok(Expr::var(self.names.get(&n).cloned().unwrap_or(n)));
                }
                if let Some(id) = resolve_alias(
                    &self.node,
                    &n,
                    self.constant_ids,
                    self.aliases,
                    self.roots,
                    self.owners,
                ) {
                    let (v, t) = &self.constants[&id];
                    return match v {
                        SExpr::Lit(l) => match &l.lit {
                            syn::Lit::Int(i) => value(i, Some(t)),
                            syn::Lit::Bool(b) => Ok(Expr::Val(Value::Bool(b.value))),
                            _ => Err(anyhow!("unsupported constant {id}")),
                        },
                        _ => Err(anyhow!("constant {id} requires compiler evaluation")),
                    };
                }
                Err(anyhow!("unresolved value {n}"))
            }
            SExpr::Paren(p) => self.lower(&p.expr, expected, path),
            SExpr::Group(p) => self.lower(&p.expr, expected, path),
            SExpr::Binary(b) => {
                let op = match &b.op {
                    BinOp::Lt(_) => "lt",
                    BinOp::Le(_) => "le",
                    BinOp::Gt(_) => "gt",
                    BinOp::Ge(_) => "ge",
                    BinOp::Eq(_) => "eq",
                    BinOp::Ne(_) => "ne",
                    BinOp::And(_) => "and",
                    BinOp::Or(_) => "or",
                    BinOp::BitAnd(_) => "bitand",
                    BinOp::BitOr(_) => "bitor",
                    BinOp::BitXor(_) => "bitxor",
                    BinOp::Add(_) => "add_exact",
                    BinOp::Sub(_) => "sub_exact",
                    BinOp::Mul(_) => "mul_exact",
                    BinOp::Div(_) => "div",
                    BinOp::Rem(_) => "rem",
                    BinOp::Shl(_) => "shl",
                    BinOp::Shr(_) => "shr",
                    _ => return Err(anyhow!("unsupported binary operator")),
                };
                let t = self
                    .infer(&b.left)
                    .or_else(|| self.infer(&b.right))
                    .or_else(|| expected.map(str::to_owned));
                let t = if matches!(op, "and" | "or") {
                    Some("bool".into())
                } else {
                    t
                };
                let l = self.child(&b.left, t.as_deref(), path, 0)?;
                let r = self.child(&b.right, t.as_deref(), path, 1)?;
                Ok(Expr::op(op, vec![l, r]))
            }
            SExpr::Match(m) => {
                // Restrict to a stable scalar scrutinee and literal boolean arms.
                let name = match m.expr.as_ref() {
                    SExpr::Path(p) => {
                        let n = p.path.to_token_stream().to_string().replace(' ', "");
                        if self.borrowed.contains(&n) {
                            return Err(anyhow!("borrowed match requires dereference"));
                        }
                        n
                    }
                    SExpr::Unary(u) if matches!(u.op, syn::UnOp::Deref(_)) => {
                        let SExpr::Path(p) = u.expr.as_ref() else {
                            return Err(anyhow!("unsupported match scrutinee"));
                        };
                        let n = p.path.to_token_stream().to_string().replace(' ', "");
                        if !self.borrowed.contains(&n) {
                            return Err(anyhow!("unsupported match dereference"));
                        }
                        n
                    }
                    _ => return Err(anyhow!("unsupported match scrutinee")),
                };
                let t = self
                    .env
                    .get(&name)
                    .ok_or_else(|| anyhow!("unknown match scrutinee"))?;
                if t != "u8" {
                    return Err(anyhow!("match supports byte scalars only"));
                }
                let var = Expr::var(self.names.get(&name).cloned().unwrap_or(name));
                let mut arms = m.arms.iter().rev();
                let last = arms.next().ok_or_else(|| anyhow!("empty match"))?;
                if !matches!(last.pat, syn::Pat::Wild(_))
                    || last.guard.is_some()
                    || !last.attrs.is_empty()
                {
                    return Err(anyhow!("match requires final wildcard"));
                }
                fn boolean(e: &SExpr) -> Result<Expr> {
                    if let SExpr::Lit(l) = e
                        && let syn::Lit::Bool(b) = &l.lit
                    {
                        return Ok(Expr::Val(Value::Bool(b.value)));
                    }
                    Err(anyhow!("match arms must be boolean literals"))
                }
                fn byte(p: &syn::Pat) -> Result<u8> {
                    if let syn::Pat::Lit(l) = p
                        && let syn::Lit::Byte(b) = &l.lit
                    {
                        return Ok(b.value());
                    }
                    Err(anyhow!("unsupported byte pattern"))
                }
                fn condition(p: &syn::Pat, var: &Expr) -> Result<Expr> {
                    let val = |b| Expr::Val(Value::U8(b));
                    match p {
                        syn::Pat::Lit(_) => Ok(Expr::op("eq", vec![var.clone(), val(byte(p)?)])),
                        syn::Pat::Range(r) => {
                            let bound = |e: &Option<Box<SExpr>>| -> Result<u8> {
                                let Some(e) = e else {
                                    return Err(anyhow!("open byte range"));
                                };
                                let SExpr::Lit(l) = e.as_ref() else {
                                    return Err(anyhow!("nonliteral byte range"));
                                };
                                let syn::Lit::Byte(b) = &l.lit else {
                                    return Err(anyhow!("nonbyte range"));
                                };
                                Ok(b.value())
                            };
                            let lo = bound(&r.start)?;
                            let hi = bound(&r.end)?;
                            let upper = if matches!(r.limits, syn::RangeLimits::Closed(_)) {
                                "le"
                            } else {
                                "lt"
                            };
                            Ok(Expr::op(
                                "and",
                                vec![
                                    Expr::op("ge", vec![var.clone(), val(lo)]),
                                    Expr::op(upper, vec![var.clone(), val(hi)]),
                                ],
                            ))
                        }
                        syn::Pat::Or(o) => {
                            let mut ps = o.cases.iter();
                            let mut c =
                                condition(ps.next().ok_or_else(|| anyhow!("empty pattern"))?, var)?;
                            for p in ps {
                                c = Expr::op("or", vec![c, condition(p, var)?]);
                            }
                            Ok(c)
                        }
                        _ => Err(anyhow!("unsupported byte pattern")),
                    }
                }
                let mut result = boolean(&last.body)?;
                for a in arms {
                    if a.guard.is_some() || !a.attrs.is_empty() {
                        return Err(anyhow!("guarded match"));
                    }
                    result = Expr::op(
                        "if",
                        vec![condition(&a.pat, &var)?, boolean(&a.body)?, result],
                    );
                }
                Ok(result)
            }
            SExpr::If(i) => {
                let c = self.child(&i.cond, Some("bool"), path, 0)?;
                let a = if i.then_branch.stmts.len() == 1 {
                    match &i.then_branch.stmts[0] {
                        syn::Stmt::Expr(x, None) => self.child(x, expected, path, 1)?,
                        _ => return Err(anyhow!("if branch has statements")),
                    }
                } else {
                    return Err(anyhow!("if branch has statements"));
                };
                let (_, b) = i
                    .else_branch
                    .as_ref()
                    .ok_or_else(|| anyhow!("if without else"))?;
                let b = self.child(b, expected, path, 2)?;
                Ok(Expr::op("if", vec![c, a, b]))
            }
            SExpr::Cast(c) => {
                let t = ty(&c.ty).ok_or_else(|| anyhow!("unsupported cast"))?;
                let v = self.child(&c.expr, None, path, 0)?;
                Ok(Expr::op(format!("cast:{t}"), vec![v]))
            }
            SExpr::Unary(u) => {
                if matches!(u.op, syn::UnOp::Deref(_)) {
                    let SExpr::Path(p) = u.expr.as_ref() else {
                        return Err(anyhow!("unsupported dereference"));
                    };
                    let n = p.path.to_token_stream().to_string().replace(' ', "");
                    if !self.borrowed.contains(&n) {
                        return Err(anyhow!("unsupported dereference"));
                    }
                    return Ok(Expr::var(self.names.get(&n).cloned().unwrap_or(n)));
                }
                let op = match u.op {
                    syn::UnOp::Not(_) => "bitnot",
                    syn::UnOp::Neg(_) => "neg_exact",
                    _ => return Err(anyhow!("unsupported unary operation")),
                };
                let op = if op == "bitnot" && self.infer(&u.expr).as_deref() == Some("bool") {
                    "not"
                } else {
                    op
                };
                let v = self.child(&u.expr, expected, path, 0)?;
                Ok(Expr::op(op, vec![v]))
            }
            SExpr::Field(f) => {
                if let Some(port) = self.receiver_port(f) {
                    return Ok(Expr::var(port));
                }
                let syn::Member::Unnamed(i) = &f.member else {
                    return Err(anyhow!("named fields require type resolution"));
                };
                let base = self.child(&f.base, None, path, 0)?;
                Ok(Expr::op(format!("field:{}", i.index), vec![base]))
            }
            SExpr::Tuple(t) => {
                let mut args = Vec::new();
                for (i, x) in t.elems.iter().enumerate() {
                    args.push(self.child(x, None, path, i)?);
                }
                Ok(Expr::op("tuple", args))
            }
            SExpr::Call(c) => {
                let SExpr::Path(p) = c.func.as_ref() else {
                    return Err(anyhow!("dynamic call"));
                };
                if p.qself.is_some() || p.path.leading_colon.is_some() {
                    return Err(anyhow!(
                        "qualified or external call requires compiler resolution"
                    ));
                }
                let name = p.path.to_token_stream().to_string().replace(' ', "");
                if self.env.contains_key(&name) {
                    return Err(anyhow!("dynamic call through local {name}"));
                }
                let op = if name == "std::cmp::min" || name == "core::cmp::min" {
                    "min".into()
                } else if name == "std::cmp::max" || name == "core::cmp::max" {
                    "max".into()
                } else {
                    format!(
                        "call:{}",
                        self.resolve(&name)
                            .ok_or_else(|| anyhow!("unresolved or external call {name}"))?
                    )
                };
                let arg_types = if let Some(id) = op.strip_prefix("call:") {
                    let sig = self
                        .signatures
                        .get(id)
                        .ok_or_else(|| anyhow!("callee {id} has an unsupported signature"))?;
                    if sig.0.len() != c.args.len() {
                        return Err(anyhow!("call arity mismatch"));
                    }
                    Some(sig.0.clone())
                } else {
                    if c.args.len() != 2 {
                        return Err(anyhow!("invalid min/max arity"));
                    }
                    None
                };
                let mut args = Vec::new();
                for (i, x) in c.args.iter().enumerate() {
                    let t = arg_types
                        .as_ref()
                        .and_then(|ts| ts.get(i))
                        .map(String::as_str)
                        .or(expected);
                    args.push(self.child(x, t, path, i)?);
                }
                Ok(Expr::op(op, args))
            }
            SExpr::MethodCall(m) => {
                if m.method == "expect" && m.args.len() == 1 && m.turbofish.is_none() {
                    let Some(SExpr::Lit(msg)) = m.args.first() else {
                        return Err(anyhow!("nonliteral expect"));
                    };
                    let syn::Lit::Str(msg) = &msg.lit else {
                        return Err(anyhow!("nonliteral expect"));
                    };
                    let SExpr::MethodCall(c) = m.receiver.as_ref() else {
                        return Err(anyhow!("unsupported expect"));
                    };
                    if matches!(c.method.to_string().as_str(), "checked_shl" | "checked_shr")
                        && msg.value() == "shift overflow"
                        && c.args.len() == 1
                    {
                        let Some(SExpr::MethodCall(convert)) = c.args.first() else {
                            return Err(anyhow!("invalid checked shift"));
                        };
                        let SExpr::Call(call) = convert.receiver.as_ref() else {
                            return Err(anyhow!("invalid shift conversion"));
                        };
                        let SExpr::Path(p) = call.func.as_ref() else {
                            return Err(anyhow!("invalid shift conversion"));
                        };
                        let Some(SExpr::Lit(text)) = convert.args.first() else {
                            return Err(anyhow!("invalid shift conversion"));
                        };
                        let syn::Lit::Str(text) = &text.lit else {
                            return Err(anyhow!("invalid shift conversion"));
                        };
                        if convert.method != "expect"
                            || convert.args.len() != 1
                            || text.value() != "invalid shift"
                            || p.path.to_token_stream().to_string().replace(' ', "")
                                != "u32::try_from"
                            || call.args.len() != 1
                        {
                            return Err(anyhow!("invalid shift conversion"));
                        }
                        let t = self
                            .infer(&c.receiver)
                            .or_else(|| expected.map(str::to_owned))
                            .ok_or_else(|| anyhow!("unknown shift receiver type"))?;
                        let l = self.child(&c.receiver, Some(&t), path, 0)?;
                        let r = self.child(call.args.first().unwrap(), Some(&t), path, 1)?;
                        let op = if c.method == "checked_shl" {
                            "shl"
                        } else {
                            "shr"
                        };
                        return Ok(Expr::op(op, vec![l, r]));
                    }
                    let op = match (
                        c.method.to_string().as_str(),
                        msg.value().as_str(),
                        c.args.len(),
                    ) {
                        ("checked_add", "arithmetic overflow", 1) => "add_exact",
                        ("checked_sub", "arithmetic overflow", 1) => "sub_exact",
                        ("checked_mul", "arithmetic overflow", 1) => "mul_exact",
                        ("checked_neg", "negation overflow", 0) => "neg_exact",
                        ("checked_div", "division by zero or overflow", 1) => "div",
                        ("checked_rem", "division by zero or overflow", 1) => "rem",
                        _ => return Err(anyhow!("unsupported checked operation or failure")),
                    };
                    let t = self
                        .infer(&c.receiver)
                        .ok_or_else(|| anyhow!("unknown checked receiver type"))?;
                    if !matches!(
                        t.as_str(),
                        "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64"
                    ) {
                        return Err(anyhow!("checked receiver is not an integer"));
                    }
                    let mut args = vec![self.child(&c.receiver, Some(&t), path, 0)?];
                    for (i, x) in c.args.iter().enumerate() {
                        args.push(self.child(x, Some(&t), path, i + 1)?);
                    }
                    return Ok(Expr::op(op, args));
                }
                if m.turbofish.is_some() {
                    return Err(anyhow!("generic method call"));
                }
                let name = m.method.to_string();
                let op = match name.as_str() {
                    "min" => "min",
                    "max" => "max",
                    "saturating_add" => "add_saturating",
                    "saturating_sub" => "sub_saturating",
                    "saturating_mul" => "mul_saturating",
                    "wrapping_add" => "add_wrapping",
                    "wrapping_sub" => "sub_wrapping",
                    "wrapping_mul" => "mul_wrapping",
                    "div_ceil" => "div_ceil",
                    _ => return Err(anyhow!("unresolved method {name}")),
                };
                // Primitive inherent methods only. Never assume user-defined methods have primitive semantics.
                let t = self
                    .infer(&m.receiver)
                    .or_else(|| expected.map(str::to_owned))
                    .ok_or_else(|| anyhow!("unknown receiver type for {name}"))?;
                if !matches!(
                    t.as_str(),
                    "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64"
                ) {
                    return Err(anyhow!("non integer receiver"));
                }
                if name == "div_ceil" && t.starts_with('i') {
                    return Err(anyhow!("signed div_ceil is unsupported"));
                }
                let mut args = vec![self.child(&m.receiver, Some(&t), path, 0)?];
                for (i, x) in m.args.iter().enumerate() {
                    args.push(self.child(x, Some(&t), path, i + 1)?);
                }
                if args.len() != 2 {
                    return Err(anyhow!("invalid method arity"));
                }
                Ok(Expr::op(op, args))
            }
            SExpr::Block(b) if b.block.stmts.len() == 1 => match &b.block.stmts[0] {
                syn::Stmt::Expr(x, None) => self.child(x, expected, path, 0),
                _ => Err(anyhow!("unsupported block")),
            },
            _ => Err(anyhow!("unsupported expression: {}", e.to_token_stream())),
        }
    }
}

use syn::spanned::Spanned;

/// Index a source snapshot. Ambiguous names and unsupported syntax produce diagnostics.
/// An empty entry selects the first public function, then the first function by ID.
pub fn lift(files: &FileMap, entry: &str) -> Result<Lifted> {
    Index::new(files).lift(entry)
}

/// Parse once and reuse the source index for multiple entry points.
pub struct Index<'a> {
    sources: Vec<Source<'a>>,
    functions: Vec<Function<'a>>,
    symbols: Vec<Symbol>,
    ids: BTreeSet<String>,
    signatures: BTreeMap<String, (Vec<String>, Vec<String>)>,
    errors: Vec<Diagnostic>,
    constants: BTreeMap<String, (syn::Expr, String)>,
    constant_ids: BTreeSet<String>,
    aliases: BTreeMap<String, String>,
    roots: BTreeMap<String, String>,
    shadowed: BTreeSet<String>,
    owners: BTreeMap<String, String>,
    stack_size: usize,
}
impl Drop for Index<'_> {
    fn drop(&mut self) {
        let functions = std::mem::take(&mut self.functions);
        let constants = std::mem::take(&mut self.constants);
        with_source_stack(self.stack_size, || drop((functions, constants)));
    }
}
impl<'a> Index<'a> {
    pub fn new(files: &'a FileMap) -> Self {
        let size = files
            .iter()
            .filter(|(p, _)| p.ends_with(".rs"))
            .map(|(_, text)| circuit_model::stack::source_stack(text))
            .max()
            .unwrap_or(2 * 1024 * 1024);
        with_source_stack(size, || Self::new_inner(files, size))
    }
    fn new_inner(files: &'a FileMap, stack_size: usize) -> Self {
        let sources: Vec<_> = files
            .iter()
            .filter(|(p, _)| p.ends_with(".rs"))
            .map(|(p, t)| Source::new(p, t))
            .collect();
        let mut functions = Vec::new();
        let mut errors = Vec::new();
        let mut constants = BTreeMap::new();
        let mut aliases = BTreeMap::new();
        let mut exports = BTreeMap::new();
        let mut records = RecordIndex::default();
        let mut shadowed = BTreeSet::new();
        let parsed: Vec<_> = sources
            .iter()
            .map(|s| match syn::parse_file(s.text) {
                Ok(file) => Some(file),
                Err(e) => {
                    errors.push(Diagnostic {
                        node: String::new(),
                        message: format!("{}: {e}", s.file),
                        span: s.span(e.span()),
                    });
                    None
                }
            })
            .collect();
        let paths: BTreeMap<_, _> = sources
            .iter()
            .enumerate()
            .map(|(i, s)| (s.file.trim_start_matches("./"), i))
            .collect();
        let mut roots = BTreeMap::new();
        let mut visited = BTreeSet::new();
        struct Graph<'a, 'b> {
            parsed: &'a [Option<syn::File>],
            paths: &'a BTreeMap<&'b str, usize>,
            functions: &'a mut Vec<Function<'b>>,
            constants: &'a mut BTreeMap<String, (syn::Expr, String)>,
            aliases: &'a mut BTreeMap<String, String>,
            exports: &'a mut BTreeMap<String, String>,
            records: &'a mut RecordIndex,
            roots: &'a mut BTreeMap<String, String>,
            shadowed: &'a mut BTreeSet<String>,
            visited: &'a mut BTreeSet<usize>,
        }
        impl Graph<'_, '_> {
            fn file(
                &mut self,
                index: usize,
                scope: &str,
                root: &str,
                dir: &str,
                conditional: bool,
            ) {
                if !self.visited.insert(index) {
                    return;
                }
                let Some(file) = &self.parsed[index] else {
                    return;
                };
                let conditional = conditional || is_conditional(&file.attrs);
                gather_shadowed_scopes(&file.items, scope, self.shadowed);
                gather_exports(&file.items, scope, root, self.exports);
                gather_aliases(&file.items, scope, root, &mut self.records.imports);
                self.records.declarations(&file.items, scope, root);
                let start = self.functions.len();
                gather(&file.items, scope, index, conditional, self.functions);
                for f in &self.functions[start..] {
                    self.roots.insert(f.id.clone(), root.into());
                }
                if !conditional {
                    gather_constants(&file.items, scope, self.constants);
                    gather_aliases(&file.items, scope, root, self.aliases);
                }
                self.modules(&file.items, scope, root, dir, conditional);
            }
            fn modules(
                &mut self,
                items: &[Item],
                scope: &str,
                root: &str,
                dir: &str,
                conditional: bool,
            ) {
                for item in items {
                    let Item::Mod(m) = item else {
                        continue;
                    };
                    let name = m.ident.to_string();
                    let scope = join_scope(scope, &name);
                    let dir = format!("{dir}/{name}");
                    let conditional = conditional || is_conditional(&m.attrs);
                    if let Some((_, items)) = &m.content {
                        self.modules(items, &scope, root, &dir, conditional);
                    } else if !m.attrs.iter().any(|a| a.path().is_ident("path")) {
                        let flat = format!("{dir}.rs");
                        let nested = format!("{dir}/mod.rs");
                        // Both paths existing is an invalid or ambiguous Rust module.
                        match (
                            self.paths.get(flat.as_str()),
                            self.paths.get(nested.as_str()),
                        ) {
                            (Some(i), None) | (None, Some(i)) => {
                                self.file(*i, &scope, root, &dir, conditional)
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        let mut root_files: Vec<(usize, String, String, String)> = Vec::new();
        // Index manifest targets regardless of member layout. A compiled check
        // also requires Cargo metadata to confirm membership and the library path.
        let mut packages = BTreeSet::new();
        for path in files.keys() {
            let path = path.trim_start_matches("./");
            if let Some(dir) = path.strip_suffix("/Cargo.toml") {
                packages.insert(dir.to_owned());
            } else if path == "Cargo.toml" || path == "src/lib.rs" || path == "src/main.rs" {
                packages.insert(String::new());
            } else if let Some(rest) = path.strip_prefix("crates/")
                && let Some((package, tail)) = rest.split_once('/')
                && matches!(tail, "src/lib.rs" | "src/main.rs")
            {
                packages.insert(format!("crates/{package}"));
            }
        }
        for package_dir in packages {
            let path_in = |p: &str| {
                if package_dir.is_empty() {
                    p.to_owned()
                } else {
                    format!("{package_dir}/{p}")
                }
            };
            let manifest_path = path_in("Cargo.toml");
            let manifest = files
                .get(&manifest_path)
                .and_then(|s| toml::from_str::<toml::Value>(s).ok());
            // A present but unreadable manifest cannot safely establish a target.
            if files.contains_key(&manifest_path) && manifest.is_none() {
                continue;
            }
            if manifest
                .as_ref()
                .is_some_and(|m| m.get("package").is_none())
            {
                continue;
            }
            let package_table = manifest.as_ref().and_then(|m| m.get("package"));
            let lib = manifest.as_ref().and_then(|m| m.get("lib"));
            let package = if package_dir.is_empty() {
                String::new()
            } else {
                // Saved models use the directory as the identity of crates/<member>.
                // The actual Cargo target is resolved separately for MIR and native calls.
                let Some(name) = package_dir
                    .strip_prefix("crates/")
                    .filter(|member| !member.contains('/'))
                    .or_else(|| {
                        lib.and_then(|p| p.get("name"))
                            .or_else(|| package_table.and_then(|p| p.get("name")))
                            .and_then(toml::Value::as_str)
                    })
                else {
                    continue;
                };
                name.to_owned()
            };
            let autolib = package_table
                .and_then(|p| p.get("autolib"))
                .and_then(toml::Value::as_bool)
                .unwrap_or(true);
            let autobins = package_table
                .and_then(|p| p.get("autobins"))
                .and_then(toml::Value::as_bool)
                .unwrap_or(true);
            let target_path = |p: &str| -> Option<String> {
                if p.is_empty()
                    || p.starts_with('/')
                    || p.split('/').any(|c| c == ".." || c.is_empty())
                {
                    return None;
                }
                let p = p.trim_start_matches("./");
                Some(path_in(p))
            };
            let lib_path = lib
                .and_then(|l| l.get("path"))
                .and_then(toml::Value::as_str)
                .unwrap_or("src/lib.rs");
            if (autolib || lib.is_some())
                && let Some(path) = target_path(lib_path)
                && let Some(&index) = paths.get(path.as_str())
            {
                root_files.push((index, package.clone(), "lib".into(), path));
            }
            let mut bins = BTreeMap::new();
            if autobins && let Some(&index) = paths.get(path_in("src/main.rs").as_str()) {
                bins.insert(path_in("src/main.rs"), (index, "main".to_owned()));
            }
            if let Some(targets) = manifest
                .as_ref()
                .and_then(|m| m.get("bin"))
                .and_then(toml::Value::as_array)
            {
                for target in targets {
                    let Some(name) = target.get("name").and_then(toml::Value::as_str) else {
                        continue;
                    };
                    let explicit = target.get("path").and_then(toml::Value::as_str);
                    let default = format!("src/bin/{name}.rs");
                    let nested = format!("src/bin/{name}/main.rs");
                    let main = "src/main.rs";
                    let candidates: Vec<&str> = if let Some(p) = explicit {
                        vec![p]
                    } else {
                        vec![&default, &nested, main]
                    };
                    for p in candidates {
                        if let Some(path) = target_path(p)
                            && let Some(&index) = paths.get(path.as_str())
                        {
                            let kind = if p == main {
                                "main".into()
                            } else {
                                format!("bin:{name}")
                            };
                            bins.insert(path, (index, kind));
                            break;
                        }
                    }
                }
            }
            for (path, (index, kind)) in bins {
                root_files.push((index, package.clone(), kind, path));
            }
        }
        root_files.sort_by_key(|(_, _, kind, _)| if kind == "lib" { 0 } else { 1 });
        let libraries: BTreeSet<_> = root_files
            .iter()
            .filter(|(_, _, kind, _)| kind == "lib")
            .map(|(_, package, _, _)| package.clone())
            .collect();
        let mut crate_paths = BTreeMap::new();
        let mut graph = Graph {
            parsed: &parsed,
            paths: &paths,
            functions: &mut functions,
            constants: &mut constants,
            aliases: &mut aliases,
            exports: &mut exports,
            records: &mut records,
            roots: &mut roots,
            shadowed: &mut shadowed,
            visited: &mut visited,
        };
        let targets: Vec<_> = root_files
            .into_iter()
            .map(|(index, package, kind, path)| {
                let mut root = package.replace('-', "_");
                if kind == "main" && libraries.contains(&package) {
                    root = join_scope(&root, "__bin");
                }
                if let Some(name) = kind.strip_prefix("bin:") {
                    root = join_scope(&join_scope(&root, "__bin"), &name.replace('-', "_"));
                }
                (index, root, path)
            })
            .collect();
        let mut root_counts = BTreeMap::new();
        let mut file_counts = BTreeMap::new();
        for (index, root, _) in &targets {
            *root_counts.entry(root.clone()).or_insert(0usize) += 1;
            *file_counts.entry(*index).or_insert(0usize) += 1;
        }
        for (index, root, path) in targets {
            if root_counts[&root] != 1 || file_counts[&index] != 1 {
                continue;
            }
            crate_paths.insert(root.clone(), path.clone());
            let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
            graph.file(index, &root, &root, dir, false);
        }
        let owners: BTreeMap<_, _> = functions
            .iter()
            .filter_map(|f| f.owner.as_ref().map(|owner| (f.id.clone(), owner.clone())))
            .collect();
        let scope_shadowed = |id: &str| {
            let scope = owners
                .get(id)
                .map_or(id, String::as_str)
                .rsplit_once("::")
                .map_or("", |(s, _)| s);
            shadowed.contains(scope)
        };
        constants.retain(|id, _| !scope_shadowed(id));
        aliases.retain(|id, _| !scope_shadowed(id));
        functions.sort_by(|a, b| a.id.cmp(&b.id));
        let mut counts = BTreeMap::new();
        for f in &functions {
            *counts.entry(f.id.clone()).or_insert(0usize) += 1;
        }
        let ids: BTreeSet<_> = counts
            .iter()
            .filter(|(_, count)| **count == 1)
            .map(|(id, _)| id.clone())
            .collect();
        let mut symbols = Vec::new();
        let reexports = exports
            .iter()
            .filter_map(|(path, accessible)| {
                let (root, _) = records.layouts.get(path)?;
                Some((join_scope(root, accessible), path.clone()))
            })
            .collect::<BTreeMap<_, _>>();
        for f in &functions {
            symbols.push(Symbol {
                id: f.id.clone(),
                file: sources[f.src].file.into(),
                crate_root: roots
                    .get(&f.id)
                    .and_then(|r| crate_paths.get(r))
                    .cloned()
                    .unwrap_or_default(),
                crate_prefix: roots.get(&f.id).cloned().unwrap_or_default(),
                name: f.item.sig.ident.to_string(),
                owner: f.owner.clone(),
                native_path: f
                    .owner
                    .as_ref()
                    .and_then(|id| exports.get(id))
                    .map(|owner| format!("{owner}::{}", f.item.sig.ident)),
                conditional: f.conditional,
                receiver: f.receiver_fields.as_ref().map(|fields| ReceiverProjection {
                    by_value: f.item.sig.receiver().is_some_and(|r| r.reference.is_none()),
                    mutable: f
                        .item
                        .sig
                        .receiver()
                        .is_some_and(|r| r.mutability.is_some()),
                    fields: fields
                        .iter()
                        .map(|field| {
                            let name = field.ident.as_ref().unwrap().to_string();
                            ReceiverField {
                                port: format!("self.{name}"),
                                name,
                                ty: ty(&field.ty).unwrap(),
                                span: sources[f.src].span(field.span()),
                            }
                        })
                        .collect(),
                }),
                records: records.arguments(f, &exports, &reexports),
                span: sources[f.src].span(f.item.span()),
                references: {
                    let mut locals = LocalNames::default();
                    for arg in &f.item.sig.inputs {
                        if let syn::FnArg::Typed(p) = arg {
                            syn::visit::Visit::visit_pat(&mut locals, &p.pat);
                        }
                    }
                    syn::visit::Visit::visit_block(&mut locals, &f.item.block);
                    let mut visitor = References {
                        source: &sources[f.src],
                        current: &f.id,
                        symbols: &ids,
                        aliases: &aliases,
                        roots: &roots,
                        owners: &owners,
                        locals: locals.0,
                        out: Vec::new(),
                    };
                    syn::visit::Visit::visit_block(&mut visitor, &f.item.block);
                    visitor.out
                },
            });
        }
        let signatures: BTreeMap<_, _> = functions
            .iter()
            .filter_map(|f| {
                if !ids.contains(&f.id)
                    || scope_shadowed(&f.id)
                    || f.conditional
                    || significant_in(|v| {
                        syn::visit::Visit::visit_signature(v, &f.item.sig);
                        syn::visit::Visit::visit_block(v, &f.item.block);
                    })
                    .is_some()
                {
                    return None;
                }
                let args: Option<Vec<_>> = f
                    .item
                    .sig
                    .inputs
                    .iter()
                    .map(|a| match a {
                        syn::FnArg::Typed(p) => ty(&p.ty),
                        _ => None,
                    })
                    .collect();
                Some((f.id.clone(), (args?, returns(&f.item.sig.output)?)))
            })
            .collect();

        Self {
            sources,
            functions,
            symbols,
            ids,
            signatures,
            errors,
            constant_ids: constants.keys().cloned().collect(),
            constants,
            aliases,
            roots,
            shadowed,
            owners,
            stack_size,
        }
    }
    pub fn symbols(&self) -> &[Symbol] {
        &self.symbols
    }
    pub fn lift(&self, entry: &str) -> Result<Lifted> {
        self.lift_with_spans(entry, true)
    }
    /// Keep function locations in all modes. A full per-expression path
    /// is only needed for navigation and localized edits.
    pub fn lift_with_spans(&self, entry: &str, record_expressions: bool) -> Result<Lifted> {
        with_source_stack(self.stack_size, || {
            self.lift_inner(entry, record_expressions)
        })
    }
    fn lift_inner(&self, entry: &str, record_expressions: bool) -> Result<Lifted> {
        let sources = &self.sources;
        let functions = &self.functions;
        let symbols = self.symbols.clone();
        let ids = &self.ids;
        let signatures = &self.signatures;
        let selected = if entry.is_empty() {
            functions
                .iter()
                .filter(|f| f.owner.is_none())
                .find(|f| matches!(f.item.vis, syn::Visibility::Public(_)) && !f.conditional)
                .or_else(|| functions.iter().find(|f| f.owner.is_none()))
                .map(|f| f.id.clone())
                .ok_or_else(|| anyhow!("no functions found"))?
        } else {
            let normalized = entry
                .trim_start_matches("./")
                .trim_end_matches(".rs")
                .replace('/', "::");
            let exact: Vec<_> = functions
                .iter()
                .filter(|f| {
                    f.id == normalized
                        || format!("{}::{}", sources[f.src].file, f.item.sig.ident) == entry
                })
                .collect();
            let matches: Vec<_> = if exact.is_empty() {
                functions
                    .iter()
                    .filter(|f| f.id.ends_with(&format!("::{normalized}")))
                    .collect()
            } else {
                exact
            };
            if matches.len() != 1 {
                return Err(anyhow!(
                    "entry {entry:?} matches {} functions",
                    matches.len()
                ));
            }
            matches[0].id.clone()
        };
        let mut schema = Schema {
            entry: selected.clone(),
            ..Schema::default()
        };
        let mut locations = Vec::new();
        let mut expressions = Vec::new();
        let mut diagnostics = self.errors.clone();
        let mut pending = vec![selected];
        let mut done = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if !done.insert(id.clone()) {
                continue;
            }
            let candidates: Vec<_> = functions.iter().filter(|f| f.id == id).collect();
            if candidates.len() != 1 {
                return Err(anyhow!("ambiguous function {id}"));
            }
            let f = candidates[0];
            let src = &sources[f.src];
            let mut node = Node {
                id: id.clone(),
                kind: "pure".into(),
                ..Node::default()
            };
            let mut params = Vec::new();
            let mut env = BTreeMap::new();
            let mut borrowed = BTreeSet::new();
            let mut issue = None;
            for arg in &f.item.sig.inputs {
                if let syn::FnArg::Typed(p) = arg {
                    params.push(src.span(p.span()));
                    let syn::Pat::Ident(n) = p.pat.as_ref() else {
                        issue = Some("destructured parameter".into());
                        continue;
                    };
                    let projected = match p.ty.as_ref() {
                        Type::Reference(r) if r.mutability.is_none() && r.lifetime.is_none() => {
                            ty(&r.elem)
                        }
                        _ => None,
                    };
                    let Some(t) = ty(&p.ty).or_else(|| projected.clone()) else {
                        issue = Some("unsupported parameter type".into());
                        continue;
                    };
                    let n = n.ident.to_string();
                    if projected.is_some() {
                        borrowed.insert(n.clone());
                    }
                    env.insert(n.clone(), t.clone());
                    node.inputs.push(Port::new(n, t));
                } else if let Some(fields) = &f.receiver_fields {
                    for field in fields {
                        let name = field.ident.as_ref().unwrap().to_string();
                        let port = format!("self.{name}");
                        let t = ty(&field.ty).unwrap();
                        params.push(src.span(field.span()));
                        env.insert(port.clone(), t.clone());
                        node.inputs.push(Port::new(port, t));
                    }
                } else {
                    issue = Some("method receiver requires an immutable reference to a plain struct of scalar fields".into());
                }
            }
            if !borrowed.is_empty() {
                node.note = Some(format!(
                    "Immutable scalar references projected to values: {}. Source signature remains borrowed.",
                    borrowed.iter().cloned().collect::<Vec<_>>().join(", ")
                ));
            }
            if f.receiver_fields.is_some() {
                if f.item.sig.receiver().is_some_and(|r| r.reference.is_none()) {
                    issue = Some("by-value receiver needs MIR to check for drops".into());
                } else if f
                    .item
                    .sig
                    .receiver()
                    .is_some_and(|r| r.mutability.is_some())
                {
                    issue =
                        Some("mutable receiver needs MIR to check the complete post-state".into());
                } else {
                    node.note = Some("Shared receiver projected to its declared scalar fields. Source signature remains borrowed.".into());
                }
            }
            let ret = returns(&f.item.sig.output);
            if ret.is_none() {
                issue = Some("unsupported return type".into());
            }
            let scope = self
                .owners
                .get(&id)
                .unwrap_or(&id)
                .rsplit_once("::")
                .map_or("", |(s, _)| s);
            if self.shadowed.contains(scope) {
                issue = Some("scope contains shadowed primitives, conditional imports, glob imports or unexpanded item macros".into());
            }
            if let Some(span) = significant_in(|v| {
                syn::visit::Visit::visit_signature(v, &f.item.sig);
                syn::visit::Visit::visit_block(v, &f.item.block);
            }) {
                issue = Some(format!(
                    "attribute at line {} requires compiler context",
                    span.start().line
                ));
            }
            if f.conditional
                || f.item.sig.asyncness.is_some()
                || f.item.sig.unsafety.is_some()
                || f.item.sig.abi.is_some()
                || !f.item.sig.generics.params.is_empty()
                || (f.owner.is_some() && f.item.sig.generics.where_clause.is_some())
                || f.item.attrs.iter().any(|a| {
                    !a.path().is_ident("inline")
                        && !a.path().is_ident("doc")
                        && !a.path().is_ident("must_use")
                        && !a.path().is_ident("allow")
                        && !a.path().is_ident("warn")
                        && !a.path().is_ident("test")
                })
            {
                issue=Some("conditional, async, unsafe, generic or attributed function requires compiler context".into());
            }
            locations.push(Location {
                node: id.clone(),
                function: src.span(f.item.span()),
                body: src.span(f.item.block.span()),
                parameters: params,
            });
            let mut lower = Lower {
                source: src,
                node: id.clone(),
                names: BTreeMap::new(),
                env,
                borrowed,
                constants: &self.constants,
                constant_ids: &self.constant_ids,
                symbols: ids,
                aliases: &self.aliases,
                roots: &self.roots,
                owners: &self.owners,
                signatures,
                locations: vec![],
                record_expressions,
                binding: String::new(),
                inferred: RefCell::new(BTreeMap::new()),
            };
            let mut summarized = false;
            if issue.is_none() {
                let result = (|| -> Result<()> {
                    let ret = ret.as_ref().unwrap();
                    let stmts = &f.item.block.stmts;
                    let mut used: BTreeSet<String> = lower.env.keys().cloned().collect();
                    for (i, stmt) in stmts.iter().enumerate() {
                        let last = i + 1 == stmts.len();
                        match stmt {
                            syn::Stmt::Local(l) if !last => {
                                let (p, annotation) = match &l.pat {
                                    syn::Pat::Ident(p) => (p, None),
                                    syn::Pat::Type(t) => {
                                        let syn::Pat::Ident(p) = t.pat.as_ref() else {
                                            return Err(anyhow!("unsupported binding pattern"));
                                        };
                                        (
                                            p,
                                            Some(ty(&t.ty).ok_or_else(|| {
                                                anyhow!("unsupported local type")
                                            })?),
                                        )
                                    }
                                    _ => return Err(anyhow!("unsupported binding pattern")),
                                };
                                if p.by_ref.is_some() || p.subpat.is_some() {
                                    return Err(anyhow!("reference or nested binding"));
                                }
                                let init = l
                                    .init
                                    .as_ref()
                                    .ok_or_else(|| anyhow!("uninitialized binding"))?;
                                if init.diverge.is_some() {
                                    return Err(anyhow!("let else"));
                                }
                                let name = p.ident.to_string();
                                let mut unique = name.clone();
                                let mut k = 1;
                                while used.contains(&unique) {
                                    unique = format!("{name}_{k}");
                                    k += 1;
                                }
                                let t = annotation.or_else(|| lower.infer(&init.expr));
                                lower.binding = unique.clone();
                                let expr =
                                    lower.lower(&init.expr, t.as_deref(), &ExprPath::default())?;
                                node.bindings.push(Binding::new(&unique, expr));
                                let t =
                                    t.ok_or_else(|| anyhow!("cannot infer type of local {name}"))?;
                                lower.env.insert(name.clone(), t.clone());
                                lower.env.insert(unique.clone(), t);
                                lower.names.insert(name, unique.clone());
                                lower.inferred.get_mut().clear();
                                used.insert(unique);
                            }
                            syn::Stmt::Expr(SExpr::While(w), _) if !last => {
                                lower.countdown(w, &mut node, &mut used).ok_or_else(|| {
                                    anyhow!("loop requires a proven unsigned countdown")
                                })?;
                                summarized = true;
                            }
                            syn::Stmt::Expr(e, semi)
                                if last && (semi.is_none() || matches!(e, SExpr::Return(_))) =>
                            {
                                let e = if let SExpr::Return(r) = e {
                                    r.expr.as_deref().ok_or_else(|| anyhow!("empty return"))?
                                } else {
                                    e
                                };
                                lower.binding = "return".into();
                                let exprs: Vec<&SExpr> = if let SExpr::Tuple(t) = e {
                                    t.elems.iter().collect()
                                } else {
                                    vec![e]
                                };
                                if exprs.len() != ret.len() {
                                    return Err(anyhow!("return arity mismatch"));
                                }
                                for (j, (e, t)) in exprs.into_iter().zip(ret).enumerate() {
                                    let name = format!("__result_{j}");
                                    lower.binding = name.clone();
                                    let expr = lower.lower(e, Some(t), &ExprPath::default())?;
                                    node.bindings.push(Binding::new(&name, expr));
                                    node.results.push(Output::new(name));
                                }
                            }
                            _ => {
                                return Err(anyhow!(
                                    "unsupported statement: {}",
                                    stmt.to_token_stream()
                                ));
                            }
                        }
                    }
                    if node.results.len() != ret.len() {
                        return Err(anyhow!("missing return"));
                    }
                    for (i, t) in ret.iter().enumerate() {
                        node.outputs.push(Port::new(format!("result_{i}"), t));
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    issue = Some(e.to_string());
                }
            }
            if summarized && issue.is_none() {
                let note = node.note.get_or_insert_with(String::new);
                if !note.is_empty() {
                    note.push(' ');
                }
                note.push_str(LOOP_SUMMARY);
                note.push_str(" guard bounds iterations by MAX / decrement; source edits require a loop mapping.");
            }
            if let Some(message) = issue {
                diagnostics.push(Diagnostic {
                    node: id.clone(),
                    message,
                    span: src.span(f.item.block.span()),
                });
                node.bindings.clear();
                node.results.clear();
                node.outputs.clear();
                node.kind = "opaque".into();
                node.effects = Some(serde_json::Value::String("unknown".into()));
                lower.locations.clear();
            }
            node.implementation = Some(Implementation {
                mode: Mode::Bound,
                symbol: id.clone(),
                file: Some(src.file.into()),
            });
            for callee in node.callees() {
                pending.push(callee.into());
            }
            expressions.extend(lower.locations);
            schema.nodes.push(node);
        }
        Ok(Lifted {
            schema,
            symbols,
            locations,
            expressions,
            diagnostics,
        })
    }
} // impl Index
