use proc_macro2::Span;
use serde_json::{json, Value};
use std::{collections::HashSet, env, fs, path::Path};
use syn::{
    spanned::Spanned,
    visit::{self, Visit},
    Attribute, Stmt,
};

fn test_attribute(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("test")
            || (a.path().is_ident("cfg")
                && a.parse_args::<syn::Meta>()
                    .is_ok_and(|m| matches!(m, syn::Meta::Path(p) if p.is_ident("test"))))
    })
}

struct Probe<'a> {
    source: &'a str,
    base: usize,
    names: HashSet<String>,
    arms: bool,
    current: Option<(String, usize, usize)>,
    entries: Vec<Value>,
    insertions: Vec<(usize, String)>,
}

impl Probe<'_> {
    fn function(
        &mut self,
        name: &syn::Ident,
        attrs: &[Attribute],
        span: Span,
        is_const: bool,
        block: &syn::Block,
    ) {
        let name = name.to_string();
        if self.current.is_some() || is_const || test_attribute(attrs) {
            return;
        }
        if !self.names.contains(&name) {
            self.visit_block(block);
            return;
        }
        let range = span.byte_range();
        let loc = self.source[..self.base + range.start]
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
            + 1;
        let end = self.source[..self.base + range.end]
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
            + 1;
        self.current = Some((name, loc, end));
        let id = self.record(span);
        self.entries[id - 1]["kind"] = serde_json::json!("entry");
        let position = self.base + block.brace_token.span.open().byte_range().end;
        self.insertions.push((position, format!(
            r#"#[inline(never)] fn __circuit_hit_{id}() {{extern crate std as __cpr; __cpr::eprintln!("CPR:{{}}",{id});}} __circuit_hit_{id}(); struct __CircuitGuard; impl ::core::ops::Drop for __CircuitGuard {{fn drop(&mut self) {{extern crate std as __cpr; if !__cpr::thread::panicking() {{__circuit_exit_{id}();}}}}}} #[inline(never)] fn __circuit_exit_{id}() {{extern crate std as __cpr; __cpr::eprintln!("CPR_EXIT:{{}}",{id});}} let __circuit_guard = __CircuitGuard;"#
        )));
        self.visit_block(block);
        self.current = None;
    }

    fn record(&mut self, span: Span) -> usize {
        let (function, start, end) = self.current.as_ref().unwrap();
        let range = span.byte_range();
        let begin = self.base + range.start;
        let finish = self.base + range.end;
        let source = self
            .source
            .get(begin..finish)
            .expect("invalid expression span");
        let id = self.entries.len() + 1;
        let before = &self.source[..begin];
        let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap().chars().count() + 1;
        self.entries.push(json!({
            "id": id, "line": line, "column": column,
            "function": function, "start": start, "end": end, "text": source
        }));
        id
    }

    fn statement(&mut self, stmt: &Stmt) {
        let attrs = match stmt {
            Stmt::Local(s) => &s.attrs,
            Stmt::Expr(e, _) => expr_attrs(e),
            Stmt::Macro(s) => &s.attrs,
            Stmt::Item(_) => return,
        };
        if self.current.is_none() {
            return;
        }
        let span = stmt.span();
        let id = self.record(span);
        let begin = self.base + span.byte_range().start;
        let cfg: String = attrs
            .iter()
            .filter(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
            .map(|a| {
                let r = a.span().byte_range();
                self.source[self.base + r.start..self.base + r.end].to_owned()
            })
            .collect();
        self.entries[id - 1]["kind"] = serde_json::json!("statement");
        self.insertions.push((
            begin,
            format!("{cfg}{{#[inline(never)] fn __circuit_hit_{id}() {{extern crate std as __cpr; __cpr::eprintln!(\"CPR:{{}}\",{id});}} __circuit_hit_{id}();}}"),
        ));
        match stmt {
            Stmt::Local(s) => {
                if let Some(init) = &s.init {
                    self.visit_expr(&init.expr);
                    if let Some((_, diverge)) = &init.diverge {
                        self.visit_expr(diverge);
                    }
                }
            }
            Stmt::Expr(e, _) => self.visit_expr(e),
            _ => {}
        }
    }
}

fn expr_attrs(e: &syn::Expr) -> &[Attribute] {
    use syn::Expr::*;
    match e {
        Array(x) => &x.attrs,
        Assign(x) => &x.attrs,
        Async(x) => &x.attrs,
        Await(x) => &x.attrs,
        Binary(x) => &x.attrs,
        Block(x) => &x.attrs,
        Break(x) => &x.attrs,
        Call(x) => &x.attrs,
        Cast(x) => &x.attrs,
        Closure(x) => &x.attrs,
        Const(x) => &x.attrs,
        Continue(x) => &x.attrs,
        Field(x) => &x.attrs,
        ForLoop(x) => &x.attrs,
        Group(x) => &x.attrs,
        If(x) => &x.attrs,
        Index(x) => &x.attrs,
        Infer(x) => &x.attrs,
        Let(x) => &x.attrs,
        Lit(x) => &x.attrs,
        Loop(x) => &x.attrs,
        Macro(x) => &x.attrs,
        Match(x) => &x.attrs,
        MethodCall(x) => &x.attrs,
        Paren(x) => &x.attrs,
        Path(x) => &x.attrs,
        Range(x) => &x.attrs,
        RawAddr(x) => &x.attrs,
        Reference(x) => &x.attrs,
        Repeat(x) => &x.attrs,
        Return(x) => &x.attrs,
        Struct(x) => &x.attrs,
        Try(x) => &x.attrs,
        TryBlock(x) => &x.attrs,
        Tuple(x) => &x.attrs,
        Unary(x) => &x.attrs,
        Unsafe(x) => &x.attrs,
        While(x) => &x.attrs,
        Yield(x) => &x.attrs,
        _ => &[],
    }
}

