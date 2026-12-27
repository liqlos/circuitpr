use anyhow::{Context, Result, bail, ensure};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use syn::{Expr, Item, spanned::Spanned, visit::Visit};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flow {
    pub name: String,
    pub start: usize,
    pub end: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<String>,
    pub steps: Vec<Step>,
    #[serde(skip)]
    pub(crate) inputs: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Step {
    pub kind: String,
    pub text: String,
    pub start: usize,
    pub end: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<String>,
    pub children: Vec<Step>,
    #[serde(skip)]
    pub(crate) call_shape: Option<String>,
    #[serde(skip)]
    pub(crate) call_target: Option<String>,
    #[serde(skip)]
    pub(crate) arithmetic: Option<crate::arithmetic::Operation>,
    #[serde(skip)]
    pub(crate) assertion: bool,
    #[serde(skip)]
    pub(crate) condition: Option<String>,
    #[serde(skip)]
    pub(crate) direct_exit: Option<String>,
    #[serde(skip)]
    pub(crate) waits: bool,
    #[serde(skip)]
    pub(crate) explicit_drop: bool,
}

fn tokens(stream: TokenStream) -> String {
    let mut result = String::new();
    let mut previous: Option<TokenTree> = None;
    for token in stream {
        let part = match &token {
            TokenTree::Group(group) => {
                let (left, right) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::Brace => ("{ ", " }"),
                    Delimiter::None => ("", ""),
                };
                format!("{left}{}{right}", tokens(group.stream()))
            }
            _ => token.to_string(),
        };
        let tight = match (&previous, &token) {
            (None, _) => true,
            (Some(TokenTree::Punct(p)), _) if p.spacing() == proc_macro2::Spacing::Joint => true,
            (Some(TokenTree::Punct(p)), _) if matches!(p.as_char(), '.' | ':') => true,
            (_, TokenTree::Punct(p))
                if matches!(p.as_char(), '.' | ':' | ',' | ';' | '?' | '!') =>
            {
                true
            }
            (_, TokenTree::Group(g))
                if matches!(g.delimiter(), Delimiter::Parenthesis | Delimiter::Bracket) =>
            {
                true
            }
            _ => false,
        };
        if !tight && !result.ends_with(' ') {
            result.push(' ');
        }
        result.push_str(&part);
        if matches!(&token, TokenTree::Punct(p) if p.as_char() == ',') {
            result.push(' ');
        }
        previous = Some(token);
    }
    result.trim().to_owned()
}

pub(crate) fn show<T: ToTokens>(value: &T) -> String {
    tokens(value.to_token_stream())
}

fn expr_text(e: &Expr) -> String {
    match e {
        Expr::Closure(c) => format!(
            "{}{}|{}| …",
            if c.asyncness.is_some() { "async " } else { "" },
            if c.capture.is_some() { "move " } else { "" },
            c.inputs.iter().map(show).collect::<Vec<_>>().join(", ")
        ),
        Expr::Block(_) => "{ … }".into(),
        Expr::Async(a) => if a.capture.is_some() {
            "async move { … }"
        } else {
            "async { … }"
        }
        .into(),
        Expr::Unsafe(_) => "unsafe { … }".into(),
        Expr::TryBlock(_) => "try { … }".into(),
        Expr::Const(_) => "const { … }".into(),
        Expr::If(_) => "if …".into(),
        Expr::Match(_) => "match …".into(),
        Expr::Call(c) => format!(
            "{}({})",
            expr_text(&c.func),
            c.args.iter().map(expr_text).collect::<Vec<_>>().join(", ")
        ),
        Expr::MethodCall(c) => format!(
            "{}.{}{}({})",
            expr_text(&c.receiver),
            c.method,
            c.turbofish.as_ref().map(show).unwrap_or_default(),
            c.args.iter().map(expr_text).collect::<Vec<_>>().join(", ")
        ),
        Expr::Await(a) => format!("{}.await", expr_text(&a.base)),
        Expr::Try(t) => format!("{}?", expr_text(&t.expr)),
        Expr::Paren(p) => format!("({})", expr_text(&p.expr)),
        Expr::Reference(r) => format!(
            "&{}{}",
            if r.mutability.is_some() { "mut " } else { "" },
            expr_text(&r.expr)
        ),
        Expr::Unary(u) => format!("{}{}", show(&u.op), expr_text(&u.expr)),
        Expr::Binary(b) => format!(
            "{} {} {}",
            expr_text(&b.left),
            show(&b.op),
            expr_text(&b.right)
        ),
        Expr::Assign(a) => format!("{} = {}", expr_text(&a.left), expr_text(&a.right)),
        Expr::Field(f) => format!("{}.{}", expr_text(&f.base), show(&f.member)),
        Expr::Index(i) => format!("{}[{}]", expr_text(&i.expr), expr_text(&i.index)),
        Expr::Cast(c) => format!("{} as {}", expr_text(&c.expr), show(&c.ty)),
        Expr::Struct(s) => {
            let mut fields = s
                .fields
                .iter()
                .map(|f| {
                    if f.colon_token.is_some() {
                        format!("{}: {}", show(&f.member), expr_text(&f.expr))
                    } else {
                        expr_text(&f.expr)
                    }
                })
                .collect::<Vec<_>>();
            if let Some(x) = &s.rest {
                fields.push(format!("..{}", expr_text(x)));
            }
            format!("{} {{ {} }}", show(&s.path), fields.join(", "))
        }
        Expr::Let(l) => format!("let {} = {}", show(&l.pat), expr_text(&l.expr)),
        _ => show(e),
    }
}

