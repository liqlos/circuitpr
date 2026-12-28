use super::infer;
use anyhow::{Context, Result, bail};
use circuit_model::{Expr, Schema, Value};
use std::{cell::RefCell, collections::BTreeMap};
use syn::{BinOp, Expr as Syntax, UnOp};

struct Parser<'a> {
    schema: &'a Schema,
    env: BTreeMap<String, String>,
    hints: RefCell<BTreeMap<usize, Option<String>>>,
}
impl Parser<'_> {
    fn hint(&self, e: &Syntax) -> Option<String> {
        let key = std::ptr::from_ref(e) as usize;
        if let Some(hint) = self.hints.borrow().get(&key) {
            return hint.clone();
        }
        let hint = super::grow(|| self.hint_inner(e));
        self.hints.borrow_mut().insert(key, hint.clone());
        hint
    }
    fn hint_inner(&self, e: &Syntax) -> Option<String> {
        match e {
            Syntax::Path(p) => self.env.get(&p.path.get_ident()?.to_string()).cloned(),
            Syntax::Lit(l) => match &l.lit {
                syn::Lit::Bool(_) => Some("bool".into()),
                syn::Lit::Int(n) if !n.suffix().is_empty() => Some(n.suffix().into()),
                _ => None,
            },
            Syntax::Paren(p) => self.hint(&p.expr),
            Syntax::Group(p) => self.hint(&p.expr),
            Syntax::Binary(b) => match b.op {
                BinOp::Eq(_)
                | BinOp::Ne(_)
                | BinOp::Lt(_)
                | BinOp::Le(_)
                | BinOp::Gt(_)
                | BinOp::Ge(_)
                | BinOp::And(_)
                | BinOp::Or(_) => Some("bool".into()),
                _ => self.hint(&b.left).or_else(|| self.hint(&b.right)),
            },
            Syntax::Field(f) => {
                let syn::Member::Unnamed(index) = &f.member else {
                    return None;
                };
                let ty = self.hint(&f.base)?;
                super::tuple_fields(&ty)?.get(index.index as usize).cloned()
            }
            Syntax::Unary(u) => self.hint(&u.expr),
            Syntax::MethodCall(c) => self.hint(&c.receiver),
            Syntax::If(i) => i.then_branch.stmts.last().and_then(|s| match s {
                syn::Stmt::Expr(e, None) => self.hint(e),
                _ => None,
            }),
            Syntax::Call(c) => {
                let Syntax::Path(p) = &*c.func else {
                    return None;
                };
                let name = p
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::");
                if matches!(name.as_str(), "min" | "max" | "div_ceil") {
                    return c.args.iter().find_map(|e| self.hint(e));
                }
                let target = if name == "call" {
                    let Syntax::Lit(l) = c.args.first()? else {
                        return None;
                    };
                    let syn::Lit::Str(s) = &l.lit else {
                        return None;
                    };
                    s.value()
                } else {
                    name
                };
                let n = self.schema.node(&target)?;
                Some(super::tuple(
                    &n.outputs.iter().map(|p| p.ty.clone()).collect::<Vec<_>>(),
                ))
            }
            Syntax::Cast(c) => match &*c.ty {
                syn::Type::Path(p) => p.path.get_ident().map(ToString::to_string),
                _ => None,
            },
            _ => None,
        }
    }
    fn parse(&self, e: &Syntax, expected: Option<&str>) -> Result<Expr> {
        super::grow(|| self.parse_inner(e, expected))
    }
    fn parse_inner(&self, e: &Syntax, expected: Option<&str>) -> Result<Expr> {
        let op = |name: &str, args: Vec<Expr>| Expr::op(name, args);
        match e {
            Syntax::Paren(p) => self.parse(&p.expr, expected),
            Syntax::Group(p) => self.parse(&p.expr, expected),
            Syntax::Path(p) => {
                let name = p
                    .path
                    .get_ident()
                    .context("expected a local name")?
                    .to_string();
                if !self.env.contains_key(&name) {
                    bail!("unknown name {name}")
                }
                Ok(Expr::var(name))
            }
            Syntax::Lit(l) => match &l.lit {
                syn::Lit::Bool(b) => Ok(Expr::Val(Value::Bool(b.value))),
                syn::Lit::Int(n) => {
                    let ty = if n.suffix().is_empty() {
                        expected.context("integer type is ambiguous")?
                    } else {
                        n.suffix()
                    };
                    let v = n.base10_parse::<i128>()?;
                    Ok(Expr::Val(
                        Value::integer(ty, v).context("integer out of range or invalid type")?,
                    ))
                }
                _ => bail!("only integer and boolean literals are supported"),
            },
            Syntax::Unary(u) => match u.op {
                UnOp::Not(_) => {
                    let ty = self.hint(&u.expr).or_else(|| expected.map(str::to_owned));
                    let boolean = ty.as_deref() == Some("bool");
                    Ok(op(
                        if boolean { "not" } else { "bitnot" },
                        vec![self.parse(&u.expr, ty.as_deref())?],
                    ))
                }
                UnOp::Neg(_) => {
                    if let Syntax::Lit(l) = &*u.expr
                        && let syn::Lit::Int(n) = &l.lit
                    {
                        let ty = if n.suffix().is_empty() {
                            expected.context("signed type is ambiguous")?
                        } else {
                            n.suffix()
                        };
                        let val = -n.base10_parse::<i128>()?;
                        return Ok(Expr::Val(
                            Value::integer(ty, val).context("negative integer out of range")?,
                        ));
                    }
                    Ok(op("neg_exact", vec![self.parse(&u.expr, expected)?]))
                }
                _ => bail!("unsupported unary operator"),
            },
            Syntax::Binary(b) => {
                let (name, logic, comparison) = match b.op {
                    BinOp::Eq(_) => ("eq", false, true),
                    BinOp::Ne(_) => ("ne", false, true),
                    BinOp::Lt(_) => ("lt", false, true),
                    BinOp::Le(_) => ("le", false, true),
                    BinOp::Gt(_) => ("gt", false, true),
                    BinOp::Ge(_) => ("ge", false, true),
                    BinOp::And(_) => ("and", true, false),
                    BinOp::Or(_) => ("or", true, false),
                    BinOp::Add(_) => ("add_exact", false, false),
                    BinOp::Sub(_) => ("sub_exact", false, false),
                    BinOp::Mul(_) => ("mul_exact", false, false),
                    BinOp::Div(_) => ("div", false, false),
                    BinOp::Rem(_) => ("rem", false, false),
                    BinOp::BitAnd(_) => ("bitand", false, false),
                    BinOp::BitOr(_) => ("bitor", false, false),
                    BinOp::BitXor(_) => ("bitxor", false, false),
                    BinOp::Shl(_) => ("shl", false, false),
                    BinOp::Shr(_) => ("shr", false, false),
                    _ => bail!("unsupported binary operator"),
                };
                let ty = if logic {
                    Some("bool".into())
                } else {
                    self.hint(&b.left)
                        .filter(|t| t != "bool" || comparison)
                        .or_else(|| self.hint(&b.right).filter(|t| t != "bool" || comparison))
                        .or_else(|| {
                            if comparison {
                                None
                            } else {
                                expected.map(str::to_owned)
                            }
                        })
                };
                Ok(op(
                    name,
                    vec![
                        self.parse(&b.left, ty.as_deref())?,
                        self.parse(&b.right, ty.as_deref())?,
                    ],
                ))
            }
            Syntax::If(i) => {
                let (_, other) = i.else_branch.as_ref().context("if needs else")?;
                Ok(op(
                    "if",
                    vec![
                        self.parse(&i.cond, Some("bool"))?,
                        self.block(&i.then_branch, expected)?,
                        self.parse(other, expected)?,
                    ],
                ))
            }
            Syntax::Block(b) => self.block(&b.block, expected),
            Syntax::Call(c) => {
                let Syntax::Path(p) = &*c.func else {
                    bail!("expected function name")
                };
                let name = p
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::");
                let mut args = c.args.iter();
                if name == "if_expr" || name == "if" {
                    let xs = c.args.iter().collect::<Vec<_>>();
                    if xs.len() != 3 {
                        bail!("if requires three arguments")
                    }
                    return Ok(op(
                        "if",
                        vec![
                            self.parse(xs[0], Some("bool"))?,
                            self.parse(xs[1], expected)?,
                            self.parse(xs[2], expected)?,
                        ],
                    ));
                }
                if matches!(name.as_str(), "min" | "max" | "div_ceil") {
                    let xs = c.args.iter().collect::<Vec<_>>();
                    if xs.len() != 2 {
                        bail!("{name} requires two arguments")
                    }
                    let ty = self
                        .hint(xs[0])
                        .or_else(|| self.hint(xs[1]))
                        .or_else(|| expected.map(str::to_owned));
                    return Ok(op(
                        &name,
                        vec![
                            self.parse(xs[0], ty.as_deref())?,
                            self.parse(xs[1], ty.as_deref())?,
                        ],
                    ));
                }
                let target = if name == "call" {
                    let Some(Syntax::Lit(l)) = args.next() else {
                        bail!("call requires a string node ID")
                    };
                    let syn::Lit::Str(s) = &l.lit else {
                        bail!("call requires a string node ID")
                    };
                    s.value()
                } else {
                    name
                };
                let node = self
                    .schema
                    .node(&target)
                    .with_context(|| format!("unknown function {target}"))?;
                if args.len() != node.inputs.len() {
                    bail!("wrong argument count for {target}")
                }
                let args = args
                    .zip(&node.inputs)
                    .map(|(a, p)| self.parse(a, Some(&p.ty)))
                    .collect::<Result<Vec<_>>>()?;
                Ok(op(&format!("call:{target}"), args))
            }
            Syntax::MethodCall(c) => {
                let method = c.method.to_string();
                let name = match method.as_str() {
                    "wrapping_add" => "add_wrapping",
                    "wrapping_sub" => "sub_wrapping",
                    "wrapping_mul" => "mul_wrapping",
                    "saturating_add" => "add_saturating",
                    "saturating_sub" => "sub_saturating",
                    "saturating_mul" => "mul_saturating",
                    "min" => "min",
                    "max" => "max",
                    "div_ceil" => "div_ceil",
                    _ => bail!("unsupported method {method}"),
                };
                if c.args.len() != 1 || c.turbofish.is_some() {
                    bail!("invalid method arguments")
                }
                let ty = self
                    .hint(&c.receiver)
                    .or_else(|| self.hint(&c.args[0]))
                    .or_else(|| expected.map(str::to_owned));
                Ok(op(
                    name,
                    vec![
                        self.parse(&c.receiver, ty.as_deref())?,
                        self.parse(&c.args[0], ty.as_deref())?,
                    ],
                ))
            }
            Syntax::Cast(c) => {
                let syn::Type::Path(p) = &*c.ty else {
                    bail!("invalid cast type")
                };
                let ty = p.path.get_ident().context("invalid cast type")?.to_string();
                let source = self.hint(&c.expr).or_else(|| Some(ty.clone()));
                Ok(op(
                    &format!("cast:{ty}"),
                    vec![self.parse(&c.expr, source.as_deref())?],
                ))
            }
            Syntax::Tuple(t) => Ok(op(
                "tuple",
                t.elems
                    .iter()
                    .map(|e| self.parse(e, None))
                    .collect::<Result<Vec<_>>>()?,
            )),
            Syntax::Field(f) => {
                let syn::Member::Unnamed(i) = &f.member else {
                    bail!("only tuple fields are supported")
                };
                Ok(op(
                    &format!("field:{}", i.index),
                    vec![self.parse(&f.base, None)?],
                ))
            }
            _ => bail!("unsupported expression"),
        }
    }
    fn block(&self, b: &syn::Block, expected: Option<&str>) -> Result<Expr> {
        match b.stmts.as_slice() {
            [syn::Stmt::Expr(e, None)] => self.parse(e, expected),
            _ => bail!("block must contain a single expression"),
        }
    }
}
// Translate editor symbols only outside string literals, which may hold node IDs.
fn normalize(text: &str, compact_if: bool) -> String {
    let mut out = String::new();
    let mut plain = String::new();
    let mut quoted = false;
    let mut escape = false;
    let flush = |plain: &mut String, out: &mut String| {
        let mut p = plain
            .replace('≥', ">=")
            .replace('≤', "<=")
            .replace('≠', "!=");
        if compact_if {
            p = p.replace("if(", "if_expr(").replace("if (", "if_expr(");
        }
        out.push_str(&p);
        plain.clear();
    };
    for c in text.chars() {
        if quoted {
            out.push(c);
            if escape {
                escape = false
            } else if c == '\\' {
                escape = true
            } else if c == '"' {
                quoted = false
            }
        } else if c == '"' {
            flush(&mut plain, &mut out);
            out.push(c);
            quoted = true;
        } else {
            plain.push(c)
        }
    }
    flush(&mut plain, &mut out);
    out
}
/// Parse a pure expression in the context immediately before a binding.
/// An empty binding name means the end of the node.
pub fn parse_formula(
    text: &str,
    expected_type: &str,
    schema: &Schema,
    node: &str,
    binding: &str,
) -> Result<Expr> {
    let size = circuit_model::stack::source_stack(text);
    let run = || parse_formula_inner(text, expected_type, schema, node, binding);
    if stacker::remaining_stack().is_some_and(|remaining| remaining >= size) {
        run()
    } else {
        stacker::grow(size, run)
    }
}
fn parse_formula_inner(
    text: &str,
    expected_type: &str,
    schema: &Schema,
    node: &str,
    binding: &str,
) -> Result<Expr> {
    let node = schema.node(node).context("unknown node")?;
    let mut env: BTreeMap<_, _> = node
        .inputs
        .iter()
        .map(|p| (p.id.clone(), p.ty.clone()))
        .collect();
    let mut found = binding.is_empty();
    for b in &node.bindings {
        if b.id == binding {
            found = true;
            break;
        }
        let ty = super::infer_op(&b.op, &b.args, &env, schema).map_err(anyhow::Error::msg)?;
        env.insert(b.id.clone(), ty);
    }
    if !found {
        bail!("unknown binding {binding}")
    }
    let normalized = normalize(text, false);
    let syntax: syn::Expr = match syn::parse_str(&normalized) {
        Ok(e) => e,
        Err(_) => syn::parse_str(&normalize(text, true))?,
    };
    let parser = Parser {
        schema,
        env,
        hints: RefCell::new(BTreeMap::new()),
    };
    let expr = parser.parse(&syntax, Some(expected_type))?;
    let actual = infer(&expr, &parser.env, schema).map_err(anyhow::Error::msg)?;
    if actual != expected_type {
        bail!("expected {expected_type}, got {actual}")
    }
    Ok(expr)
}
/// Render an expression in the editable formula language. Typed literals retain
/// their type independently of the surrounding expression.
pub fn format_formula(expr: &Expr) -> String {
    let mut out = String::new();
    write_formula(expr, &mut out);
    out
}