impl<'ast> Visit<'ast> for Probe<'_> {
    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if !test_attribute(&node.attrs) {
            visit::visit_item_mod(self, node);
        }
    }
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.function(
            &node.sig.ident,
            &node.attrs,
            node.span(),
            node.sig.constness.is_some(),
            &node.block,
        );
    }
    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.function(
            &node.sig.ident,
            &node.attrs,
            node.span(),
            node.sig.constness.is_some(),
            &node.block,
        );
    }
    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        if let Some(block) = &node.default {
            self.function(
                &node.sig.ident,
                &node.attrs,
                node.span(),
                node.sig.constness.is_some(),
                block,
            );
        }
    }
    fn visit_block(&mut self, node: &'ast syn::Block) {
        if self.current.is_none() {
            visit::visit_block(self, node);
            return;
        }
        for stmt in &node.stmts {
            self.statement(stmt);
        }
    }
    fn visit_arm(&mut self, node: &'ast syn::Arm) {
        if self.arms
            && self.current.is_some()
            && matches!(
                &*node.body,
                syn::Expr::Return(_)
                    | syn::Expr::Break(_)
                    | syn::Expr::Continue(_)
                    | syn::Expr::Call(_)
                    | syn::Expr::Lit(_)
            )
        {
            let span = node.body.span();
            let range = span.byte_range();
            let id = self.record(span);
            self.insertions.push((
                self.base + range.start,
                format!("{{extern crate std as __cpr; __cpr::eprintln!(\"CPR:{{}}\",{id});"),
            ));
            self.insertions
                .push((self.base + range.end, "}".to_owned()));
        }
        visit::visit_arm(self, node);
    }
    fn visit_expr(&mut self, node: &'ast syn::Expr) {
        match node {
            syn::Expr::Closure(_)
            | syn::Expr::Async(_)
            | syn::Expr::Const(_)
            | syn::Expr::Repeat(_) => {}
            _ => visit::visit_expr(self, node),
        }
    }
    fn visit_item(&mut self, node: &'ast syn::Item) {
        if self.current.is_none() {
            visit::visit_item(self, node);
        }
    }
    fn visit_type(&mut self, _: &'ast syn::Type) {}
    fn visit_generic_argument(&mut self, _: &'ast syn::GenericArgument) {}
    fn visit_pat(&mut self, _: &'ast syn::Pat) {}
}

fn main() {
    let args: Vec<_> = env::args().collect();
    if args.len() < 5 {
        eprintln!(
            "usage: probe input.rs instrumented.rs inventory.json [--arms] fnName [moreNames...]"
        );
        std::process::exit(2);
    }
    let source = fs::read_to_string(&args[1]).expect("read input");
    let arms = args[4] == "--arms";
    let first_name = if arms { 5 } else { 4 };
    if first_name == args.len() {
        eprintln!("at least one function name is required");
        std::process::exit(2);
    }
    let (output, entries) = instrument(&source, args[first_name..].iter().cloned().collect(), arms);
    fs::write(Path::new(&args[2]), output).expect("write instrumented source");
    fs::write(
        Path::new(&args[3]),
        serde_json::to_string_pretty(&entries).unwrap(),
    )
    .expect("write inventory");
}

fn instrument(source: &str, names: HashSet<String>, arms: bool) -> (String, Vec<Value>) {
    let mut base = if source.starts_with('\u{feff}') { 3 } else { 0 };
    let rest = &source[base..];
    if rest.starts_with("#!") && !rest[2..].trim_start().starts_with('[') {
        base += rest.find('\n').unwrap_or(rest.len());
    }
    let syntax = syn::parse_str::<syn::File>(&source[base..]).expect("parse input");
    let mut probe = Probe {
        source,
        base,
        names,
        arms,
        current: None,
        entries: Vec::new(),
        insertions: Vec::new(),
    };
    probe.visit_file(&syntax);
    let mut output = source.to_owned();
    probe.insertions.sort_by_key(|(offset, _)| *offset);
    for (offset, insertion) in probe.insertions.iter().rev() {
        output.insert_str(*offset, insertion);
    }
    (output, probe.entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instruments_entries_and_returns_without_entering_deferred_code() {
        let source = r#"
fn run(n: i32) -> i32 {
    let f = || { 1 };
    if n > 0 { return f(); }
    0
}
const fn constant() -> i32 { 9 }
"#;
        let (output, entries) = instrument(
            source,
            ["run".to_owned(), "constant".to_owned()]
                .into_iter()
                .collect(),
            true,
        );
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry["kind"] == "entry")
                .count(),
            1
        );
        assert!(output.contains("__circuit_exit_1()"));
        assert!(output.contains("if !__cpr::thread::panicking()"));
        assert!(output.contains("|| { 1 }"));
        assert!(output.contains("const fn constant() -> i32 { 9 }"));
        syn::parse_file(&output).unwrap();
    }

    #[test]
    fn skips_test_modules_and_handles_nested_functions() {
        let source = "#[cfg(test)] mod tests { fn inner() {} } fn outer() { fn inner() {} }";
        let (output, entries) =
            instrument(source, ["inner".to_owned()].into_iter().collect(), false);
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry["kind"] == "entry")
                .count(),
            1
        );
        assert!(output.contains("#[cfg(test)] mod tests { fn inner() {} }"));
        syn::parse_file(&output).unwrap();
    }
}
