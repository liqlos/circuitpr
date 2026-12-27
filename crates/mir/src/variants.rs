use super::{
    Function, checked_option_parts, op, operand, operand_type, scalar_default, scalar_type,
};
use circuit_model::{Expr, Port, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub enum Variant<'a> {
    Option(&'a str),
    Result(&'a str, &'a str),
}

pub(super) fn standard(path: &str, expected: &str) -> bool {
    path.strip_prefix("std::")
        .or_else(|| path.strip_prefix("core::"))
        == Some(expected)
}
fn primitive(t: &str) -> bool {
    scalar_type(t) || t == "bool"
}
impl<'a> Variant<'a> {
    pub(super) fn returned(f: &'a Function) -> Option<Self> {
        let actual = f.locals.get("_0")?;
        if let Some(t) = f
            .ret
            .strip_prefix("Option<")
            .and_then(|s| s.strip_suffix('>'))
            && (primitive(t) || t == "usize")
            && standard(actual, &format!("option::{}", f.ret))
        {
            return Some(Self::Option(t));
        }
        let (ok, err) = f
            .ret
            .strip_prefix("Result<")?
            .strip_suffix('>')?
            .split_once(", ")?;
        (standard(actual, &format!("result::{}", f.ret))
            && [ok, err].iter().all(|t| primitive(t) || *t == "()"))
        .then_some(Self::Result(ok, err))
    }

    pub fn ports(self) -> Vec<Port> {
        match self {
            Self::Option(t) => vec![
                Port::new("variant.is_some", "bool"),
                if t == "usize" {
                    Port::new("variant.some_usize", "u64")
                } else {
                    Port::new("variant.some", t)
                },
            ],
            Self::Result(ok, err) => {
                let mut ports = vec![Port::new("variant.is_ok", "bool")];
                for (id, t) in [("variant.ok", ok), ("variant.err", err)] {
                    if t != "()" {
                        ports.push(Port::new(id, t))
                    }
                }
                ports
            }
        }
    }

    pub fn from_ports(ports: &'a [Port]) -> Option<Self> {
        let payload = |name: &str| ports.iter().find(|p| p.id == name).map(|p| p.ty.as_str());
        let shape = match ports.first()?.id.as_str() {
            "variant.is_some" if payload("variant.some_usize").is_some() => Self::Option("usize"),
            "variant.is_some" => Self::Option(payload("variant.some")?),
            "variant.is_ok" => Self::Result(
                payload("variant.ok").unwrap_or("()"),
                payload("variant.err").unwrap_or("()"),
            ),
            _ => return None,
        };
        let expected = shape.ports();
        (ports.iter().all(|p| primitive(&p.ty))
            && expected
                .iter()
                .map(|p| (&p.id, &p.ty))
                .eq(ports.iter().map(|p| (&p.id, &p.ty))))
        .then_some(shape)
    }

    pub(super) fn project(self, value: &Expr) -> Result<Vec<Expr>, String> {
        let Expr::Op { op: tag, args } = value else {
            return Err("missing return variant".into());
        };
        match self {
            Self::Option(t) => {
                let zero = scalar_default(if t == "usize" { "u64" } else { t })?;
                let (active, mut data) = if tag == "__then_some" && args.len() == 2 {
                    (args[0].clone(), args[1].clone())
                } else if tag == &format!("__none:{t}") && args.is_empty() {
                    return Ok(vec![Expr::Val(Value::Bool(false)), zero]);
                } else {
                    checked_option_parts(value, t)?
                };
                if t == "usize" {
                    // A narrow unsigned index is representable on every Rust
                    // target. Never treat general usize arithmetic as u64.
                    let Expr::Op {
                        op: marker,
                        mut args,
                    } = data
                    else {
                        return Err("missing index origin".into());
                    };
                    if marker != "__index" || args.len() != 1 {
                        return Err("unsupported usize expression".into());
                    }
                    data = op("cast:u64", vec![args.remove(0)]);
                }
                Ok(vec![active.clone(), op("if", vec![active, data, zero])])
            }
            Self::Result(ok, err) => {
                let success = match tag.as_str() {
                    "__ok" => true,
                    "__err" => false,
                    _ => return Err("missing Result constructor".into()),
                };
                let mut values = vec![Expr::Val(Value::Bool(success))];
                for (active, t) in [(success, ok), (!success, err)] {
                    if t != "()" {
                        values.push(if active {
                            args.first().cloned().ok_or("missing Result payload")?
                        } else {
                            scalar_default(t)?
                        });
                    }
                }
                Ok(values)
            }
        }
    }
}

pub(super) fn result_constructor(
    f: &Function,
    source: &str,
    env: &BTreeMap<String, Expr>,
) -> Result<Expr, String> {
    let Some(Variant::Result(ok, err)) = Variant::returned(f) else {
        return Err("not a standard Result".into());
    };
    let (s, folded) = source
        .strip_prefix("const ")
        .map_or((source, false), |v| (v, true));
    let body = s
        .strip_prefix(&format!("Result::<{ok}, {err}>::"))
        .ok_or("inconsistent Result type")?;
    let (name, raw) = body
        .strip_suffix(')')
        .and_then(|s| s.split_once('('))
        .ok_or("invalid Result constructor")?;
    let (tag, t) = match name {
        "Ok" => ("__ok", ok),
        "Err" => ("__err", err),
        _ => return Err("invalid Result variant".into()),
    };
    let literal;
    let raw = if folded {
        literal = format!("const {raw}");
        &literal
    } else {
        raw
    };
    if t == "()" && raw == "const ()" {
        return Ok(op(tag, vec![]));
    }
    if !primitive(t) || operand_type(raw, f) != Some(t) {
        return Err("inconsistent Result payload type".into());
    }
    Ok(op(tag, vec![operand(raw, env)?]))
}

// Text MIR abbreviates even user-defined traits as <Option<T> as Try>.
// Only bind that name in a source body with an actual '?' and no other
// way to invoke a user-supplied branch or residual conversion.
pub(super) fn uses_option_try(block: &syn::Block) -> bool {
    use syn::visit::Visit;
    struct Calls {
        question: bool,
        ambiguous: bool,
    }
    impl<'ast> Visit<'ast> for Calls {
        fn visit_expr(&mut self, e: &'ast syn::Expr) {
            use syn::Expr;
            match e {
                Expr::Try(_) => self.question = true,
                Expr::Call(call) if matches!(&*call.func, Expr::Path(p) if p.qself.is_none() && p.path.is_ident("Some")) =>
                    {}
                Expr::MethodCall(call)
                    if matches!(
                        call.method.to_string().as_str(),
                        "checked_add"
                            | "checked_sub"
                            | "checked_mul"
                            | "wrapping_add"
                            | "wrapping_sub"
                            | "wrapping_mul"
                            | "saturating_add"
                            | "saturating_sub"
                            | "saturating_mul"
                            | "then_some"
                    ) => {}
                Expr::Call(_)
                | Expr::MethodCall(_)
                | Expr::Closure(_)
                | Expr::Unsafe(_)
                | Expr::Async(_)
                | Expr::Await(_) => self.ambiguous = true,
                _ => {}
            }
            syn::visit::visit_expr(self, e)
        }
        fn visit_macro(&mut self, _: &'ast syn::Macro) {
            self.ambiguous = true;
        }
        fn visit_attribute(&mut self, _: &'ast syn::Attribute) {
            self.ambiguous = true;
        }
    }
    let mut calls = Calls {
        question: false,
        ambiguous: false,
    };
    calls.visit_block(block);
    calls.question && !calls.ambiguous
}

pub(super) fn option_scalar(path: &str) -> Option<&str> {
    path.strip_prefix("std::option::Option<")
        .or_else(|| path.strip_prefix("core::option::Option<"))?
        .strip_suffix('>')
        .filter(|t| primitive(t))
}

fn flow_type(path: &str, ty: &str) -> bool {
    primitive(ty)
        && ["std", "core"]
            .iter()
            .any(|lib| path == format!("{lib}::ops::ControlFlow<{lib}::option::Option<!>, {ty}>"))
}

pub(super) fn try_call(name: &str) -> bool {
    name.starts_with("<Option<")
        && (name.ends_with("> as Try>::branch")
            || name.ends_with("> as FromResidual<Option<!>>>::from_residual"))
}

pub(super) fn propagate(
    f: &Function,
    dst: &str,
    name: &str,
    args: &[&str],
    env: &BTreeMap<String, Expr>,
) -> Result<Expr, String> {
    let [arg] = args else {
        return Err("unsupported Try arguments".into());
    };
    let target = f.locals.get(dst).ok_or("missing Try destination")?;
    if let Some(ty) = operand_type(arg, f).and_then(option_scalar)
        && name == format!("<Option<{ty}> as Try>::branch")
        && flow_type(target, ty)
    {
        let (present, value) = checked_option_parts(&operand(arg, env)?, ty)?;
        return Ok(op(&format!("__flow:{ty}"), vec![present, value]));
    }
    if let Some(ty) = option_scalar(target)
        && name == format!("<Option<{ty}> as FromResidual<Option<!>>>::from_residual")
        && *arg == "const Option::<!>::None"
    {
        return Ok(op(&format!("__none:{ty}"), vec![]));
    }
    Err("unresolved Option propagation".into())
}

pub(super) fn continued(
    f: &Function,
    dst: &str,
    src: &str,
    env: &BTreeMap<String, Expr>,
) -> Result<Expr, String> {
    if let Some((ty, raw)) = src
        .strip_prefix("ControlFlow::<Option<!>, ")
        .and_then(|s| s.strip_suffix(')'))
        .and_then(|s| s.split_once(">::Continue("))
        && f.locals.get(dst).is_some_and(|t| flow_type(t, ty))
        && operand_type(raw, f) == Some(ty)
    {
        return Ok(op(&format!("__continue:{ty}"), vec![operand(raw, env)?]));
    }
    Err("inconsistent Option continuation".into())
}
