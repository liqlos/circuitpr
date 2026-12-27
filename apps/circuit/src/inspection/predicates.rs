//! Compare total scalar Rust conditions under explicitly supplied input types.
use circuit_execute::{Outcome, execute};
use circuit_model::{Binding, Expr, Node, Output, Port, Schema, Value};
use circuit_prove::{Condition, Interval, Status};
use quote::ToTokens;
use serde::Serialize;
use std::{collections::BTreeMap, time::Duration};
use syn::{BinOp, Expr as Rust, Lit, UnOp};

#[derive(Serialize)]
pub struct PredicateWitness {
    pub inputs: BTreeMap<String, Value>,
    pub before: bool,
    pub after: bool,
}

#[derive(Serialize)]
pub struct PredicateReport {
    pub scope: &'static str,
    pub assumptions: Vec<String>,
    pub context: Vec<Guard>,
    pub before: String,
    pub after: String,
    pub inputs: BTreeMap<String, String>,
    pub status: Status,
    pub witness: Option<PredicateWitness>,
    pub exact_condition: Option<Condition>,
    pub intervals: Vec<Interval>,
    pub regions: Vec<BTreeMap<String, Interval>>,
    pub intervals_complete: bool,
    pub queries: usize,
}

#[derive(Serialize)]
pub struct Guard {
    pub expression: String,
    pub required: bool,
}

pub(crate) fn scalar(ty: &str) -> bool {
    matches!(
        ty,
        "bool" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64"
    )
}
fn strip(e: &Rust) -> &Rust {
    match e {
        Rust::Paren(p) => strip(&p.expr),
        Rust::Group(g) => strip(&g.expr),
        _ => e,
    }
}
fn show(e: &Rust) -> String {
    e.to_token_stream().to_string()
}
fn atom(e: &Rust) -> bool {
    match strip(e) {
        Rust::Path(p) => p.qself.is_none() && p.path.segments.iter().all(|s| s.arguments.is_none()),
        Rust::Field(f) => atom(&f.base),
        _ => false,
    }
}
fn type_name(ty: &syn::Type) -> Option<String> {
    let syn::Type::Path(p) = ty else { return None };
    if p.qself.is_some() || p.path.segments.len() != 1 {
        return None;
    }
    let s = p.path.segments[0].ident.to_string();
    scalar(&s).then_some(s)
}
type Env = BTreeMap<String, (String, String)>;

fn known(e: &Rust, env: &Env) -> Option<String> {
    let e = strip(e);
    if atom(e) {
        return env.get(&show(e)).map(|(_, ty)| ty.clone());
    }
    match e {
        Rust::Lit(l) => match &l.lit {
            Lit::Bool(_) => Some("bool".into()),
            Lit::Int(i) if scalar(i.suffix()) && i.suffix() != "bool" => Some(i.suffix().into()),
            _ => None,
        },
        Rust::Unary(u) if matches!(u.op, UnOp::Not(_) | UnOp::Neg(_)) => known(&u.expr, env),
        Rust::Cast(c) => type_name(&c.ty),
        Rust::Binary(b)
            if matches!(
                b.op,
                BinOp::And(_)
                    | BinOp::Or(_)
                    | BinOp::Eq(_)
                    | BinOp::Ne(_)
                    | BinOp::Lt(_)
                    | BinOp::Le(_)
                    | BinOp::Gt(_)
                    | BinOp::Ge(_)
            ) =>
        {
            Some("bool".into())
        }
        _ => None,
    }
}

fn number(lit: &syn::LitInt, negative: bool, expected: Option<&str>) -> Option<(Expr, String)> {
    let ty = if lit.suffix().is_empty() {
        expected.unwrap_or("i32")
    } else {
        lit.suffix()
    };
    if !scalar(ty)
        || ty == "bool"
        || (negative && !ty.starts_with('i'))
        || expected.is_some_and(|t| t != ty)
    {
        return None;
    }
    let n: i128 = lit.base10_parse::<u128>().ok()?.try_into().ok()?;
    let n = if negative { -n } else { n };
    Some((Expr::Val(Value::integer(ty, n)?), ty.into()))
}