fn compile_guards(attrs: &[syn::Attribute]) -> Vec<String> {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
        .map(|a| show(&a.meta))
        .collect()
}

fn step<T: Spanned + ToTokens>(item: &T, kind: &str, text: String, children: Vec<Step>) -> Step {
    let span = item.span();
    let mut input = item.to_token_stream().into_iter();
    let mut guards = Vec::new();
    while let Some(TokenTree::Punct(p)) = input.next() {
        if p.as_char() != '#' {
            break;
        }
        let Some(TokenTree::Group(attr)) = input.next() else {
            break;
        };
        if matches!(attr.stream().into_iter().next(),Some(TokenTree::Ident(name)) if name=="cfg" || name=="cfg_attr")
        {
            guards.push(tokens(attr.stream()));
        }
    }
    Step {
        arithmetic: None,
        call_shape: None,
        call_target: None,
        assertion: false,
        condition: None,
        direct_exit: None,
        waits: false,
        explicit_drop: false,
        guards,
        kind: kind.into(),
        text,
        start: span.start().line,
        end: span.end().line,
        children,
    }
}

fn label(label: Option<&syn::Label>, text: String) -> String {
    match label {
        Some(l) if text.is_empty() => show(&l.name),
        Some(l) => format!("{}: {text}", show(&l.name)),
        None => text,
    }
}

fn block(b: &syn::Block) -> Vec<Step> {
    b.stmts.iter().flat_map(statement).collect()
}

fn statement(s: &syn::Stmt) -> Vec<Step> {
    match s {
        syn::Stmt::Local(l) => {
            let mut children = Vec::new();
            let text = if let Some(init) = &l.init {
                children = nested(&init.expr);
                if let Some((_, diverge)) = &init.diverge {
                    children.push(step(diverge, "else", String::new(), expression(diverge)));
                }
                format!("{} = {}", show(&l.pat), expr_text(&init.expr))
            } else {
                show(&l.pat)
            };
            let mut item = step(l, "let", text, children);
            if let Some(init) = &l.init {
                item.waits = has_await(&init.expr);
                item.arithmetic = crate::arithmetic::extract(&init.expr);
                if let Some((_, body)) = &init.diverge
                    && let Expr::Block(block) = body.as_ref()
                {
                    item.direct_exit = direct_exit(&block.block);
                }
            }
            vec![item]
        }
        syn::Stmt::Expr(e, _) => expression(e),
        syn::Stmt::Macro(m) => {
            let mut s = step(m, "opaque", show(m), Vec::new());
            s.assertion = assertion(&m.mac);
            vec![s]
        }
        syn::Stmt::Item(i) => vec![step(i, "opaque", item_name(i), Vec::new())],
    }
}

