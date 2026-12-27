//! Compare the last integer operation under an explicit equal-operand assumption.
use crate::{focus::strip, predicates::scalar};
use quote::ToTokens;
use serde::Serialize;
use std::collections::BTreeMap;
use syn::{BinOp, Expr, Lit, Type};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Plain,
    Wrapping,
    Saturating,
}

#[derive(Clone, Debug)]
pub(crate) struct Operation {
    pub operand: String,
    cast: Option<String>,
    suffix: String,
    delta: i128,
    mode: Mode,
}

#[derive(Serialize)]
pub struct Report {
    pub operand: String,
    pub ty: String,
    pub from: String,
    pub to: String,
    pub profiles: Vec<Profile>,
}

#[derive(Serialize)]
pub struct Profile {
    pub checks: bool,
    pub before: String,
    pub after: String,
}

pub(crate) fn extract(expr: &Expr) -> Option<Operation> {
    let (lhs, rhs, mode, sub) = match strip(expr) {
        Expr::Binary(b) if matches!(b.op, BinOp::Add(_) | BinOp::Sub(_)) => (
            &*b.left,
            &*b.right,
            Mode::Plain,
            matches!(b.op, BinOp::Sub(_)),
        ),
        Expr::MethodCall(m) if m.args.len() == 1 && m.turbofish.is_none() => {
            let (mode, sub) = match m.method.to_string().as_str() {
                "wrapping_sub" => (Mode::Wrapping, true),
                "wrapping_add" => (Mode::Wrapping, false),
                "saturating_sub" => (Mode::Saturating, true),
                "saturating_add" => (Mode::Saturating, false),
                _ => return None,
            };
            (&*m.receiver, &m.args[0], mode, sub)
        }
        _ => return None,
    };
    let Expr::Lit(lit) = strip(rhs) else {
        return None;
    };
    let Lit::Int(lit) = &lit.lit else { return None };
    let n: i128 = lit.base10_parse().ok()?;
    if n == 0 {
        return None;
    }
    let subject = strip(lhs);
    let cast = match subject {
        Expr::Cast(c) => {
            let Type::Path(p) = &*c.ty else { return None };
            let ty = p.path.get_ident()?.to_string();
            if p.qself.is_some() || !scalar(&ty) || ty == "bool" {
                return None;
            }
            Some(ty)
        }
        Expr::Path(p) if p.qself.is_none() && p.path.get_ident().is_some() => None,
        _ => return None,
    };
    Some(Operation {
        operand: subject.to_token_stream().to_string(),
        cast,
        suffix: lit.suffix().into(),
        delta: if sub { -n } else { n },
        mode,
    })
}

impl Operation {
    fn ty<'a>(&'a self, inputs: &'a BTreeMap<String, String>) -> Option<&'a str> {
        let ty = self
            .cast
            .as_deref()
            .or_else(|| inputs.get(&self.operand).map(String::as_str))?;
        if !self.suffix.is_empty() && self.suffix != ty {
            return None;
        }
        circuit_model::Value::integer(ty, self.delta.abs())?;
        Some(ty)
    }
}

fn result(mode: Mode, checks: bool, raw: i128, lo: i128, hi: i128) -> String {
    match mode {
        Mode::Plain if checks => "Паника".into(),
        Mode::Saturating => raw.clamp(lo, hi).to_string(),
        _ => ((raw - lo).rem_euclid(hi - lo + 1) + lo).to_string(),
    }
}

pub(crate) fn compare(
    old: &Operation,
    left: &BTreeMap<String, String>,
    new: &Operation,
    right: &BTreeMap<String, String>,
) -> Option<Report> {
    if old.mode == new.mode || old.delta != new.delta || old.operand != new.operand {
        return None;
    }
    let ty = old.ty(left)?;
    if ty != new.ty(right)? {
        return None;
    }
    let width = 1i128 << ty[1..].parse::<u32>().ok()?;
    let lo = if ty.starts_with('i') { -width / 2 } else { 0 };
    let hi = lo + width - 1;
    // A representable, nonzero offset can cross only one end. On that interval
    // a wrapped value can never equal the saturated endpoint.
    let (from, to) = if old.delta > 0 {
        (hi - old.delta + 1, hi)
    } else {
        (lo, lo - old.delta - 1)
    };
    let raw = from + old.delta;
    let profiles = [true, false]
        .into_iter()
        .map(|checks| Profile {
            checks,
            before: result(old.mode, checks, raw, lo, hi),
            after: result(new.mode, checks, raw, lo, hi),
        })
        .collect();
    Some(Report {
        operand: old.operand.clone(),
        ty: ty.into(),
        from: from.to_string(),
        to: to.to_string(),
        profiles,
    })
}

#[test]
fn computed_interval_matches_native_eight_bit_operations() {
    macro_rules! sweep {
        ($ty:ty, $sat:ident, $wrap:ident, $sign:expr) => {{
            let inputs = BTreeMap::from([("x".into(), stringify!($ty).into())]);
            for n in 1..=<$ty>::MAX {
                let a = Operation {
                    operand: "x".into(),
                    cast: None,
                    suffix: String::new(),
                    delta: if $sign < 0 {
                        -i128::from(n)
                    } else {
                        i128::from(n)
                    },
                    mode: Mode::Wrapping,
                };
                let b = Operation {
                    mode: Mode::Saturating,
                    ..a.clone()
                };
                let r = compare(&a, &inputs, &b, &inputs).unwrap();
                let first = r.from.parse::<$ty>().unwrap();
                let last = r.to.parse::<$ty>().unwrap();
                assert_eq!(first.$wrap(n).to_string(), r.profiles[1].before);
                assert_eq!(first.$sat(n).to_string(), r.profiles[1].after);
                for x in <$ty>::MIN..=<$ty>::MAX {
                    assert_eq!((first..=last).contains(&x), x.$sat(n) != x.$wrap(n));
                }
            }
        }};
    }
    sweep!(u8, saturating_add, wrapping_add, 1);
    sweep!(u8, saturating_sub, wrapping_sub, -1);
    sweep!(i8, saturating_add, wrapping_add, 1);
    sweep!(i8, saturating_sub, wrapping_sub, -1);
}