fn write_formula(expr: &Expr, out: &mut String) {
    super::grow(|| write_formula_inner(expr, out));
}

fn write_formula_inner(expr: &Expr, out: &mut String) {
    use std::fmt::Write;
    fn args_into(args: &[Expr], out: &mut String) {
        for (i, arg) in args.iter().enumerate() {
            if i != 0 {
                out.push_str(", ");
            }
            write_formula(arg, out);
        }
    }
    fn value_into(value: &Value, out: &mut String) {
        super::grow(|| match value {
            Value::Bool(b) => {
                let _ = write!(out, "{b}");
            }
            Value::Tuple(xs) => {
                out.push('(');
                for x in xs {
                    value_into(x, out);
                    out.push(',');
                }
                out.push(')');
            }
            v => {
                let _ = write!(out, "{}{}", v.as_int().unwrap_or_default(), v.ty());
            }
        });
    }
    match expr {
        Expr::Ref(s) => out.push_str(s),
        Expr::Val(v) => value_into(v, out),
        Expr::Op { op, args } => {
            let infix = match op.as_str() {
                "eq" => Some("=="),
                "ne" => Some("!="),
                "lt" => Some("<"),
                "le" => Some("<="),
                "gt" => Some(">"),
                "ge" => Some(">="),
                "and" => Some("&&"),
                "or" => Some("||"),
                "add_exact" => Some("+"),
                "sub_exact" => Some("-"),
                "mul_exact" => Some("*"),
                "div" => Some("/"),
                "rem" => Some("%"),
                "bitand" => Some("&"),
                "bitor" => Some("|"),
                "bitxor" => Some("^"),
                "shl" => Some("<<"),
                "shr" => Some(">>"),
                _ => None,
            };
            if let (Some(op), [x, y]) = (infix, args.as_slice()) {
                out.push('(');
                write_formula(x, out);
                out.push(' ');
                out.push_str(op);
                out.push(' ');
                write_formula(y, out);
                out.push(')');
                return;
            }
            match (op.as_str(), args.as_slice()) {
                ("identity", [x]) => write_formula(x, out),
                ("if", [c, x, y]) => {
                    out.push_str("if ");
                    write_formula(c, out);
                    out.push_str(" { ");
                    write_formula(x, out);
                    out.push_str(" } else { ");
                    write_formula(y, out);
                    out.push_str(" }");
                }
                ("not" | "bitnot" | "neg_exact", [x]) => {
                    out.push_str(if op == "neg_exact" { "-(" } else { "!(" });
                    write_formula(x, out);
                    out.push(')');
                }
                ("min" | "max" | "div_ceil", [x, y]) => {
                    out.push_str(op);
                    out.push('(');
                    write_formula(x, out);
                    out.push_str(", ");
                    write_formula(y, out);
                    out.push(')');
                }
                (
                    "add_wrapping" | "sub_wrapping" | "mul_wrapping" | "add_saturating"
                    | "sub_saturating" | "mul_saturating",
                    [x, y],
                ) => {
                    let (verb, mode) = op.split_once('_').unwrap();
                    out.push('(');
                    write_formula(x, out);
                    out.push_str(").");
                    out.push_str(mode);
                    out.push('_');
                    out.push_str(verb);
                    out.push('(');
                    write_formula(y, out);
                    out.push(')');
                }
                ("tuple", _) => {
                    out.push('(');
                    for x in args {
                        write_formula(x, out);
                        out.push(',');
                    }
                    out.push(')');
                }
                _ if op.starts_with("field:") && args.len() == 1 => {
                    out.push('(');
                    write_formula(&args[0], out);
                    out.push_str(").");
                    out.push_str(&op[6..]);
                }
                _ if op.starts_with("cast:") && args.len() == 1 => {
                    out.push('(');
                    write_formula(&args[0], out);
                    out.push_str(" as ");
                    out.push_str(&op[5..]);
                    out.push(')');
                }
                _ if op.starts_with("call:") => {
                    out.push_str("call(");
                    out.push_str(&serde_json::to_string(&op[5..]).unwrap_or_default());
                    if !args.is_empty() {
                        out.push_str(", ");
                        args_into(args, out);
                    }
                    out.push(')');
                }
                _ => {
                    out.push_str("unsupported_");
                    out.push_str(op);
                    out.push('(');
                    args_into(args, out);
                    out.push(')');
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_payout_binding_roundtrips() {
        let schema: Schema =
            serde_json::from_str(include_str!("../../../examples/payouts/circuit.json")).unwrap();
        for node in &schema.nodes {
            let mut env: BTreeMap<_, _> = node
                .inputs
                .iter()
                .map(|p| (p.id.clone(), p.ty.clone()))
                .collect();
            for binding in &node.bindings {
                let expr = binding.expr();
                let ty = infer(&expr, &env, &schema).unwrap();
                let text = format_formula(&expr);
                let parsed = parse_formula(&text, &ty, &schema, &node.id, &binding.id)
                    .unwrap_or_else(|e| panic!("{} / {}: {text}: {e:#}", node.id, binding.id));
                assert_eq!(expr, parsed, "{} / {}: {text}", node.id, binding.id);
                env.insert(binding.id.clone(), ty);
            }
        }
    }
}