fn assertion(mac: &syn::Macro) -> bool {
    mac.path.segments.last().is_some_and(|s| {
        matches!(
            s.ident.to_string().as_str(),
            "assert"
                | "assert_ne"
                | "assert_eq"
                | "debug_assert"
                | "debug_assert_ne"
                | "debug_assert_eq"
                | "assert_matches"
        )
    })
}

fn call_target(e: &Expr) -> Option<String> {
    fn name(e: &Expr) -> String {
        match e {
            Expr::Call(c) => format!("{}()", show(&c.func)),
            Expr::MethodCall(c) => format!("{}.{}()", name(&c.receiver), c.method),
            Expr::Await(a) => format!("{}.await", name(&a.base)),
            _ => show(e),
        }
    }
    matches!(e, Expr::Call(_) | Expr::MethodCall(_) | Expr::Await(_)).then(|| name(e))
}

fn call_shape(e: &Expr) -> Option<String> {
    match e {
        Expr::Call(call) => Some(format!("({})", call.args.to_token_stream())),
        Expr::MethodCall(call) => Some(format!(
            "{}({})",
            call.receiver.to_token_stream(),
            call.args.to_token_stream()
        )),
        _ => None,
    }
}

fn nested(e: &Expr) -> Vec<Step> {
    match e {
        Expr::Closure(c) => {
            let children = match c.body.as_ref() {
                Expr::Block(b) => block(&b.block),
                body => expression(body),
            };
            vec![step(c, "closure", expr_text(e), children)]
        }
        Expr::Call(c) => {
            let mut children = nested(&c.func);
            children.extend(c.args.iter().flat_map(nested));
            children
        }
        Expr::MethodCall(c) => {
            let mut children = nested(&c.receiver);
            children.extend(c.args.iter().flat_map(nested));
            children
        }
        Expr::Await(a) => nested(&a.base),
        Expr::Let(l) => nested(&l.expr),
        Expr::Group(g) => nested(&g.expr),
        Expr::Range(r) => {
            let mut children = r.start.as_ref().map_or_else(Vec::new, |x| nested(x));
            children.extend(r.end.as_ref().map_or_else(Vec::new, |x| nested(x)));
            children
        }
        Expr::Try(t) => {
            let mut s = step(t, "try", expr_text(&t.expr), nested(&t.expr));
            s.condition = Some(t.expr.to_token_stream().to_string());
            s.call_shape = call_shape(&t.expr);
            s.call_target = call_target(&t.expr);
            vec![s]
        }
        Expr::Paren(p) => nested(&p.expr),
        Expr::Reference(r) => nested(&r.expr),
        Expr::Unary(u) => nested(&u.expr),
        Expr::Binary(b) => {
            let mut children = nested(&b.left);
            children.extend(nested(&b.right));
            children
        }
        Expr::Assign(a) => {
            let mut children = nested(&a.left);
            children.extend(nested(&a.right));
            children
        }
        Expr::Field(f) => nested(&f.base),
        Expr::Index(i) => {
            let mut children = nested(&i.expr);
            children.extend(nested(&i.index));
            children
        }
        Expr::Cast(c) => nested(&c.expr),
        Expr::Tuple(t) => t.elems.iter().flat_map(nested).collect(),
        Expr::Array(a) => a.elems.iter().flat_map(nested).collect(),
        Expr::Repeat(r) => {
            let mut children = nested(&r.expr);
            children.extend(nested(&r.len));
            children
        }
        Expr::Struct(s) => {
            let mut children: Vec<_> = s.fields.iter().flat_map(|f| nested(&f.expr)).collect();
            children.extend(s.rest.as_ref().map_or_else(Vec::new, |e| nested(e)));
            children
        }
        Expr::Macro(m) if assertion(&m.mac) => expression(e),
        Expr::Async(_) | Expr::Unsafe(_) | Expr::TryBlock(_) | Expr::Const(_) => expression(e),
        Expr::If(_)
        | Expr::Match(_)
        | Expr::Block(_)
        | Expr::Loop(_)
        | Expr::While(_)
        | Expr::ForLoop(_)
        | Expr::Return(_)
        | Expr::Break(_)
        | Expr::Continue(_) => expression(e),
        _ => Vec::new(),
    }
}