fn compile(
    e: &Rust,
    expected: Option<&str>,
    env: &Env,
    used: &mut BTreeMap<String, String>,
) -> Option<(Expr, String)> {
    let e = strip(e);
    if atom(e) {
        let (name, ty) = env.get(&show(e))?;
        if expected.is_some_and(|t| t != ty) {
            return None;
        }
        used.insert(name.clone(), ty.clone());
        return Some((Expr::var(name), ty.clone()));
    }
    let (expr, ty) = match e {
        Rust::Lit(l) => match &l.lit {
            Lit::Bool(b) => (Expr::Val(Value::Bool(b.value)), "bool".into()),
            Lit::Int(i) => return number(i, false, expected),
            _ => return None,
        },
        Rust::Unary(u) if matches!(u.op, UnOp::Neg(_)) => {
            let Rust::Lit(l) = strip(&u.expr) else {
                return None;
            };
            let Lit::Int(i) = &l.lit else { return None };
            return number(i, true, expected);
        }
        Rust::Unary(u) if matches!(u.op, UnOp::Not(_)) => {
            let (inner, ty) = compile(&u.expr, expected, env, used)?;
            let op = if ty == "bool" { "not" } else { "bitnot" };
            (Expr::op(op, [inner]), ty)
        }
        Rust::Cast(c) => {
            let target = type_name(&c.ty)?;
            if target == "bool" {
                return None;
            }
            let (inner, _) = compile(&c.expr, None, env, used)?;
            (Expr::op(format!("cast:{target}"), [inner]), target)
        }
        Rust::Binary(b) => {
            let (op, logic) = match b.op {
                BinOp::And(_) => ("and", true),
                BinOp::Or(_) => ("or", true),
                BinOp::Eq(_) => ("eq", false),
                BinOp::Ne(_) => ("ne", false),
                BinOp::Lt(_) => ("lt", false),
                BinOp::Le(_) => ("le", false),
                BinOp::Gt(_) => ("gt", false),
                BinOp::Ge(_) => ("ge", false),
                _ => return None,
            };
            let operand = if logic {
                "bool".into()
            } else {
                known(&b.left, env)
                    .or_else(|| known(&b.right, env))
                    .unwrap_or_else(|| "i32".into())
            };
            let (left, _) = compile(&b.left, Some(&operand), env, used)?;
            let (right, _) = compile(&b.right, Some(&operand), env, used)?;
            (Expr::op(op, [left, right]), "bool".into())
        }
        _ => return None,
    };
    if expected.is_some_and(|t| t != ty) {
        return None;
    }
    Some((expr, ty))
}

struct Fragment<'a> {
    left: Expr,
    right: Expr,
    inputs: BTreeMap<String, String>,
    before: &'a Rust,
    after: &'a Rust,
}

fn fragment<'a>(
    old: &'a Rust,
    new: &'a Rust,
    env: &Env,
    guards: &mut Vec<Guard>,
) -> Option<Fragment<'a>> {
    let mut used = BTreeMap::new();
    if let Some((a, _)) = compile(old, Some("bool"), env, &mut used)
        && let Some((b, _)) = compile(new, Some("bool"), env, &mut used)
    {
        return Some(Fragment {
            left: a,
            right: b,
            inputs: used,
            before: old,
            after: new,
        });
    }
    let (Rust::Binary(a), Rust::Binary(b)) = (strip(old), strip(new)) else {
        return None;
    };
    let required = match (&a.op, &b.op) {
        (BinOp::And(_), BinOp::And(_)) => true,
        (BinOp::Or(_), BinOp::Or(_)) => false,
        _ => return None,
    };
    let (x, y, guard) = if strip(&a.left) == strip(&b.left) && strip(&a.right) != strip(&b.right) {
        (&*a.right, &*b.right, &*a.left)
    } else if strip(&a.right) == strip(&b.right) && strip(&a.left) != strip(&b.left) {
        (&*a.left, &*b.left, &*a.right)
    } else {
        return None;
    };
    guards.push(Guard {
        expression: show(guard),
        required,
    });
    fragment(x, y, env, guards)
}

fn schema(expr: Expr, inputs: &BTreeMap<String, String>) -> Schema {
    Schema {
        entry: "condition".into(),
        nodes: vec![Node {
            id: "condition".into(),
            kind: "pure".into(),
            inputs: inputs
                .iter()
                .map(|(name, ty)| Port::new(name, ty))
                .collect(),
            bindings: vec![Binding::new("$result", expr)],
            results: vec![Output::new("$result")],
            ..Node::default()
        }],
        ..Schema::default()
    }
}

