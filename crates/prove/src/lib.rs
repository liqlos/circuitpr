//! Bounded, reproducible SMT comparison of pure scalar and tuple rules.
//! Every unsupported operation or solver failure leaves the obligation open.
use circuit_model::{Expr, Schema, Value};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    hash::{Hash, Hasher},
    io::Write,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
pub struct Options {
    pub solver: Option<String>,
    pub timeout: Duration,
    pub max_queries: usize,
    pub intervals: bool,
    /// Possible descriptions of the difference in terms of the entry inputs.
    /// Each is rechecked for totality and equivalence on both sides.
    pub candidates: Vec<Expr>,
    pub cancel: Option<Arc<AtomicBool>>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            solver: None,
            timeout: Duration::from_secs(10),
            max_queries: usize::MAX,
            intervals: true,
            candidates: vec![],
            cancel: None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Proved,
    Refuted,
    Open,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Interval {
    #[serde(with = "interval_bound")]
    pub start: i128,
    #[serde(with = "interval_bound")]
    pub end: i128,
}
mod interval_bound {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(value: &i128, s: S) -> Result<S::Ok, S::Error> {
        const SAFE: i128 = (1 << 53) - 1;
        if (-SAFE..=SAFE).contains(value) {
            s.serialize_i64(*value as i64)
        } else {
            s.serialize_str(&value.to_string())
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i128, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Bound {
            Signed(i64),
            Unsigned(u64),
            Text(String),
        }
        match Bound::deserialize(d)? {
            Bound::Signed(n) => Ok(n.into()),
            Bound::Unsigned(n) => Ok(n.into()),
            Bound::Text(s) => s.parse().map_err(D::Error::custom),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Safety {
    pub left: Status,
    pub right: Status,
    pub left_witness: Option<BTreeMap<String, Value>>,
    pub right_witness: Option<BTreeMap<String, Value>>,
}
mod relations;
pub const PRODUCTS_MATCH: &str = "matching factors or both products zero";
pub const CUTS_MATCH: &str = "matching cutpoints and total results";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Condition {
    /// A total predicate equivalent to the complete set of differing inputs.
    pub predicate: Expr,
    /// The independent equivalence obligation, expected to be unsatisfiable.
    pub smt: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub status: Status,
    pub reason: String,
    pub witness: Option<BTreeMap<String, Value>>,
    /// Candidates ordered by the new Boolean result (false, true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directions: Option<[BTreeMap<String, Value>; 2]>,
    pub safety: Safety,
    pub intervals: Vec<Interval>,
    #[serde(default)]
    pub regions: Vec<BTreeMap<String, Interval>>,
    pub intervals_complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact_condition: Option<Condition>,
    pub queries: usize,
    /// Standalone query that established the primary result, including check-sat.
    pub smt: String,
}
impl Report {
    fn open(reason: impl Into<String>) -> Self {
        Self {
            status: Status::Open,
            reason: reason.into(),
            witness: None,
            directions: None,
            safety: Safety {
                left: Status::Open,
                right: Status::Open,
                left_witness: None,
                right_witness: None,
            },
            intervals: vec![],
            regions: vec![],
            intervals_complete: false,
            exact_condition: None,
            queries: 0,
            smt: String::new(),
        }
    }
}
#[derive(Debug)]
enum Ty {
    Bool,
    Int(bool, u32),
    Tuple(Vec<Ty>),
}
impl Clone for Ty {
    fn clone(&self) -> Self {
        grow_stack(|| match self {
            Self::Bool => Self::Bool,
            Self::Int(s, n) => Self::Int(*s, *n),
            Self::Tuple(fields) => Self::Tuple(fields.clone()),
        })
    }
}
impl PartialEq for Ty {
    fn eq(&self, other: &Self) -> bool {
        grow_stack(|| match (self, other) {
            (Self::Bool, Self::Bool) => true,
            (Self::Int(a, n), Self::Int(b, m)) => a == b && n == m,
            (Self::Tuple(a), Self::Tuple(b)) => a == b,
            _ => false,
        })
    }
}
impl Eq for Ty {}
impl Hash for Ty {
    fn hash<H: Hasher>(&self, state: &mut H) {
        grow_stack(|| match self {
            Self::Bool => 0u8.hash(state),
            Self::Int(s, n) => {
                1u8.hash(state);
                s.hash(state);
                n.hash(state);
            }
            Self::Tuple(fields) => {
                2u8.hash(state);
                fields.hash(state);
            }
        })
    }
}
impl Ty {
    fn parse(s: &str) -> Result<Self, String> {
        if s == "bool" {
            return Ok(Self::Bool);
        }
        let (signed, n) = match s.as_bytes().first() {
            Some(b'u') => (false, &s[1..]),
            Some(b'i') => (true, &s[1..]),
            _ => return Err(format!("unsupported type {s}")),
        };
        let bits: u32 = n.parse().map_err(|_| format!("unsupported type {s}"))?;
        if ![8, 16, 32, 64].contains(&bits) {
            return Err(format!("unsupported type {s}"));
        }
        Ok(Self::Int(signed, bits))
    }
    fn sort(&self) -> String {
        match self {
            Self::Bool => "Bool".into(),
            Self::Int(_, n) => format!("(_ BitVec {n})"),
            Self::Tuple(_) => unreachable!(),
        }
    }
    fn signed(&self) -> bool {
        matches!(self, Self::Int(true, _))
    }
    fn bounds(&self) -> Option<(i128, i128)> {
        match self {
            Self::Int(true, n) => Some((-(1i128 << (n - 1)), (1i128 << (n - 1)) - 1)),
            Self::Int(false, n) => Some((0, (1i128 << n) - 1)),
            _ => None,
        }
    }
}
#[derive(Debug)]
struct Term {
    ty: Ty,
    text: String,
    ok: String,
    fields: Vec<Term>,
}
impl Clone for Term {
    fn clone(&self) -> Self {
        grow_stack(|| Self {
            ty: self.ty.clone(),
            text: self.text.clone(),
            ok: self.ok.clone(),
            fields: self.fields.clone(),
        })
    }
}
impl PartialEq for Term {
    fn eq(&self, other: &Self) -> bool {
        grow_stack(|| {
            self.ty == other.ty
                && self.text == other.text
                && self.ok == other.ok
                && self.fields == other.fields
        })
    }
}
impl Eq for Term {}
impl Hash for Term {
    fn hash<H: Hasher>(&self, state: &mut H) {
        grow_stack(|| {
            self.ty.hash(state);
            self.text.hash(state);
            self.ok.hash(state);
            self.fields.hash(state);
        })
    }
}
fn conj(xs: impl IntoIterator<Item = String>) -> String {
    let mut v = Vec::new();
    for s in xs {
        if s == "false" {
            return s;
        }
        if s != "true" && !v.contains(&s) {
            v.push(s);
        }
    }
    match v.len() {
        0 => "true".into(),
        1 => v[0].clone(),
        _ => format!("(and {})", v.join(" ")),
    }
}
fn neg(s: &str) -> String {
    match s {
        "true" => "false".into(),
        "false" => "true".into(),
        _ => format!("(not {s})"),
    }
}
fn atom(ty: Ty, text: String) -> Term {
    Term {
        ty,
        text,
        ok: "true".into(),
        fields: vec![],
    }
}
fn literal(v: &Value) -> Result<Term, String> {
    grow_stack(|| literal_inner(v))
}
fn literal_inner(v: &Value) -> Result<Term, String> {
    if let Value::Bool(b) = v {
        return Ok(atom(Ty::Bool, b.to_string()));
    }
    if let Value::Tuple(vs) = v {
        return Ok(tuple(vs.iter().map(literal).collect::<Result<_, _>>()?));
    }
    let ty = Ty::parse(&v.ty())?;
    let Ty::Int(_, n) = ty else {
        return Err("not integer".into());
    };
    Ok(atom(
        ty,
        format!(
            "(_ bv{} {n})",
            v.as_int().ok_or("not integer")?.rem_euclid(1i128 << n)
        ),
    ))
}
fn tuple(fields: Vec<Term>) -> Term {
    let ok = conj(fields.iter().map(|x| x.ok.clone()));
    Term {
        ty: Ty::Tuple(fields.iter().map(|x| x.ty.clone()).collect()),
        text: String::new(),
        ok,
        fields,
    }
}
fn same(a: &Term, b: &Term) -> Result<String, String> {
    grow_stack(|| same_inner(a, b))
}
fn same_inner(a: &Term, b: &Term) -> Result<String, String> {
    if a.ty != b.ty {
        return Err("result types differ".into());
    }
    if matches!(a.ty, Ty::Tuple(_)) {
        return Ok(conj(
            a.fields
                .iter()
                .zip(&b.fields)
                .map(|(x, y)| same(x, y))
                .collect::<Result<Vec<_>, _>>()?,
        ));
    }
    if a.text == b.text {
        Ok("true".into())
    } else {
        Ok(format!("(= {} {})", a.text, b.text))
    }
}
fn choose(c: &Term, a: Term, b: Term) -> Result<Term, String> {
    grow_stack(|| choose_inner(c, a, b))
}
fn choose_inner(c: &Term, a: Term, b: Term) -> Result<Term, String> {
    if c.ty != Ty::Bool || a.ty != b.ty {
        return Err("invalid if types".into());
    }
    let branch_ok = if a.ok == b.ok {
        a.ok.clone()
    } else {
        format!("(ite {} {} {})", c.text, a.ok, b.ok)
    };
    let ok = conj([c.ok.clone(), branch_ok]);
    if matches!(a.ty, Ty::Tuple(_)) {
        let fields = a
            .fields
            .into_iter()
            .zip(b.fields)
            .map(|(x, y)| choose(c, x, y))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(Term {
            ty: a.ty,
            text: String::new(),
            ok,
            fields,
        });
    }
    Ok(Term {
        ty: a.ty,
        text: format!("(ite {} {} {})", c.text, a.text, b.text),
        ok,
        fields: vec![],
    })
}
enum Arithmetic {
    Product([String; 2]),
    Sum([String; 2]),
    UnsignedSub([String; 2], bool),
}

struct Translation<'a> {
    stack: HashSet<String>,
    deadline: Instant,
    cancel: Option<&'a AtomicBool>,
    definitions: Vec<(String, String, String)>,
    names: HashMap<(String, String), String>,
    calls: HashMap<(String, Vec<Term>), Term>,
    arithmetic: HashMap<String, Arithmetic>,
}
impl<'a> Translation<'a> {
    fn new(options: &'a Options, deadline: Instant) -> Self {
        Self {
            stack: HashSet::new(),
            deadline,
            cancel: options.cancel.as_deref(),
            definitions: vec![],
            names: HashMap::new(),
            calls: HashMap::new(),
            arithmetic: HashMap::new(),
        }
    }
    fn sufficient_equality(&self, a: &Term, b: &Term) -> Option<String> {
        use Arithmetic::*;
        if a.ty != b.ty {
            return None;
        }
        if matches!(a.ty, Ty::Tuple(_)) {
            let mut changed = false;
            let mut parts = Vec::new();
            for (l, r) in a.fields.iter().zip(&b.fields) {
                if let Some(lemma) = grow_stack(|| self.sufficient_equality(l, r)) {
                    parts.push(lemma);
                    changed = true;
                } else {
                    parts.push(same(l, r).ok()?);
                }
            }
            return changed.then(|| conj(parts));
        }
        if a.text == b.text {
            return None;
        }
        let Ty::Int(_, n) = a.ty else { return None };
        match (self.arithmetic.get(&a.text)?, self.arithmetic.get(&b.text)?) {
            (Product([x, y]), Product([u, v])) => {
                let zero =
                    |f: &str, g: &str| format!("(or (= {f} (_ bv0 {n})) (= {g} (_ bv0 {n})))");
                let same =
                    format!("(or (and (= {x} {u}) (= {y} {v})) (and (= {x} {v}) (= {y} {u})))");
                Some(format!("(or {same} (and {} {}))", zero(x, y), zero(u, v)))
            }
            (Sum([x, y]), Sum([u, v])) => {
                let same =
                    format!("(or (and (= {x} {u}) (= {y} {v})) (and (= {x} {v}) (= {y} {u})))");
                Some(same)
            }
            (UnsignedSub([x, y], sat_a), UnsignedSub([u, v], sat_b)) => {
                // For mixed saturation, equal operands suffice only if there
                // is no underflow. Both zero results form a second easy case.
                let fits = if sat_a == sat_b {
                    "true".into()
                } else {
                    format!("(bvuge {x} {y})")
                };
                let zero = |f: &str, g: &str, sat: bool| {
                    if sat {
                        format!("(bvule {f} {g})")
                    } else {
                        format!("(= {f} {g})")
                    }
                };
                Some(format!(
                    "(or (and (= {x} {u}) (= {y} {v}) {fits}) (and {} {}))",
                    zero(x, y, *sat_a),
                    zero(u, v, *sat_b)
                ))
            }
            _ => None,
        }
    }
    fn name(&mut self, sort: String, text: &mut String) {
        // Keep atoms and bit-vector literals inline. Compound expressions
        // become ordered definitions, preserving sharing of values and validity.
        if !text.starts_with('(') || text.starts_with("(_ bv") {
            return;
        }
        let key = (sort.clone(), text.clone());
        let name = self.names.entry(key).or_insert_with(|| {
            let name = format!("circuit_t{}", self.definitions.len());
            self.definitions.push((name.clone(), sort, text.clone()));
            name
        });
        *text = name.clone();
    }
    fn share(&mut self, mut term: Term) -> Term {
        grow_stack(|| self.share_inner(&mut term));
        term
    }
    fn share_inner(&mut self, term: &mut Term) {
        if !matches!(term.ty, Ty::Tuple(_)) {
            self.name(term.ty.sort(), &mut term.text);
        }
        self.name("Bool".into(), &mut term.ok);
        for field in &mut term.fields {
            grow_stack(|| self.share_inner(field));
        }
    }
    fn tick(&mut self) -> Result<(), String> {
        if Instant::now() >= self.deadline || self.cancel.is_some_and(|c| c.load(Ordering::Relaxed))
        {
            return Err("translation budget exhausted or cancelled".into());
        }
        Ok(())
    }
}
// These sizes govern stack allocation granularity. Growth is based on the
// actual remaining stack and has no fixed recursion-depth ceiling.
fn grow_stack<T>(f: impl FnOnce() -> T) -> T {
    stacker::maybe_grow(256 * 1024, 2 * 1024 * 1024, f)
}
fn eval_expr(
    e: &Expr,
    env: &HashMap<String, Term>,
    schema: &Schema,
    stack: &mut Translation<'_>,
) -> Result<Term, String> {
    grow_stack(|| eval_expr_inner(e, env, schema, stack))
}
fn eval_expr_inner(
    e: &Expr,
    env: &HashMap<String, Term>,
    schema: &Schema,
    stack: &mut Translation<'_>,
) -> Result<Term, String> {
    stack.tick()?;
    match e {
        Expr::Ref(s) => env
            .get(s)
            .cloned()
            .ok_or_else(|| format!("unknown binding {s}")),
        Expr::Val(v) => literal(v),
        Expr::Op { op, args } => eval_op(op, args, env, schema, stack),
    }
}
fn eval_op(
    op: &str,
    args: &[Expr],
    env: &HashMap<String, Term>,
    schema: &Schema,
    stack: &mut Translation<'_>,
) -> Result<Term, String> {
    stack.tick()?;
    let term = eval_op_inner(op, args, env, schema, stack)?;
    Ok(stack.share(term))
}

fn eval_op_inner(
    op: &str,
    args: &[Expr],
    env: &HashMap<String, Term>,
    schema: &Schema,
    stack: &mut Translation<'_>,
) -> Result<Term, String> {
    // The unselected expression need not be translated. It can contain an
    // opaque call or an operation that would panic if evaluated.
    if op == "if" && args.len() == 3 {
        let c = eval_expr(&args[0], env, schema, stack)?;
        if c.ty != Ty::Bool {
            return Err("if requires bool".into());
        }
        if c.text == "true" || c.text == "false" {
            let mut selected = eval_expr(
                &args[if c.text == "true" { 1 } else { 2 }],
                env,
                schema,
                stack,
            )?;
            selected.ok = conj([c.ok, selected.ok]);
            return Ok(selected);
        }
    }
    if (op == "and" || op == "or") && args.len() == 2 {
        let c = eval_expr(&args[0], env, schema, stack)?;
        if c.ty != Ty::Bool {
            return Err(format!("{op} requires bool"));
        }
        if (op == "and" && c.text == "false") || (op == "or" && c.text == "true") {
            return Ok(c);
        }
    }
    let ts = args
        .iter()
        .map(|a| eval_expr(a, env, schema, stack))
        .collect::<Result<Vec<_>, _>>()?;
    if op == "tuple" {
        return Ok(tuple(ts));
    }
    if op == "if" && ts.len() == 3 {
        return choose(&ts[0], ts[1].clone(), ts[2].clone());
    }
    if op == "identity" && ts.len() == 1 {
        return Ok(ts[0].clone());
    }
    if let Some(i) = op.strip_prefix("field:") {
        if ts.len() != 1 {
            return Err("field arity".into());
        }
        let mut field = ts[0]
            .fields
            .get(i.parse::<usize>().map_err(|_| "field index")?)
            .cloned()
            .ok_or("field index")?;
        field.ok = conj([field.ok, ts[0].ok.clone()]);
        return Ok(field);
    }
    if let Some(id) = op.strip_prefix("call:") {
        return eval_node(schema, id, ts, stack);
    }
    if op == "not" && ts.len() == 1 && ts[0].ty == Ty::Bool {
        return Ok(Term {
            ty: Ty::Bool,
            text: neg(&ts[0].text),
            ok: ts[0].ok.clone(),
            fields: vec![],
        });
    }
    if op == "bitnot" && ts.len() == 1 && matches!(ts[0].ty, Ty::Int(..)) {
        return Ok(Term {
            ty: ts[0].ty.clone(),
            text: format!("(bvnot {})", ts[0].text),
            ok: ts[0].ok.clone(),
            fields: vec![],
        });
    }
    if op == "neg_exact" && ts.len() == 1 && ts[0].ty.signed() {
        let a = &ts[0];
        let Ty::Int(_, n) = a.ty else { unreachable!() };
        return Ok(Term {
            ty: a.ty.clone(),
            text: format!("(bvneg {})", a.text),
            ok: conj([
                a.ok.clone(),
                format!("(not (= {} (_ bv{} {n})))", a.text, 1i128 << (n - 1)),
            ]),
            fields: vec![],
        });
    }
    if let Some(target) = op.strip_prefix("cast:") {
        if ts.len() != 1 {
            return Err("cast arity".into());
        }
        let a = &ts[0];
        let ty = Ty::parse(target)?;
        if a.ty == Ty::Bool {
            let Ty::Int(_, m) = ty else {
                return Err("invalid cast target".into());
            };
            return Ok(Term {
                ty,
                text: format!("(ite {} (_ bv1 {m}) (_ bv0 {m}))", a.text),
                ok: a.ok.clone(),
                fields: vec![],
            });
        }
        let (Ty::Int(s, n), Ty::Int(_, m)) = (&a.ty, &ty) else {
            return Err("only integer casts supported".into());
        };
        let t = if n == m {
            a.text.clone()
        } else if n > m {
            format!("((_ extract {} 0) {})", m - 1, a.text)
        } else {
            format!(
                "((_ {} {}) {})",
                if *s { "sign_extend" } else { "zero_extend" },
                m - n,
                a.text
            )
        };
        return Ok(Term {
            ty,
            text: t,
            ok: a.ok.clone(),
            fields: vec![],
        });
    }
    if ts.len() != 2 {
        return Err(format!("unsupported operator {op} or arity"));
    }
    let (a, b) = (&ts[0], &ts[1]);
    if a.ty != b.ty {
        return Err(format!("type mismatch in {op}"));
    }
    let ok = conj([a.ok.clone(), b.ok.clone()]);
    let make = |ty, text, ok| Term {
        ty,
        text,
        ok,
        fields: vec![],
    };
    if (op == "and" || op == "or") && a.ty == Ty::Bool {
        let condition = if op == "and" {
            a.text.clone()
        } else {
            neg(&a.text)
        };
        return Ok(make(
            Ty::Bool,
            format!("({op} {} {})", a.text, b.text),
            conj([a.ok.clone(), format!("(=> {condition} {})", b.ok)]),
        ));
    }
    if op == "eq" || op == "ne" {
        let eq = same(a, b)?;
        return Ok(make(Ty::Bool, if op == "eq" { eq } else { neg(&eq) }, ok));
    }
    if a.ty == Ty::Bool && matches!(op, "lt" | "le" | "gt" | "ge") {
        let text = match op {
            "lt" => format!("(and (not {}) {})", a.text, b.text),
            "le" => format!("(or (not {}) {})", a.text, b.text),
            "gt" => format!("(and {} (not {}))", a.text, b.text),
            _ => format!("(or {} (not {}))", a.text, b.text),
        };
        return Ok(make(Ty::Bool, text, ok));
    }
    let Ty::Int(s, n) = a.ty else {
        return Err(format!("integer operator {op}"));
    };
    let sign = if s { "s" } else { "u" };
    let cmp = match op {
        "lt" => Some("lt"),
        "le" => Some("le"),
        "gt" => Some("gt"),
        "ge" => Some("ge"),
        _ => None,
    };
    if let Some(c) = cmp {
        return Ok(make(
            Ty::Bool,
            format!("(bv{sign}{c} {} {})", a.text, b.text),
            ok,
        ));
    }
    if op == "min" || op == "max" {
        let c = if op == "min" { "lt" } else { "gt" };
        return Ok(make(
            a.ty.clone(),
            format!(
                "(ite (bv{sign}{c} {} {}) {} {})",
                a.text, b.text, a.text, b.text
            ),
            ok,
        ));
    }
    let simple = match op {
        "bitand" => Some("bvand"),
        "bitor" => Some("bvor"),
        "bitxor" => Some("bvxor"),
        _ => None,
    };
    if let Some(o) = simple {
        return Ok(make(
            a.ty.clone(),
            format!("({o} {} {})", a.text, b.text),
            ok,
        ));
    }
    let (base, mode) = if let Some((base, mode)) = op.split_once('_') {
        (base, mode)
    } else {
        (op, "")
    };
    if ["add", "sub", "mul"].contains(&base) && ["exact", "wrapping", "saturating"].contains(&mode)
    {
        let mut val = format!("(bv{base} {} {})", a.text, b.text);
        let shared_add = base == "add" && mode == "wrapping";
        let doubled_add = shared_add && a.text == b.text;
        if mode != "saturating" && (base == "mul" || (base == "sub" && !s) || shared_add) {
            stack.name(a.ty.sort(), &mut val);
            let args = [a.text.clone(), b.text.clone()];
            stack.arithmetic.insert(
                val.clone(),
                if base == "mul" {
                    Arithmetic::Product(args)
                } else if doubled_add {
                    Arithmetic::Product([a.text.clone(), format!("(_ bv2 {n})")])
                } else if shared_add {
                    Arithmetic::Sum(args)
                } else {
                    Arithmetic::UnsignedSub(args, false)
                },
            );
        }
        if mode == "wrapping" {
            return Ok(make(a.ty.clone(), val, ok));
        }
        if mode == "exact" && !s && matches!(base, "sub" | "add") {
            let fits = if base == "sub" {
                format!("(bvuge {} {})", a.text, b.text)
            } else {
                format!("(bvuge {val} {})", a.text)
            };
            return Ok(make(a.ty.clone(), val, conj([ok, fits])));
        }
        // Multiplication, signed results and saturation use a wide intermediate.
        let ext = if s { "sign_extend" } else { "zero_extend" };
        let wa = format!("((_ {ext} {n}) {})", a.text);
        let wb = format!("((_ {ext} {n}) {})", b.text);
        let wide = format!("(bv{base} {wa} {wb})");
        let fits = format!("(= {wide} ((_ {ext} {n}) {val}))");
        if mode == "exact" {
            return Ok(make(a.ty.clone(), val, conj([ok, fits])));
        }
        let ty = a.ty.clone();
        let (lo, hi) = ty.bounds().unwrap();
        let lit = |v: i128| format!("(_ bv{} {n})", v.rem_euclid(1i128 << n));
        let low = if s {
            format!("(bvslt {wide} ((_ sign_extend {n}) {}))", lit(lo))
        } else if base == "sub" {
            format!("(bvult {} {})", a.text, b.text)
        } else {
            "false".into()
        };
        let mut sat = format!("(ite {fits} {val} (ite {low} {} {}))", lit(lo), lit(hi));
        if base == "sub" && !s {
            stack.name(ty.sort(), &mut sat);
            stack.arithmetic.insert(
                sat.clone(),
                Arithmetic::UnsignedSub([a.text.clone(), b.text.clone()], true),
            );
        }
        return Ok(make(ty, sat, ok));
    }
    if op == "div_ceil" {
        if s {
            return Err("signed div_ceil is unsupported".into());
        }
        let zero = format!("(_ bv0 {n})");
        let one = format!("(_ bv1 {n})");
        let quotient = format!("(bvudiv {} {})", a.text, b.text);
        let remainder = format!("(bvurem {} {})", a.text, b.text);
        let increment = format!("(ite (= {remainder} {zero}) {zero} {one})");
        let value = format!("(bvadd {quotient} {increment})");
        return Ok(make(
            a.ty.clone(),
            value,
            conj([ok, format!("(not (= {} {zero}))", b.text)]),
        ));
    }
    if op == "div" || op == "rem" {
        let o = match (op, s) {
            ("div", true) => "bvsdiv",
            ("div", false) => "bvudiv",
            ("rem", true) => "bvsrem",
            _ => "bvurem",
        };
        let mut conditions = vec![ok, format!("(not (= {} (_ bv0 {n})))", b.text)];
        if s {
            conditions.push(format!(
                "(not (and (= {} (_ bv{} {n})) (= {} (_ bv{} {n}))))",
                a.text,
                1i128 << (n - 1),
                b.text,
                (1i128 << n) - 1
            ))
        }
        return Ok(make(
            a.ty.clone(),
            format!("({o} {} {})", a.text, b.text),
            conj(conditions),
        ));
    }
    if op == "shl" || op == "shr" {
        let count_ok = if s {
            format!(
                "(and (bvsge {} (_ bv0 {n})) (bvult {} (_ bv{n} {n})))",
                b.text, b.text
            )
        } else {
            format!("(bvult {} (_ bv{n} {n}))", b.text)
        };
        let operation = if op == "shl" {
            "bvshl"
        } else if s {
            "bvashr"
        } else {
            "bvlshr"
        };
        return Ok(make(
            a.ty.clone(),
            format!("({operation} {} {})", a.text, b.text),
            conj([ok, count_ok]),
        ));
    }
    Err(format!("unsupported operator {op}"))
}
fn eval_node(
    schema: &Schema,
    id: &str,
    args: Vec<Term>,
    stack: &mut Translation<'_>,
) -> Result<Term, String> {
    grow_stack(|| eval_node_inner(schema, id, args, stack, None))
}
fn eval_node_inner(
    schema: &Schema,
    id: &str,
    args: Vec<Term>,
    stack: &mut Translation<'_>,
    mut cuts: Option<&mut Vec<Term>>,
) -> Result<Term, String> {
    if stack.stack.contains(id) {
        return Err(format!("recursive call {id}"));
    }
    let key = (id.to_owned(), args.clone());
    if let Some(result) = stack.calls.get(&key) {
        return Ok(result.clone());
    }
    let node = schema
        .node(id)
        .ok_or_else(|| format!("missing node {id}"))?;
    if !stack.stack.insert(id.into()) {
        return Err(format!("recursive call {id}"));
    }
    let result = (|| {
        if node.kind != "pure" {
            return Err(format!("node {id} is not a pure rule"));
        }
        if node.has_effects() {
            return Err(format!("node {id} declares effects"));
        }
        if node.is_manual() && node.results.is_empty() {
            return Err(format!("manual node {id} has no behavior"));
        }
        if node.inputs.len() != args.len() {
            return Err(format!("arity for {id}"));
        }
        let mut env = HashMap::new();
        let mut oks = vec![];
        for (p, a) in node.inputs.iter().zip(args) {
            if Ty::parse(&p.ty)? != a.ty {
                return Err(format!("input type for {id}"));
            }
            // Function arguments are evaluated even if the callee ignores them.
            oks.push(a.ok.clone());
            if env.insert(p.id.clone(), a).is_some() {
                return Err("duplicate input".into());
            }
        }
        for b in &node.bindings {
            let mut t = eval_op(&b.op, &b.args, &env, schema, stack)?;
            oks.push(t.ok.clone());
            if let Some(points) = cuts.as_mut()
                && b.id.starts_with(circuit_model::CUT_PREFIX)
            {
                if matches!(t.ty, Ty::Tuple(_)) {
                    return Err("only scalar cutpoints can be abstracted".into());
                }
                let shared = atom(t.ty.clone(), var(node.inputs.len() + points.len()));
                points.push(t);
                t = shared;
            }
            if env.insert(b.id.clone(), t).is_some() {
                return Err("duplicate binding".into());
            }
        }
        if node.results.is_empty() {
            return Err(format!("no behavior for {id}"));
        }
        let fields = node
            .results
            .iter()
            .map(|r| {
                env.get(&r.r#ref)
                    .cloned()
                    .ok_or_else(|| format!("unknown result {}", r.r#ref))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if !node.outputs.is_empty() {
            if node.outputs.len() != fields.len() {
                return Err(format!("output arity for {id}"));
            }
            for (port, field) in node.outputs.iter().zip(&fields) {
                if Ty::parse(&port.ty)? != field.ty {
                    return Err(format!("output type for {id}"));
                }
            }
        }
        let mut result = if fields.len() == 1 {
            fields[0].clone()
        } else {
            tuple(fields)
        };
        oks.push(result.ok.clone());
        result.ok = conj(oks);
        Ok(result)
    })()
    .map(|t| stack.share(t));
    stack.stack.remove(id);
    if let Ok(term) = &result {
        stack.calls.insert(key, term.clone());
    }
    result
}

mod solver;

struct Session<'a> {
    solver: Option<solver::Solver>,
    options: &'a Options,
    deadline: Instant,
    queries: usize,
    vars: Vec<(String, Ty)>,
    cache: HashMap<String, Answer>,
    definitions: Vec<(String, String, String)>,
}
#[derive(Clone)]
enum Answer {
    Sat(BTreeMap<String, Value>),
    Unsat,
    Unknown(String),
}
fn var(i: usize) -> String {
    format!("x{i}")
}
impl<'a> Session<'a> {
    fn new(
        options: &'a Options,
        deadline: Instant,
        vars: Vec<(String, Ty)>,
        definitions: Vec<(String, String, String)>,
    ) -> Self {
        Self {
            solver: None,
            options,
            deadline,
            queries: 0,
            vars,
            cache: HashMap::new(),
            definitions,
        }
    }
    fn header(&self) -> String {
        let mut s = "(set-logic QF_BV)\n(set-option :produce-models true)\n".to_owned();
        for (i, (_, ty)) in self.vars.iter().enumerate() {
            s.push_str(&format!("(declare-fun {} () {})\n", var(i), ty.sort()));
        }
        s
    }
    fn append_terms(&self, s: &mut String, first: usize) {
        for (name, sort, expression) in &self.definitions[first..] {
            s.push_str(&format!("(define-fun {name} () {sort} {expression})\n"));
        }
    }
    fn values(&self) -> String {
        if self.vars.is_empty() {
            return String::new();
        }
        format!(
            "(get-value ({}))\n",
            (0..self.vars.len()).map(var).collect::<Vec<_>>().join(" ")
        )
    }
    fn script(&self, predicate: &str) -> String {
        let mut s = self.header();
        self.append_terms(&mut s, 0);
        s.push_str(&format!("(assert {predicate})\n(check-sat)\n"));
        s.push_str(&self.values());
        s
    }
    fn query(&mut self, predicate: &str) -> Answer {
        if self.queries >= self.options.max_queries
            || Instant::now() >= self.deadline
            || self
                .options
                .cancel
                .as_ref()
                .is_some_and(|x| x.load(Ordering::Relaxed))
        {
            return Answer::Unknown("budget exhausted or cancelled".into());
        }
        if predicate == "false" {
            return Answer::Unsat;
        }
        if let Some(answer) = self.cache.get(predicate) {
            return answer.clone();
        }
        self.queries += 1;
        let mut request = String::new();
        if self.solver.is_none() {
            let program = self
                .options
                .solver
                .clone()
                .or_else(|| std::env::var("CIRCUIT_Z3").ok())
                .unwrap_or_else(|| "z3".into());
            match solver::Solver::start(&program, self.values()) {
                Ok(solver) => self.solver = Some(solver),
                Err(e) => return Answer::Unknown(format!("cannot start solver: {e}")),
            }
            request = self.header();
        }
        self.append_terms(&mut request, self.solver.as_ref().unwrap().sent);
        request.push_str(&format!(
            "(push 1)\n(assert {predicate})\n(check-sat-using (then simplify solve-eqs qfbv))\n"
        ));
        let solver = self.solver.as_mut().unwrap();
        solver.sent = self.definitions.len();
        let out = match solver.ask(request, self.deadline, self.options.cancel.as_deref()) {
            Ok(reply) => reply,
            Err(reason) => {
                self.solver = None;
                return Answer::Unknown(reason);
            }
        };
        let answer = match out.lines().next() {
            Some("unsat") => Answer::Unsat,
            Some("sat") => match parse_values(&out, self.vars.as_slice()) {
                Ok(v) => Answer::Sat(v),
                Err(e) => Answer::Unknown(e),
            },
            _ => Answer::Unknown(format!("solver returned {}", out.trim())),
        };
        if !matches!(answer, Answer::Unknown(_)) {
            self.cache.insert(predicate.to_owned(), answer.clone());
        }
        answer
    }
}
fn parse_values(out: &str, vars: &[(String, Ty)]) -> Result<BTreeMap<String, Value>, String> {
    let mut result = BTreeMap::new();
    let tokens: Vec<_> = out
        .split(|c: char| c.is_whitespace() || c == '(' || c == ')')
        .filter(|s| !s.is_empty())
        .collect();
    for (i, (name, ty)) in vars.iter().enumerate() {
        let key = var(i);
        let p = tokens
            .iter()
            .position(|t| *t == key)
            .ok_or("missing solver value")?;
        let mut token = *tokens.get(p + 1).ok_or("missing solver value")?;
        if token == "_" {
            token = *tokens.get(p + 2).ok_or("missing bitvector value")?;
        }
        let value = if *ty == Ty::Bool {
            Value::Bool(match token {
                "true" => true,
                "false" => false,
                _ => return Err("invalid bool".into()),
            })
        } else {
            let Ty::Int(s, n) = ty else {
                return Err("invalid type".into());
            };
            let raw = if let Some(h) = token.strip_prefix("#x") {
                i128::from_str_radix(h, 16).map_err(|_| "invalid hex")?
            } else if let Some(b) = token.strip_prefix("#b") {
                i128::from_str_radix(b, 2).map_err(|_| "invalid binary")?
            } else if let Some(b) = token.strip_prefix("bv") {
                b.parse::<i128>().map_err(|_| "invalid bv")?
            } else {
                return Err(format!("invalid value {token}"));
            };
            let n = *n;
            let signed = if *s && raw >= 1i128 << (n - 1) {
                raw - (1i128 << n)
            } else {
                raw
            };
            let typ = if *s { format!("i{n}") } else { format!("u{n}") };
            Value::integer(&typ, signed).ok_or("invalid integer")?
        };
        result.insert(name.clone(), value);
    }
    Ok(result)
}
fn check_status(a: &Answer) -> Status {
    match a {
        Answer::Unsat => Status::Proved,
        Answer::Sat(_) => Status::Refuted,
        Answer::Unknown(_) => Status::Open,
    }
}
fn witness(a: &Answer) -> Option<BTreeMap<String, Value>> {
    if let Answer::Sat(w) = a {
        Some(w.clone())
    } else {
        None
    }
}
fn range_pred(ty: &Ty, lo: i128, hi: i128) -> String {
    range_pred_at(ty, 0, lo, hi)
}
fn range_pred_at(ty: &Ty, i: usize, lo: i128, hi: i128) -> String {
    let Ty::Int(s, n) = ty else {
        return "false".into();
    };
    let lit = |x: i128| format!("(_ bv{} {n})", x.rem_euclid(1i128 << n));
    let sign = if *s { "s" } else { "u" };
    format!(
        "(and (bv{sign}ge {} {}) (bv{sign}le {} {}))",
        var(i),
        lit(lo),
        var(i),
        lit(hi)
    )
}
// Find a minimum/maximum satisfying input by binary search. Each query is bounded.
fn extreme(
    session: &mut Session<'_>,
    diff: &str,
    ty: &Ty,
    mut lo: i128,
    mut hi: i128,
    minimum: bool,
) -> Option<i128> {
    while lo < hi {
        let mid = if minimum {
            lo + (hi - lo) / 2
        } else {
            lo + (hi - lo + 1) / 2
        };
        let r = if minimum {
            range_pred(ty, lo, mid)
        } else {
            range_pred(ty, mid, hi)
        };
        match session.query(&conj([diff.into(), r])) {
            Answer::Sat(values) => {
                let value = values.get(&session.vars[0].0)?.as_int()?;
                if minimum { hi = value } else { lo = value }
            }
            Answer::Unsat => {
                if minimum {
                    lo = mid + 1
                } else {
                    hi = mid - 1
                }
            }
            Answer::Unknown(_) => return None,
        }
    }
    Some(lo)
}
fn intervals(
    session: &mut Session<'_>,
    diff: &str,
    ty: &Ty,
    seed: &BTreeMap<String, Value>,
) -> (Vec<Interval>, bool) {
    let Some((lo, hi)) = ty.bounds() else {
        return (vec![], false);
    };
    if let Some(x) = seed.get(&session.vars[0].0).and_then(Value::as_int) {
        // A strict vs inclusive boundary often changes just one input.
        let other = conj([diff.into(), neg(&range_pred(ty, x, x))]);
        if matches!(session.query(&other), Answer::Unsat) {
            return (vec![Interval { start: x, end: x }], true);
        }
    }
    let mut pending = vec![(lo, hi)];
    let mut out = Vec::new();
    while let Some((lo, hi)) = pending.pop() {
        let pred = range_pred(ty, lo, hi);
        match session.query(&conj([diff.into(), pred.clone()])) {
            Answer::Unsat => continue,
            Answer::Unknown(_) => return (out, false),
            Answer::Sat(_) => {}
        }
        let Some(first) = extreme(session, diff, ty, lo, hi, true) else {
            return (out, false);
        };
        let Some(last) = extreme(session, diff, ty, first, hi, false) else {
            return (out, false);
        };
        match session.query(&conj([range_pred(ty, first, last), neg(diff)])) {
            Answer::Unsat => out.push(Interval {
                start: first,
                end: last,
            }),
            Answer::Unknown(_) => return (out, false),
            Answer::Sat(model) => {
                // This input is known to agree. Splitting here keeps each
                // contiguous region of differences in one subproblem.
                let Some(gap) = model.get(&session.vars[0].0).and_then(Value::as_int) else {
                    return (out, false);
                };
                if gap <= first || gap >= last {
                    return (out, false);
                }
                pending.push((gap + 1, last));
                pending.push((first, gap - 1));
            }
        }
    }
    out.sort_by_key(|x| x.start);
    (out, true)
}

fn region_literals(session: &Session<'_>, schemas: [&Schema; 2]) -> Option<BTreeSet<i128>> {
    let mut values = BTreeSet::new();
    let mut work = Vec::new();
    for schema in schemas {
        for node in &schema.nodes {
            for binding in &node.bindings {
                work.extend(&binding.args);
            }
        }
    }
    while let Some(expr) = work.pop() {
        if Instant::now() >= session.deadline
            || session
                .options
                .cancel
                .as_ref()
                .is_some_and(|c| c.load(Ordering::Relaxed))
        {
            return None;
        }
        match expr {
            Expr::Val(value) => {
                if let Some(n) = value.as_int() {
                    values.extend([n - 1, n, n + 1]);
                }
            }
            Expr::Op { args, .. } => work.extend(args),
            Expr::Ref(_) => {}
        }
    }
    Some(values)
}

fn box_pred(session: &Session<'_>, bounds: &[(i128, i128)]) -> String {
    conj(
        bounds
            .iter()
            .zip(&session.vars)
            .enumerate()
            .map(|(i, (&(lo, hi), (_, ty)))| range_pred_at(ty, i, lo, hi)),
    )
}

fn homogeneous(session: &mut Session<'_>, diff: &str, bounds: &[(i128, i128)]) -> Option<bool> {
    let pred = conj([box_pred(session, bounds), neg(diff)]);
    match session.query(&pred) {
        Answer::Unsat => Some(true),
        Answer::Sat(_) => Some(false),
        Answer::Unknown(_) => None,
    }
}

// Grow a certified box one axis at a time. Candidate endpoints come from
// program literals and their neighbours; binary search is valid because
// homogeneity is monotone under inclusion. The solver certifies every growth.
fn grow_box(
    session: &mut Session<'_>,
    diff: &str,
    mut bounds: Vec<(i128, i128)>,
    literals: &BTreeSet<i128>,
) -> Option<Vec<(i128, i128)>> {
    if homogeneous(session, diff, &bounds) != Some(true) {
        return None;
    }
    for i in 0..bounds.len() {
        let (min, max) = session.vars[i].1.bounds()?;
        let old = bounds[i];
        if old == (min, max) {
            continue;
        }
        bounds[i] = (min, max);
        match homogeneous(session, diff, &bounds) {
            Some(true) => continue,
            None => {
                return Some({
                    bounds[i] = old;
                    bounds
                });
            }
            Some(false) => bounds[i] = old,
        }
        let mut candidates: Vec<i128> = literals.range(min..=max).copied().collect();
        candidates.extend([min, max, old.0, old.1]);
        candidates.sort_unstable();
        candidates.dedup();
        let mut low = 0;
        let mut high = candidates.binary_search(&old.0).ok()?;
        while low < high {
            let mid = low + (high - low) / 2;
            bounds[i].0 = candidates[mid];
            match homogeneous(session, diff, &bounds) {
                Some(true) => high = mid,
                Some(false) => low = mid + 1,
                None => {
                    bounds[i].0 = candidates[high];
                    return Some(bounds);
                }
            }
        }
        bounds[i].0 = candidates[low];
        let mut low = candidates.binary_search(&old.1).ok()?;
        let mut high = candidates.len() - 1;
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            bounds[i].1 = candidates[mid];
            match homogeneous(session, diff, &bounds) {
                Some(true) => low = mid,
                Some(false) => high = mid - 1,
                None => {
                    bounds[i].1 = candidates[low];
                    return Some(bounds);
                }
            }
        }
        bounds[i].1 = candidates[low];
    }
    Some(bounds)
}

fn regions(
    session: &mut Session<'_>,
    diff: &str,
    first: &BTreeMap<String, Value>,
    schemas: [&Schema; 2],
) -> (Vec<BTreeMap<String, Interval>>, bool) {
    if session.vars.iter().any(|(_, ty)| ty.bounds().is_none()) {
        return (vec![], false);
    }
    let Some(literals) = region_literals(session, schemas) else {
        return (vec![], false);
    };
    // A literal boundary in one argument can affect the entire caller,
    // independently of every other input. Prove this before growing boxes.
    for i in 0..session.vars.len() {
        let (name, ty) = &session.vars[i];
        let Some(x) = first.get(name).and_then(Value::as_int) else {
            continue;
        };
        if !literals.contains(&x) {
            continue;
        }
        let axis = range_pred_at(ty, i, x, x);
        match session.query(&format!("(xor {diff} {axis})")) {
            Answer::Unsat => {
                let region = session
                    .vars
                    .iter()
                    .enumerate()
                    .map(|(j, (name, ty))| {
                        let (start, end) = if i == j { (x, x) } else { ty.bounds().unwrap() };
                        (name.clone(), Interval { start, end })
                    })
                    .collect();
                return (vec![region], true);
            }
            Answer::Unknown(_) => return (vec![], false),
            Answer::Sat(_) => {}
        }
    }
    let mut out = Vec::new();
    let mut boxes: Vec<String> = Vec::new();
    let mut current = first.clone();
    // Every returned box includes the latest uncovered witness. Each query
    // either certifies more coverage, finds an uncovered input, or stops on
    // the caller's time/query budget.
    loop {
        let Some(point) = session
            .vars
            .iter()
            .map(|(name, _)| current.get(name)?.as_int().map(|x| (x, x)))
            .collect::<Option<Vec<_>>>()
        else {
            return (out, false);
        };
        let Some(bounds) = grow_box(session, diff, point, &literals) else {
            return (out, false);
        };
        boxes.push(box_pred(session, &bounds));
        out.push(
            session
                .vars
                .iter()
                .zip(bounds)
                .map(|((name, _), (start, end))| (name.clone(), Interval { start, end }))
                .collect(),
        );
        let union = if boxes.len() == 1 {
            boxes[0].clone()
        } else {
            format!("(or {})", boxes.join(" "))
        };
        match session.query(&conj([diff.into(), neg(&union)])) {
            Answer::Unsat => return (out, true),
            Answer::Sat(w) => current = w,
            Answer::Unknown(_) => return (out, false),
        }
    }
}
/// For each state field vary only that input. A successful check means this
/// cannot affect full agreement, panic, or any other successor field. Varying
/// certified fields one at a time therefore preserves the projected graph.
/// The interface is (state..., args...) -> (panicked, [result], state...).
pub fn independent_state_fields(
    left: &Schema,
    right: &Schema,
    fields: usize,
    options: &Options,
) -> Result<Vec<bool>, String> {
    let deadline = Instant::now()
        .checked_add(options.timeout)
        .ok_or("invalid timeout")?;
    let mut t = Translation::new(options, deadline);
    let mut vars = Vec::new();
    let mut args = Vec::new();
    for p in &left.entry_node().ok_or("missing transition")?.inputs {
        let ty = Ty::parse(&p.ty)?;
        args.push(atom(ty.clone(), var(vars.len())));
        vars.push((p.id.clone(), ty));
    }
    if fields > args.len() {
        return Err("missing state fields".into());
    }
    let mut pair = |args: Vec<Term>| -> Result<(Term, Term, String), String> {
        t.calls.clear();
        let a = eval_node(left, &left.entry, args.clone(), &mut t)?;
        t.calls.clear();
        let b = eval_node(right, &right.entry, args, &mut t)?;
        if b.fields.len() <= fields || b.fields[0].ty != Ty::Bool {
            return Err("missing next state or panic flag".into());
        }
        let matches = same(&a, &b)?;
        Ok((a, b, matches))
    };
    let (a, b, eq) = pair(args.clone())?;
    let offset = b.fields.len() - fields;
    let mut probes = Vec::new();
    for i in 0..fields {
        let mut changed = args.clone();
        let ty = args[i].ty.clone();
        if b.fields[offset + i].ty != ty {
            return Err("inconsistent state type".into());
        }
        changed[i] = atom(ty.clone(), var(vars.len()));
        vars.push((format!("$other{i}"), ty));
        let (x, y, eq2) = pair(changed)?;
        let mut tests = vec![
            a.ok.clone(),
            b.ok.clone(),
            x.ok,
            y.ok.clone(),
            same(&b.fields[0], &y.fields[0])?,
        ];
        if eq != eq2 {
            tests.push(format!("(= {eq} {eq2})"))
        }
        for j in 0..fields {
            if j != i {
                tests.push(same(&b.fields[offset + j], &y.fields[offset + j])?)
            }
        }
        probes.push(neg(&conj(tests)));
    }
    let mut session = Session::new(options, deadline, vars, t.definitions);
    Ok(probes
        .iter()
        .map(|p| matches!(session.query(p), Answer::Unsat))
        .collect())
}

/// Compare all reachable pure computations for every input of the entry signature.
/// A panic is one observable outcome. Safety is reported independently.
pub fn compare(left: &Schema, right: &Schema, options: &Options) -> Report {
    let deadline = Instant::now()
        .checked_add(options.timeout)
        .unwrap_or_else(Instant::now);
    if options.timeout.is_zero()
        || options
            .cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::Relaxed))
    {
        return Report::open("budget exhausted or cancelled");
    }
    if left.format != 6 || right.format != 6 {
        return Report::open("unsupported schema format");
    }
    if [&left.nodes, &right.nodes].iter().any(|nodes| {
        let mut ids = HashSet::new();
        nodes.iter().any(|node| !ids.insert(&node.id))
    }) {
        return Report::open("duplicate node ID");
    }
    let Some(l) = left.entry_node() else {
        return Report::open("missing left entry");
    };
    let Some(r) = right.entry_node() else {
        return Report::open("missing right entry");
    };
    if l.inputs.len() != r.inputs.len() {
        return Report::open("input arity differs");
    }
    if l.results.len() != r.results.len() {
        return Report::open("result arity differs");
    }
    if !l.outputs.is_empty()
        && !r.outputs.is_empty()
        && (l.outputs.len() != r.outputs.len()
            || l.outputs
                .iter()
                .zip(&r.outputs)
                .any(|(a, b)| a.unit != b.unit))
    {
        return Report::open("output units or arity differ");
    }
    let mut vars = Vec::new();
    let mut args = Vec::new();
    let mut ids = HashSet::new();
    for (i, (a, b)) in l.inputs.iter().zip(&r.inputs).enumerate() {
        let ty = match Ty::parse(&a.ty) {
            Ok(t) => t,
            Err(e) => return Report::open(e),
        };
        if a.ty != b.ty || a.unit != b.unit || !ids.insert(a.id.clone()) {
            return Report::open("input signatures differ or duplicate input");
        }
        vars.push((a.id.clone(), ty.clone()));
        args.push(atom(ty, var(i)));
    }
    let mut translation = Translation::new(options, deadline);
    let a = match eval_node(left, &left.entry, args.clone(), &mut translation) {
        Ok(t) => t,
        Err(e) => return Report::open(e),
    };
    // Node IDs are local to each schema. Keep expression definitions shared,
    // while discarding calls translated against the other schema.
    translation.calls.clear();
    let b = match eval_node(right, &right.entry, args, &mut translation) {
        Ok(t) => t,
        Err(e) => return Report::open(e),
    };
    let eq = match same(&a, &b) {
        Ok(s) => s,
        Err(e) => return Report::open(e),
    };
    // Both undefined represents the same abstract panic outcome, with safety checked separately.
    let diff = format!(
        "(or (xor {} {}) (and {} {} (not {eq})))",
        a.ok, b.ok, a.ok, b.ok
    );
    let mut session = Session::new(options, deadline, vars, translation.definitions.clone());
    // Only an unsatisfiable stronger obligation certifies equality. A model
    // of it is not a counterexample. Fall back to the exact comparison.
    let cut_proof = (eq != "true")
        .then(|| relations::cutpoints(&mut session, left, right))
        .flatten();
    let sufficient = (eq != "true" && cut_proof.is_none())
        .then(|| translation.sufficient_equality(&a, &b))
        .flatten()
        .map(|test| format!("(not (and {} {} {test}))", a.ok, b.ok))
        .filter(|check| matches!(session.query(check), Answer::Unsat));
    let by_cuts = cut_proof.is_some();
    let smt = cut_proof.unwrap_or_else(|| session.script(sufficient.as_deref().unwrap_or(&diff)));
    // Both terms were lowered separately against the same typed inputs and
    // interned definitions. Identical outputs alone would miss a changed panic.
    let total_identity = eq == "true" && a.ok == "true" && b.ok == "true";
    let (primary, left_safe, right_safe) = if by_cuts || sufficient.is_some() {
        (Answer::Unsat, Answer::Unsat, Answer::Unsat)
    } else {
        (
            session.query(if total_identity { "false" } else { &diff }),
            session.query(&neg(&a.ok)),
            session.query(&neg(&b.ok)),
        )
    };
    // Refinement is optional. Keep most of the remaining caller budget
    // available for other obligations if this one has no concise regions.
    let now = Instant::now();
    let refinement_deadline = now + deadline.saturating_duration_since(now) / 3;
    session.deadline = refinement_deadline;
    // A single model can hide the opposite decision in another input class.
    let directions = if options.intervals
        && a.ty == Ty::Bool
        && matches!(primary, Answer::Sat(_))
        && matches!(left_safe, Answer::Unsat)
        && matches!(right_safe, Answer::Unsat)
        && let Some(deny) = witness(&session.query(&conj([a.text.clone(), neg(&b.text)])))
        && let Some(allow) = witness(&session.query(&conj([neg(&a.text), b.text.clone()])))
    {
        Some([deny, allow])
    } else {
        None
    };
    let (ranges, complete) = if options.intervals
        && session.vars.len() == 1
        && let Answer::Sat(seed) = &primary
    {
        let ty = session.vars[0].1.clone();
        intervals(&mut session, &diff, &ty, seed)
    } else {
        (vec![], matches!(primary, Answer::Unsat))
    };
    // Primary and safety results are already available. Relational
    // explanation gets part of the remaining time so an unsuccessful
    // explanation leaves time for certified regions.
    let full_deadline = session.deadline;
    let now = Instant::now();
    let explain_deadline = now + full_deadline.saturating_duration_since(now) / 2;
    session.deadline = explain_deadline;
    translation.deadline = explain_deadline;
    let exact_condition = if options.intervals
        && let Answer::Sat(w) = &primary
    {
        relations::explain(&mut session, &diff, w, left, right, &mut translation)
    } else {
        None
    };
    session.deadline = full_deadline;
    translation.deadline = full_deadline;
    let (region_boxes, complete) = if exact_condition.is_some() {
        (vec![], false)
    } else if options.intervals && session.vars.len() >= 2 {
        if let Answer::Sat(w) = &primary {
            regions(&mut session, &diff, w, [left, right])
        } else {
            (vec![], complete)
        }
    } else {
        (vec![], complete)
    };
    let reason = match &primary {
        Answer::Unknown(e) => e.clone(),
        Answer::Sat(_) => "observable difference".into(),
        Answer::Unsat if total_identity => "identical total terms".into(),
        Answer::Unsat if by_cuts => CUTS_MATCH.into(),
        Answer::Unsat
            if sufficient.is_some()
                && matches!(
                    translation.arithmetic.get(&a.text),
                    Some(Arithmetic::Product(_))
                ) =>
        {
            PRODUCTS_MATCH.into()
        }
        Answer::Unsat if sufficient.is_some() => "sufficient arithmetic conditions".into(),
        Answer::Unsat => "no observable difference".into(),
    };
    let primary_witness = if complete && !ranges.is_empty() && session.vars.len() == 1 {
        let (name, _) = &session.vars[0];
        let ty = &left.entry_node().unwrap().inputs[0].ty;
        Value::integer(ty, ranges[0].start)
            .map(|v| BTreeMap::from([(name.clone(), v)]))
            .or_else(|| witness(&primary))
    } else {
        witness(&primary)
    };
    Report {
        status: check_status(&primary),
        reason,
        witness: primary_witness,
        directions,
        safety: Safety {
            left: check_status(&left_safe),
            right: check_status(&right_safe),
            left_witness: witness(&left_safe),
            right_witness: witness(&right_safe),
        },
        intervals: ranges,
        regions: region_boxes,
        intervals_complete: complete,
        exact_condition,
        queries: session.queries,
        smt,
    }
}

#[cfg(test)]
mod differential;

#[cfg(test)]
mod sharing;