fn expression(e: &Expr) -> Vec<Step> {
    let mut s = match e {
        Expr::If(i) => {
            let mut children = nested(&i.cond);
            children.extend(block(&i.then_branch));
            if let Some((_, other)) = &i.else_branch {
                let body = match other.as_ref() {
                    Expr::Block(b) => block(&b.block),
                    _ => expression(other),
                };
                children.push(step(other, "else", String::new(), body));
            }
            let mut item = step(i, "if", expr_text(&i.cond), children);
            item.condition = Some(i.cond.to_token_stream().to_string());
            item
        }
        Expr::Match(m) => {
            let mut children = nested(&m.expr);
            children.extend(m.arms.iter().map(|a| {
                let mut text = show(&a.pat);
                let mut body = Vec::new();
                if let Some((_, guard)) = &a.guard {
                    text.push_str(&format!(" if {}", expr_text(guard)));
                    body.extend(nested(guard));
                }
                body.extend(match a.body.as_ref() {
                    Expr::Block(b) => block(&b.block),
                    other => expression(other),
                });
                step(a, "arm", text, body)
            }));
            step(m, "match", expr_text(&m.expr), children)
        }
        Expr::ForLoop(f) => step(
            f,
            "loop",
            label(
                f.label.as_ref(),
                format!("for {} in {}", show(&f.pat), expr_text(&f.expr)),
            ),
            block(&f.body),
        ),
        Expr::While(w) => step(
            w,
            "loop",
            label(w.label.as_ref(), format!("while {}", expr_text(&w.cond))),
            block(&w.body),
        ),
        Expr::Loop(l) => step(
            l,
            "loop",
            label(l.label.as_ref(), "loop".into()),
            block(&l.body),
        ),
        Expr::Return(r) => step(
            r,
            "return",
            r.expr
                .as_ref()
                .map_or_else(|| "()".into(), |v| expr_text(v)),
            r.expr.as_ref().map_or_else(Vec::new, |v| nested(v)),
        ),
        Expr::Break(b) => step(
            b,
            "break",
            {
                let value = b.expr.as_ref().map_or_else(String::new, |v| expr_text(v));
                match &b.label {
                    Some(l) if value.is_empty() => show(l),
                    Some(l) => format!("{} {value}", show(l)),
                    None => value,
                }
            },
            b.expr.as_ref().map_or_else(Vec::new, |v| nested(v)),
        ),
        Expr::Continue(c) => step(
            c,
            "continue",
            c.label.as_ref().map_or_else(String::new, show),
            Vec::new(),
        ),
        Expr::Block(b) => step(
            b,
            "block",
            label(b.label.as_ref(), String::new()),
            block(&b.block),
        ),
        Expr::Async(a) => step(
            a,
            "closure",
            if a.capture.is_some() {
                "async move"
            } else {
                "async"
            }
            .into(),
            block(&a.block),
        ),
        Expr::Unsafe(u) => step(u, "block", "unsafe".into(), block(&u.block)),
        Expr::TryBlock(t) => step(t, "block", "try".into(), block(&t.block)),
        Expr::Const(c) => step(c, "block", "const".into(), block(&c.block)),
        Expr::Try(t) => return nested(&Expr::Try(t.clone())),
        Expr::Closure(_) => return nested(e),
        Expr::Assign(_) | Expr::Binary(_)
            if matches!(e, Expr::Assign(_))
                || matches!(e, Expr::Binary(b) if matches!(b.op, syn::BinOp::AddAssign(_) | syn::BinOp::SubAssign(_) | syn::BinOp::MulAssign(_) | syn::BinOp::DivAssign(_) | syn::BinOp::RemAssign(_) | syn::BinOp::BitXorAssign(_) | syn::BinOp::BitAndAssign(_) | syn::BinOp::BitOrAssign(_) | syn::BinOp::ShlAssign(_) | syn::BinOp::ShrAssign(_))) =>
        {
            step(e, "assign", expr_text(e), nested(e))
        }
        Expr::Call(_) | Expr::MethodCall(_) | Expr::Await(_) => {
            let mut s = step(e, "call", expr_text(e), nested(e));
            s.call_shape = call_shape(e);
            s.call_target = call_target(e);
            s
        }
        Expr::Macro(_) | Expr::Verbatim(_) => step(e, "opaque", expr_text(e), Vec::new()),
        _ => step(e, "value", expr_text(e), nested(e)),
    };
    s.arithmetic = match e {
        Expr::Return(r) => r.expr.as_deref().and_then(crate::arithmetic::extract),
        Expr::Assign(a) => crate::arithmetic::extract(&a.right),
        _ => crate::arithmetic::extract(e),
    };
    if let Expr::Macro(m) = e {
        s.assertion = assertion(&m.mac);
    }
    if let Expr::If(i) = e
        && i.else_branch.is_none()
    {
        s.direct_exit = direct_exit(&i.then_branch);
    }
    if let Expr::Call(c) = e
        && let Expr::Path(p) = c.func.as_ref()
    {
        s.explicit_drop = matches!(
            show(&p.path).as_str(),
            "drop" | "std::mem::drop" | "core::mem::drop"
        );
    }
    s.waits = match e {
        Expr::If(i) => has_await(&i.cond),
        Expr::Match(m) => has_await(&m.expr),
        Expr::Await(_) => true,
        _ => false,
    };
    vec![s]
}