/// Inputs must be supplied from the original AST or another trusted type source.
/// Field accesses are treated as stable scalar inputs under the reported assumptions.
pub fn compare(
    old: &str,
    new: &str,
    types: &BTreeMap<String, String>,
    budget: Duration,
) -> Option<PredicateReport> {
    let old = syn::parse_str::<Rust>(old).ok()?;
    let new = syn::parse_str::<Rust>(new).ok()?;
    let mut env = Env::new();
    for (name, ty) in types {
        if !scalar(ty) {
            continue;
        }
        let Ok(e) = syn::parse_str::<Rust>(name) else {
            continue;
        };
        if !atom(&e) {
            continue;
        }
        if env
            .insert(show(strip(&e)), (name.clone(), ty.clone()))
            .is_some()
        {
            return None;
        }
    }
    let mut context = Vec::new();
    let Fragment {
        left: a,
        right: b,
        inputs,
        before: old,
        after: new,
    } = fragment(&old, &new, &env, &mut context)?;
    let left = schema(a, &inputs);
    let right = schema(b, &inputs);
    let proof = circuit_prove::compare(&left, &right, &crate::verify::options(budget));
    let mut status = proof.status;
    let witness = proof.witness.as_ref().and_then(|inputs| {
        let result = |s: &Schema| match execute(s, &s.entry, inputs, &Default::default()).outcome {
            Outcome::Returned { values } => match values.as_slice() {
                [Value::Bool(b)] => Some(*b),
                _ => None,
            },
            _ => None,
        };
        let before = result(&left)?;
        let after = result(&right)?;
        (before != after).then(|| PredicateWitness {
            inputs: inputs.clone(),
            before,
            after,
        })
    });
    let valid = status != Status::Refuted || witness.is_some();
    if !valid {
        status = Status::Open;
    }
    let scope = if context.is_empty() {
        "full_condition"
    } else {
        "changed_fragment"
    };
    let mut assumptions = vec![
        "Supplied types are Rust primitive scalar types with their standard operators.".into(),
        "Each named input is a stable, side-effect-free scalar value; inputs are independent.".into(),
        "The result concerns only the displayed condition or fragment, without reachability or whole-function claims.".into(),
        "A witness is a symbolic assignment; actual input correlations and reachability are unverified.".into(),
    ];
    if !context.is_empty() {
        assumptions.push("The surrounding operands are not verified; a fragment difference affects the full condition only in the indicated contexts, with normal evaluation.".into());
    }
    Some(PredicateReport {
        scope,
        assumptions,
        context,
        before: show(old),
        after: show(new),
        inputs,
        status,
        witness,
        exact_condition: valid.then_some(proof.exact_condition).flatten(),
        intervals: if valid { proof.intervals } else { vec![] },
        regions: if valid { proof.regions } else { vec![] },
        intervals_complete: valid && proof.intervals_complete,
        queries: proof.queries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solver_available() -> bool {
        let found = std::process::Command::new(crate::verify::solver())
            .arg("-version")
            .output()
            .is_ok();
        assert!(found || std::env::var_os("CIRCUIT_REQUIRE_Z3").is_none());
        found
    }

    fn types(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
        entries
            .iter()
            .map(|(n, t)| (n.to_string(), t.to_string()))
            .collect()
    }
    fn check(old: &str, new: &str, inputs: &[(&str, &str)]) -> PredicateReport {
        compare(old, new, &types(inputs), Duration::from_secs(10)).expect("supported condition")
    }

    #[test]
    fn unsigned_width_boundary_matches() {
        if !solver_available() {
            return;
        }
        let result = check("width < 1", "width == 0", &[("width", "u16")]);
        assert_eq!(result.scope, "full_condition");
        assert_eq!(result.status, Status::Proved);
        assert!(result.witness.is_none());
    }

    #[test]
    fn signed_width_has_a_real_counterexample() {
        if !solver_available() {
            return;
        }
        let result = check("width < 1", "width == 0", &[("width", "i16")]);
        assert_eq!(result.status, Status::Refuted);
        let witness = result.witness.unwrap();
        assert!(witness.inputs["width"].as_int().unwrap() < 0);
        assert!(witness.before);
        assert!(!witness.after);
    }

    #[test]
    fn duration_boundary_with_explicit_scalar_fields() {
        if !solver_available() {
            return;
        }
        let result = check(
            "secs < MIN.secs || secs > MAX.secs || nanos > 1_000_000_000 || (secs == MAX.secs && nanos > MAX.nanos as u32) || (secs == MIN.secs && nanos < MIN.nanos as u32)",
            "secs < MIN.secs || secs > MAX.secs || nanos >= 1_000_000_000 || (secs == MAX.secs && nanos > MAX.nanos as u32) || (secs == MIN.secs && nanos < MIN.nanos as u32)",
            &[
                ("secs", "i64"),
                ("nanos", "u32"),
                ("MIN.secs", "i64"),
                ("MAX.secs", "i64"),
                ("MIN.nanos", "i32"),
                ("MAX.nanos", "i32"),
            ],
        );
        assert_eq!(result.status, Status::Refuted);
        let witness = result.witness.unwrap();
        assert_eq!(witness.inputs["nanos"], Value::U32(1_000_000_000));
        assert!(!witness.before && witness.after);
        assert_eq!(result.scope, "full_condition");
    }

    #[test]
    fn opaque_unchanged_operand_limits_the_claim() {
        if !solver_available() {
            return;
        }
        let result = check(
            "ready() && width < 1",
            "ready() && width <= 1",
            &[("width", "u16")],
        );
        assert_eq!(result.scope, "changed_fragment");
        assert_eq!(result.status, Status::Refuted);
        assert_eq!(result.context.len(), 1);
        assert!(result.context[0].required);
        assert!(result.context[0].expression.contains("ready"));
        let result = check(
            "ready() || width < 1",
            "ready() || width <= 1",
            &[("width", "u16")],
        );
        assert!(!result.context[0].required);
    }

    #[test]
    fn changed_guard_operator_or_polarity_is_not_a_shared_context() {
        let inputs = types(&[("width", "u16")]);
        let budget = Duration::from_secs(1);
        assert!(
            compare(
                "ready() && width < 1",
                "ready() || width <= 1",
                &inputs,
                budget,
            )
            .is_none()
        );
        assert!(
            compare(
                "!ready() && width < 1",
                "ready() && width <= 1",
                &inputs,
                budget,
            )
            .is_none()
        );
        assert!(
            compare(
                "outer() && (inner() || width < 1)",
                "outer() && (inner() && width <= 1)",
                &inputs,
                budget,
            )
            .is_none()
        );
    }

    #[test]
    fn different_operators_are_compared_as_full_conditions_when_typed() {
        if !solver_available() {
            return;
        }
        let result = check(
            "ready && width < 1",
            "ready || width <= 1",
            &[("ready", "bool"), ("width", "u16")],
        );
        assert_eq!(result.scope, "full_condition");
        assert!(result.context.is_empty());
        assert_eq!(result.status, Status::Refuted);
        let witness = result.witness.unwrap();
        let Value::Bool(ready) = witness.inputs["ready"] else {
            panic!("not bool")
        };
        let width = witness.inputs["width"].as_int().unwrap();
        assert_eq!(witness.before, ready && width < 1);
        assert_eq!(witness.after, ready || width <= 1);
        assert_ne!(witness.before, witness.after);
    }

    #[test]
    fn unknown_types_and_calls_are_not_assumed() {
        let budget = Duration::from_secs(1);
        assert!(compare("width < 1", "width == 0", &BTreeMap::new(), budget).is_none());
        assert!(
            compare(
                "width() < 1",
                "width() == 0",
                &types(&[("width()", "u16")]),
                budget
            )
            .is_none()
        );
        assert!(
            compare(
                "width < 1",
                "width == 0",
                &types(&[("width", "usize")]),
                budget
            )
            .is_none()
        );
    }

    #[test]
    fn literal_boundaries_and_casts() {
        if !solver_available() {
            return;
        }
        let result = check("x < -128i8", "false", &[("x", "i8")]);
        assert_eq!(result.status, Status::Proved);
        let result = check("(x as u8) == 255", "x == -1", &[("x", "i8")]);
        assert_eq!(result.status, Status::Proved);
        let result = check("x == 0xff", "x == 255u8", &[("x", "u8")]);
        assert_eq!(result.status, Status::Proved);
    }

    #[test]
    fn zero_budget_stays_open() {
        let result = compare("x < 1", "x == 0", &types(&[("x", "u8")]), Duration::ZERO).unwrap();
        assert_eq!(result.status, Status::Open);
        assert!(result.witness.is_none());
        assert!(!result.intervals_complete);
    }
}