fn direct_exit(body: &syn::Block) -> Option<String> {
    let [syn::Stmt::Expr(only, _)] = body.stmts.as_slice() else {
        return None;
    };
    match only {
        Expr::Return(v) if v.attrs.is_empty() => Some(show(v)),
        Expr::Break(v) if v.attrs.is_empty() => Some(show(v)),
        Expr::Continue(v) if v.attrs.is_empty() => Some(show(v)),
        _ => None,
    }
}

fn has_await(e: &Expr) -> bool {
    match e {
        Expr::Await(_) => true,
        Expr::MethodCall(m) => has_await(&m.receiver),
        Expr::Paren(p) => has_await(&p.expr),
        Expr::Try(t) => has_await(&t.expr),
        Expr::Let(l) => has_await(&l.expr),
        _ => false,
    }
}

fn item_name(item: &Item) -> String {
    match item {
        Item::Fn(f) => format!("fn {}", f.sig.ident),
        Item::Struct(s) => format!("struct {}", s.ident),
        Item::Enum(e) => format!("enum {}", e.ident),
        Item::Impl(_) => "impl".into(),
        _ => show(item),
    }
}

pub(crate) struct Function<'a> {
    pub name: String,
    pub guards: Vec<String>,
    pub transformed: bool,
    pub owner: Option<&'a syn::ItemImpl>,
    pub sig: &'a syn::Signature,
    pub body: &'a syn::Block,
}

impl Function<'_> {
    pub fn start(&self) -> usize {
        self.sig.span().start().line
    }
    pub fn end(&self) -> usize {
        self.body.span().end().line
    }
    pub fn to_flow(&self) -> Flow {
        Flow {
            name: self.name.clone(),
            start: self.start(),
            end: self.end(),
            guards: self.guards.clone(),
            steps: block(self.body),
            inputs: unshadowed(self.sig, self.body),
        }
    }
}

fn transformed(attrs: &[syn::Attribute]) -> bool {
    fn rewrites_item(meta: &syn::Meta) -> bool {
        if let syn::Meta::List(list) = meta
            && list.path.is_ident("cfg_attr")
        {
            let parsed = list.parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            );
            return !parsed.is_ok_and(|args| {
                !args.is_empty() && args.iter().skip(1).all(|m| !rewrites_item(m))
            });
        }
        !matches!(
            meta.path().get_ident().map(ToString::to_string).as_deref(),
            Some(
                "cfg"
                    | "macro_use"
                    | "doc"
                    | "inline"
                    | "allow"
                    | "warn"
                    | "deny"
                    | "forbid"
                    | "expect"
                    | "must_use"
                    | "deprecated"
                    | "test"
                    | "ignore"
                    | "cold"
                    | "track_caller"
                    | "rustfmt_skip"
                    | "no_std"
                    | "no_main"
            )
        )
    }
    attrs.iter().any(|a| rewrites_item(&a.meta))
}

// Without name resolution a shadowed parameter cannot be treated as a typed
// input at every occurrence, including inside patterns and nested closures.
fn unshadowed(sig: &syn::Signature, body: &syn::Block) -> BTreeMap<String, String> {
    struct Args(BTreeMap<String, String>);
    impl<'ast> Visit<'ast> for Args {
        fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
            self.0.remove(&pat.ident.to_string());
            syn::visit::visit_pat_ident(self, pat);
        }
    }
    let mut args = Args(BTreeMap::new());
    for input in &sig.inputs {
        if let syn::FnArg::Typed(p) = input
            && let syn::Pat::Ident(name) = p.pat.as_ref()
            && name.by_ref.is_none()
            && name.subpat.is_none()
            && p.attrs.is_empty()
            && let syn::Type::Path(ty) = p.ty.as_ref()
            && ty.qself.is_none()
            && let Some(id) = ty.path.get_ident()
            && crate::predicates::scalar(&id.to_string())
        {
            args.0.insert(name.ident.to_string(), id.to_string());
        }
    }
    if !args.0.is_empty() {
        args.visit_block(body);
    }
    args.0
}

fn functions<'a>(
    items: &'a [Item],
    prefix: &str,
    parents: &[String],
    outer_transform: bool,
    out: &mut Vec<Function<'a>>,
) {
    let active = |attrs: &[syn::Attribute]| {
        parents
            .iter()
            .cloned()
            .chain(compile_guards(attrs))
            .collect::<Vec<_>>()
    };
    let join = |name: &str| {
        if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}::{name}")
        }
    };
    for item in items {
        match item {
            Item::Fn(f) => out.push(Function {
                name: join(&f.sig.ident.to_string()),
                guards: active(&f.attrs),
                transformed: outer_transform || transformed(&f.attrs),
                owner: None,
                sig: &f.sig,
                body: &f.block,
            }),
            Item::Mod(m) => {
                if let Some((_, items)) = &m.content {
                    functions(
                        items,
                        &join(&m.ident.to_string()),
                        &active(&m.attrs),
                        outer_transform || transformed(&m.attrs),
                        out,
                    );
                }
            }
            Item::Impl(i) => {
                let ty = match i.self_ty.as_ref() {
                    syn::Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
                    _ => None,
                };
                if let Some(ty) = ty {
                    for member in &i.items {
                        if let syn::ImplItem::Fn(f) = member {
                            out.push(Function {
                                name: join(&format!("{ty}::{}", f.sig.ident)),
                                guards: active(&i.attrs)
                                    .into_iter()
                                    .chain(compile_guards(&f.attrs))
                                    .collect(),
                                transformed: outer_transform
                                    || transformed(&i.attrs)
                                    || transformed(&f.attrs),
                                owner: Some(i),
                                sig: &f.sig,
                                body: &f.block,
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

struct Closures<'a> {
    target: &'a str,
    found: Vec<&'a syn::ExprClosure>,
}

impl<'ast> Visit<'ast> for Closures<'ast> {
    fn visit_expr_call(&mut self, e: &'ast syn::ExprCall) {
        let matches = matches!(e.func.as_ref(), Expr::Path(p) if p.path.segments.last().is_some_and(|s| s.ident == self.target));
        if matches {
            self.found.extend(e.args.iter().filter_map(|a| {
                if let Expr::Closure(c) = a {
                    Some(c)
                } else {
                    None
                }
            }));
        }
        syn::visit::visit_expr_call(self, e);
    }
    fn visit_expr_method_call(&mut self, e: &'ast syn::ExprMethodCall) {
        if e.method == self.target {
            self.found.extend(e.args.iter().filter_map(|a| {
                if let Expr::Closure(c) = a {
                    Some(c)
                } else {
                    None
                }
            }));
        }
        syn::visit::visit_expr_method_call(self, e);
    }
}

/// Extract every written function and method in a file, including conditional items.
pub fn all(text: &str) -> Result<Vec<Flow>> {
    crate::project::with_stack(circuit_model::stack::source_stack(text), || all_inner(text))?
}
fn all_inner(text: &str) -> Result<Vec<Flow>> {
    let file = syn::parse_file(text).context("Не удалось разобрать Rust")?;
    Ok(functions_in(&file))
}

pub(crate) fn functions_in(file: &syn::File) -> Vec<Flow> {
    ast_functions(file).iter().map(Function::to_flow).collect()
}

pub(crate) fn ast_functions(file: &syn::File) -> Vec<Function<'_>> {
    let mut found = Vec::new();
    functions(
        &file.items,
        "",
        &compile_guards(&file.attrs),
        transformed(&file.attrs),
        &mut found,
    );
    found
}

/// Extract the written control flow. Calls and macros remain opaque operations.
pub fn extract(text: &str, selector: &str) -> Result<Flow> {
    crate::project::with_stack(circuit_model::stack::source_stack(text), || {
        extract_inner(text, selector)
    })?
}
fn extract_inner(text: &str, selector: &str) -> Result<Flow> {
    let file = syn::parse_file(text).context("Не удалось разобрать Rust")?;
    let (function, closure) = selector
        .split_once('@')
        .map_or((selector, None), |(f, c)| (f, Some(c)));
    ensure!(!function.is_empty(), "Укажите функцию");
    let all = ast_functions(&file);
    let matches: Vec<_> = all
        .iter()
        .filter(|f| {
            f.name == function
                || f.name
                    .strip_suffix(function)
                    .is_some_and(|p| p.ends_with("::"))
        })
        .collect();
    if matches.len() != 1 {
        bail!("Для {function} найдено функций · {}", matches.len());
    }
    let f = matches[0];
    let (start, end, steps) = if let Some(target) = closure {
        ensure!(
            !target.is_empty() && !target.contains('@'),
            "Укажите имя вызова с замыканием"
        );
        let mut found = Closures {
            target,
            found: Vec::new(),
        };
        found.visit_block(f.body);
        ensure!(
            found.found.len() == 1,
            "Для {selector} найдено замыканий · {}",
            found.found.len()
        );
        let c = found.found[0];
        let steps = match c.body.as_ref() {
            Expr::Block(b) => block(&b.block),
            body => expression(body),
        };
        (c.span().start().line, c.span().end().line, steps)
    } else {
        (
            f.sig.span().start().line,
            f.body.span().end().line,
            block(f.body),
        )
    };
    Ok(Flow {
        name: selector.into(),
        inputs: unshadowed(f.sig, f.body),
        guards: f.guards.clone(),
        start,
        end,
        steps,
    })
}

/// A compact text view of the same tree, preserving branch order and source lines.
pub fn outline(flow: &Flow) -> String {
    fn append(steps: &[Step], depth: usize, result: &mut String) {
        for s in steps {
            let label = match s.kind.as_str() {
                "if" => "Если",
                "else" => "Иначе",
                "match" => "Выбор",
                "arm" => "Вариант",
                "loop" => "Цикл",
                "return" => "Вернуть",
                "break" => "Прервать",
                "continue" => "Продолжить",
                "value" => "Результат",
                "let" => "Пусть",
                "call" => "Вызов",
                "assign" => "Присвоить",
                "opaque" => "Операция",
                "closure" => "Замыкание",
                "try" => "Передать ошибку через ?",
                "block" => "Блок",
                _ => &s.kind,
            };
            result.push_str(&"  ".repeat(depth));
            for g in &s.guards {
                result.push_str(&format!("[{g}] "));
            }
            result.push_str(&format!(
                "{} · {}{}\n",
                s.start,
                label,
                if s.text.is_empty() {
                    String::new()
                } else {
                    format!(" {}", s.text)
                }
            ));
            append(&s.children, depth + 1, result);
        }
    }
    let mut result = format!("{} · строки {}–{}\n", flow.name, flow.start, flow.end);
    for g in &flow.guards {
        result.push_str(&format!("[{g}]\n"));
    }
    append(&flow.steps, 0, &mut result);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_build_conditions_from_runtime_control_flow() -> Result<()> {
        let f = extract(
            r#"
            #[cfg(feature = "io")]
            mod backend {
                #[cfg_attr(unix, inline)]
                fn run() {
                    #[cfg(target_arch = "wasm32")]
                    { return; }
                    let m = Message { bytes: 0, batch };
                    spawn(async move { drop(m); tx.send(Ready).await; });
                }
            }"#,
            "run",
        )?;
        assert_eq!(f.guards.len(), 2);
        assert!(f.steps[0].guards[0].contains("wasm32"));
        assert!(f.steps[1].guards.is_empty());
        assert!(f.steps[1].text.contains("bytes: 0"));
        assert_eq!(f.steps[2].children[0].text, "async move");
        assert_eq!(f.steps[2].children[0].children[0].text, "drop(m)");
        assert!(outline(&f).contains("wasm32"));
        Ok(())
    }

    #[test]
    fn retains_branches_and_early_exits_in_order() -> Result<()> {
        let source = r#"
fn decide(input: Option<u32>) -> Result<u32, ()> {
    if let Some(v) = input {
        if v > 7 { return Ok(v); } else { return Ok(7); }
    }
    let x = fetch()?;
    match x {
        0 => Err(()),
        n if n > 10 => Ok(n),
        _ => Ok(0),
    }
}"#;
        let f = extract(source, "decide")?;
        assert_eq!((f.start, f.end), (2, 12));
        assert_eq!(
            f.steps.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>(),
            ["if", "let", "match"]
        );
        assert_eq!(f.steps[0].text, "let Some(v) = input");
        let branch = &f.steps[0].children[0];
        assert_eq!((&*branch.kind, &*branch.text), ("if", "v > 7"));
        assert_eq!(branch.children[0].kind, "return");
        assert_eq!(branch.children[0].text, "Ok(v)");
        assert_eq!(branch.children[1].kind, "else");
        assert_eq!(f.steps[1].children[0].kind, "try");
        assert_eq!(f.steps[1].children[0].text, "fetch()");
        assert_eq!(f.steps[2].children[1].text, "n if n > 10");
        assert!(outline(&f).contains("Передать ошибку через ? fetch()"));
        let json = serde_json::to_string(&f)?;
        let roundtrip: Flow = serde_json::from_str(&json)?;
        assert_eq!(outline(&f), outline(&roundtrip));
        Ok(())
    }

    #[test]
    fn tracks_closures_without_duplicating_bodies() -> Result<()> {
        let source = r#"
fn run() {
    outer(poll_fn(|cx| {
        if stopped() { return Ready(None); }
        match register(cx) { Some(id) => keep(id), None => return Ready(None) }
        Pending
    })).finish();
}"#;
        let f = extract(source, "run")?;
        assert_eq!(f.steps.len(), 1);
        assert_eq!(f.steps[0].kind, "call");
        assert_eq!(f.steps[0].text, "outer(poll_fn(|cx| …)).finish()");
        assert_eq!(f.steps[0].children[0].kind, "closure");
        let closure = extract(source, "run@poll_fn")?;
        assert_eq!(
            closure
                .steps
                .iter()
                .map(|s| s.kind.as_str())
                .collect::<Vec<_>>(),
            ["if", "match", "value"]
        );
        assert_eq!(closure.steps[1].children[1].children[0].kind, "return");
        assert!(!f.steps[0].text.contains("stopped"));
        Ok(())
    }

    #[test]
    fn tracks_loops_assignments_and_macro_boundaries() -> Result<()> {
        let source = r#"
impl Thing {
    fn scan(&mut self) {
        for n in 0..10 {
            if n == 3 { continue; }
            self.count += n;
            if n == 5 { break; }
        }
        println!("done");
    }
}"#;
        let f = extract(source, "Thing::scan")?;
        assert_eq!(f.steps[0].kind, "loop");
        assert_eq!(f.steps[0].text, "for n in 0..10");
        let body = &f.steps[0].children;
        assert_eq!(body[0].children[0].kind, "continue");
        assert_eq!(
            (&*body[1].kind, &*body[1].text),
            ("assign", "self.count += n")
        );
        assert_eq!(body[2].children[0].kind, "break");
        assert_eq!(f.steps[1].kind, "opaque");
        Ok(())
    }

    #[test]
    fn rejects_ambiguous_names_and_closures() -> Result<()> {
        let source = "mod a { fn f() {} } mod b { fn f() {} } impl T { fn f() {} }";
        assert!(extract(source, "f").is_err());
        assert!(extract(source, "a::f").is_ok());
        assert!(extract(source, "T::f").is_ok());
        let closures = "fn f() { poll_fn(|_| 1); poll_fn(|_| 2); }";
        assert!(extract(closures, "f@poll_fn").is_err());
        assert!(extract(closures, "f@unknown").is_err());
        Ok(())
    }
}
