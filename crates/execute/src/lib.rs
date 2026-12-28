//! Type checking, concrete interpretation and Rust generation for CircuitPR.
use circuit_model::{Expr, FileMap, Node, Scenario, Schema, Value};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

fn grow<T>(f: impl FnOnce() -> T) -> T {
    stacker::maybe_grow(256 * 1024, 2 * 1024 * 1024, f)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub node: String,
    pub binding: Option<String>,
    pub path: Vec<usize>,
    pub message: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Options {
    /// Explicit hypothetical outputs, keyed by node ID.
    pub substitutions: BTreeMap<String, Vec<Value>>,
    pub fuel: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            substitutions: BTreeMap::new(),
            fuel: usize::MAX,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Step {
    pub node: String,
    pub binding: String,
    pub value: Value,
    pub simulated: bool,
    /// A prior call whose trace describes this repeated invocation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reused: Option<Reuse>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reuse {
    /// Index in Execution::calls.
    pub call: usize,
    /// Half-open range in Execution::trace.
    pub start: usize,
    pub end: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Returned { values: Vec<Value> },
    Panic { message: String },
    Open { message: String },
}
pub fn same_result_kind(a: &Outcome, b: &Outcome) -> bool {
    match (a, b) {
        (Outcome::Panic { message: a }, Outcome::Panic { message: b }) => a == b,
        (Outcome::Returned { values: a }, Outcome::Returned { values: b }) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(x, y)| !matches!(x, Value::Bool(_)) || x == y)
        }
        _ => false,
    }
}
fn flat(v: &[Value]) -> &[Value] {
    if let [Value::Tuple(xs)] = v { xs } else { v }
}
pub fn outcome_difference(a: &Outcome, b: &Outcome) -> Option<bool> {
    match (a, b) {
        (Outcome::Open { .. }, _) | (_, Outcome::Open { .. }) => None,
        (Outcome::Panic { .. }, Outcome::Panic { .. }) => Some(false),
        (Outcome::Returned { values: a }, Outcome::Returned { values: b }) => {
            Some(flat(a) != flat(b))
        }
        _ => Some(true),
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Execution {
    pub outcome: Outcome,
    pub trace: Vec<Step>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<Call>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Call {
    pub node: String,
    pub inputs: Vec<Value>,
    pub outputs: Vec<Value>,
    pub simulated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reused: Option<Reuse>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScenarioRun {
    pub name: String,
    pub runs: Vec<Execution>,
    pub error: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Generated {
    pub files: FileMap,
}

fn scalar(t: &str) -> bool {
    matches!(
        t,
        "bool" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64"
    )
}
fn tuple(types: &[String]) -> String {
    match types {
        [one] => one.clone(),
        _ => format!("({})", types.join(",")),
    }
}
fn tuple_fields(t: &str) -> Option<Vec<String>> {
    let inner = t.strip_prefix('(')?.strip_suffix(')')?;
    if inner.is_empty() {
        return Some(vec![]);
    }
    let mut depth = 0i32;
    let mut start = 0;
    let mut fields = Vec::new();
    for (i, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                fields.push(inner[start..i].to_string());
                start = i + 1
            }
            _ => {}
        }
    }
    fields.push(inner[start..].to_string());
    Some(fields)
}
pub fn infer(
    expr: &Expr,
    env: &BTreeMap<String, String>,
    schema: &Schema,
) -> Result<String, String> {
    grow(|| infer_inner(expr, env, schema))
}
fn infer_inner(
    expr: &Expr,
    env: &BTreeMap<String, String>,
    schema: &Schema,
) -> Result<String, String> {
    match expr {
        Expr::Ref(id) => env
            .get(id)
            .cloned()
            .ok_or_else(|| format!("Unknown reference {id}")),
        Expr::Val(v) => Ok(v.ty()),
        Expr::Op { op, args } => infer_op(op, args, env, schema),
    }
}
fn infer_op(
    op: &str,
    args: &[Expr],
    env: &BTreeMap<String, String>,
    schema: &Schema,
) -> Result<String, String> {
    grow(|| infer_op_inner(op, args, env, schema))
}
fn infer_op_inner(
    op: &str,
    args: &[Expr],
    env: &BTreeMap<String, String>,
    schema: &Schema,
) -> Result<String, String> {
    let ts = args
        .iter()
        .map(|a| infer(a, env, schema))
        .collect::<Result<Vec<_>, _>>()?;
    let arity = |n: usize| {
        if ts.len() == n {
            Ok(())
        } else {
            Err(format!("{op} expects {n} operands"))
        }
    };
    let same = || {
        if ts.windows(2).all(|p| p[0] == p[1]) {
            Ok(())
        } else {
            Err(format!("{op} requires equal types"))
        }
    };
    match op {
        "identity" => {
            arity(1)?;
            Ok(ts[0].clone())
        }
        "if" => {
            arity(3)?;
            if ts[0] != "bool" || ts[1] != ts[2] {
                return Err("if requires bool and equal branches".into());
            }
            Ok(ts[1].clone())
        }
        "and" | "or" => {
            arity(2)?;
            if ts.iter().any(|t| t != "bool") {
                return Err(format!("{op} requires bool"));
            }
            Ok("bool".into())
        }
        "not" => {
            arity(1)?;
            if ts[0] != "bool" {
                return Err("not requires bool".into());
            }
            Ok("bool".into())
        }
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" => {
            arity(2)?;
            same()?;
            if !scalar(&ts[0]) {
                return Err("comparison requires scalars".into());
            }
            Ok("bool".into())
        }
        "min" | "max" | "add_exact" | "sub_exact" | "mul_exact" | "add_wrapping"
        | "sub_wrapping" | "mul_wrapping" | "add_saturating" | "sub_saturating"
        | "mul_saturating" | "div" | "rem" | "div_ceil" | "bitand" | "bitor" | "bitxor" | "shl"
        | "shr" => {
            arity(2)?;
            same()?;
            if !scalar(&ts[0]) || ts[0] == "bool" {
                return Err(format!("{op} requires integer"));
            }
            if op == "div_ceil" && ts[0].starts_with('i') {
                return Err("div_ceil requires unsigned integer".into());
            }
            Ok(ts[0].clone())
        }
        "neg_exact" | "bitnot" => {
            arity(1)?;
            if !scalar(&ts[0]) || ts[0] == "bool" {
                return Err(format!("{op} requires integer"));
            }
            if op == "neg_exact" && !ts[0].starts_with('i') {
                return Err("neg_exact requires signed integer".into());
            }
            Ok(ts[0].clone())
        }
        "tuple" => Ok(format!("({})", ts.join(","))),
        x if x.starts_with("field:") => {
            arity(1)?;
            let i = x[6..].parse::<usize>().map_err(|_| "Invalid field index")?;
            tuple_fields(&ts[0])
                .and_then(|fs| fs.get(i).cloned())
                .ok_or_else(|| "Invalid tuple field".into())
        }
        x if x.starts_with("cast:") => {
            arity(1)?;
            let t = &x[5..];
            if !scalar(t) || t == "bool" || !scalar(&ts[0]) {
                return Err("Invalid cast".into());
            }
            Ok(t.into())
        }
        x if x.starts_with("call:") => {
            let n = schema
                .node(&x[5..])
                .ok_or_else(|| format!("Unknown callee {x}"))?;
            let expected: Vec<_> = n.inputs.iter().map(|p| p.ty.clone()).collect();
            if ts != expected {
                return Err(format!("Call {x}: expected {expected:?}, got {ts:?}"));
            }
            node_type(n, schema)
        }
        _ => Err(format!("Unsupported operator {op}")),
    }
}
fn node_type(node: &Node, _schema: &Schema) -> Result<String, String> {
    if node.outputs.is_empty() {
        return Err(format!(
            "Call to {} requires declared output types",
            node.id
        ));
    }
    Ok(tuple(
        &node
            .outputs
            .iter()
            .map(|p| p.ty.clone())
            .collect::<Vec<_>>(),
    ))
}

// Unknown units on integer literals are contextual. A mismatch between two
// explicitly annotated quantities is always rejected.
fn unit(
    e: &Expr,
    env: &BTreeMap<String, Option<String>>,
    schema: &Schema,
) -> Result<Option<String>, String> {
    grow(|| unit_inner(e, env, schema))
}
fn unit_inner(
    e: &Expr,
    env: &BTreeMap<String, Option<String>>,
    schema: &Schema,
) -> Result<Option<String>, String> {
    match e {
        Expr::Ref(id) => Ok(env.get(id).cloned().flatten()),
        Expr::Val(_) => Ok(None),
        Expr::Op { op, args } => unit_op(op, args, env, schema),
    }
}

fn unit_op(
    op: &str,
    args: &[Expr],
    env: &BTreeMap<String, Option<String>>,
    schema: &Schema,
) -> Result<Option<String>, String> {
    grow(|| unit_op_inner(op, args, env, schema))
}
fn unit_op_inner(
    op: &str,
    args: &[Expr],
    env: &BTreeMap<String, Option<String>>,
    schema: &Schema,
) -> Result<Option<String>, String> {
    let units = args
        .iter()
        .map(|a| unit(a, env, schema))
        .collect::<Result<Vec<_>, _>>()?;
    let same = |xs: &[Option<String>]| -> Result<Option<String>, String> {
        let mut result = None;
        for u in xs.iter().flatten() {
            if result.as_ref().is_some_and(|v| v != u) {
                return Err(format!("{op} mixes incompatible units {result:?} and {u}"));
            }
            result = Some(u.clone());
        }
        Ok(result)
    };
    match op {
        "if" if units.len() == 3 => same(&units[1..]),
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" => {
            same(&units)?;
            Ok(None)
        }
        "and" | "or" | "not" => Ok(None),
        "mul_exact" | "mul_wrapping" | "mul_saturating" if units.len() == 2 => {
            Ok(match (&units[0], &units[1]) {
                (Some(a), Some(b)) => Some(format!("{a}*{b}")),
                (a, b) => a.clone().or_else(|| b.clone()),
            })
        }
        "div" if units.len() == 2 => Ok(match (&units[0], &units[1]) {
            (Some(a), Some(b)) if a == b => None,
            (Some(a), Some(b)) => Some(format!("{a}/{b}")),
            (a, None) => a.clone(),
            (None, Some(b)) => Some(format!("1/{b}")),
        }),
        x if x.starts_with("call:") => {
            let n = schema
                .node(&x[5..])
                .ok_or_else(|| format!("Unknown call {x}"))?;
            for (u, p) in units.iter().zip(&n.inputs) {
                if u.is_some() && p.unit.is_some() && u != &p.unit {
                    return Err(format!("Call {} expects {:?}, got {:?}", n.id, p.unit, u));
                }
            }
            Ok(if n.outputs.len() == 1 {
                n.outputs[0].unit.clone()
            } else {
                None
            })
        }
        "tuple" => Ok(None),
        x if x.starts_with("field:") => Ok(None),
        _ => same(&units),
    }
}
pub fn validate(schema: &Schema) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut add = |code: &str, node: &str, binding: Option<&str>, message: String| {
        out.push(Diagnostic {
            code: code.into(),
            node: node.into(),
            binding: binding.map(str::to_string),
            path: vec![],
            message,
        })
    };
    if schema.format != 6 {
        add(
            "format",
            "",
            None,
            format!("Unsupported format {}", schema.format),
        );
    }
    if schema.entry_node().is_none() {
        add("entry", "", None, "Entry node not found".into());
    }
    let mut ids = BTreeSet::new();
    for n in &schema.nodes {
        if !ids.insert(&n.id) {
            add("duplicate_node", &n.id, None, "Duplicate node ID".into());
        }
        let mut env = BTreeMap::new();
        let mut units: BTreeMap<String, Option<String>> = BTreeMap::new();
        for p in &n.inputs {
            units.insert(p.id.clone(), p.unit.clone());
            if !scalar(&p.ty) {
                add("type", &n.id, None, format!("Unsupported type {}", p.ty));
            }
            if env.insert(p.id.clone(), p.ty.clone()).is_some() {
                add(
                    "duplicate",
                    &n.id,
                    None,
                    format!("Duplicate input {}", p.id),
                );
            }
        }
        if !n.observe.is_empty() {
            let types: BTreeMap<_, _> = n
                .outputs
                .iter()
                .map(|p| (p.id.clone(), p.ty.clone()))
                .collect();
            let units = n
                .outputs
                .iter()
                .map(|p| (p.id.clone(), p.unit.clone()))
                .collect();
            if types.is_empty()
                || types.len() != n.outputs.len()
                || n.results.len() != n.outputs.len()
            {
                add(
                    "observe",
                    &n.id,
                    None,
                    "Observations require uniquely named output ports".into(),
                );
            }
            for (label, e) in &n.observe {
                let valid = infer(e, &types, &Schema::default())
                    .and_then(|_| unit(e, &units, &Schema::default()));
                if let Err(err) = valid {
                    add("observe", &n.id, None, format!("{label}: {err}"))
                }
            }
        }
        if n.results.is_empty() && n.bindings.is_empty() {
            continue;
        }
        for b in &n.bindings {
            match unit_op(&b.op, &b.args, &units, schema) {
                Ok(u) => {
                    units.insert(b.id.clone(), u);
                }
                Err(e) => add("unit", &n.id, Some(&b.id), e),
            }
            match infer_op(&b.op, &b.args, &env, schema) {
                Ok(t) => {
                    if env.insert(b.id.clone(), t).is_some() {
                        add("duplicate", &n.id, Some(&b.id), "Duplicate binding".into());
                    }
                }
                Err(e) => add("type", &n.id, Some(&b.id), e),
            }
        }
        for r in &n.results {
            if !env.contains_key(&r.r#ref) {
                add("result", &n.id, None, format!("Unknown result {}", r.r#ref));
            }
        }
        if !n.outputs.is_empty() {
            if n.outputs.len() != n.results.len() {
                add("arity", &n.id, None, "Output count mismatch".into())
            }
            for (p, r) in n.outputs.iter().zip(&n.results) {
                if env.get(&r.r#ref) != Some(&p.ty) {
                    add("type", &n.id, Some(&r.r#ref), format!("Expected {}", p.ty));
                }
                let unit = n
                    .inputs
                    .iter()
                    .find(|i| i.id == r.r#ref)
                    .and_then(|i| i.unit.as_ref());
                if unit.is_some() && p.unit.as_ref() != unit {
                    add("unit", &n.id, Some(&r.r#ref), "Output unit mismatch".into());
                }
            }
        }
    }
    out
}

#[derive(Debug)]
enum Failure {
    Panic(String),
    Open(String),
}
fn integer_result(t: &str, n: i128) -> Result<Value, Failure> {
    Value::integer(t, n).ok_or_else(|| Failure::Panic(format!("{t} overflow")))
}
fn arithmetic(op: &str, v: &[Value]) -> Result<Value, Failure> {
    let t = v.first().map(Value::ty).unwrap_or_default();
    let a = v
        .first()
        .and_then(Value::as_int)
        .ok_or_else(|| Failure::Open("expected integer".into()))?;
    let b = v.get(1).and_then(Value::as_int).unwrap_or(0);
    let exact = |n: i128| {
        Value::integer(&t, n).ok_or_else(|| {
            let expr = match op {
                "add_exact" => format!("{a} + {b}"),
                "sub_exact" => format!("{a} − {b}"),
                "mul_exact" => format!("{a} × {b}"),
                "neg_exact" => format!("−({a})"),
                _ => n.to_string(),
            };
            Failure::Panic(format!("{expr} вне диапазона {t}"))
        })
    };
    let bounds = match t.as_str() {
        "u8" => (0, 255),
        "u16" => (0, 65535),
        "u32" => (0, u32::MAX as i128),
        "u64" => (0, u64::MAX as i128),
        "i8" => (i8::MIN as i128, i8::MAX as i128),
        "i16" => (i16::MIN as i128, i16::MAX as i128),
        "i32" => (i32::MIN as i128, i32::MAX as i128),
        "i64" => (i64::MIN as i128, i64::MAX as i128),
        _ => return Err(Failure::Open(format!("unsupported {t}"))),
    };
    let bits = match t.as_str() {
        "u8" | "i8" => 8,
        "u16" | "i16" => 16,
        "u32" | "i32" => 32,
        _ => 64,
    };
    let wrap = |n: i128| {
        let modulus = 1i128 << bits;
        let mut n = n.rem_euclid(modulus);
        if t.starts_with('i') && n >= modulus / 2 {
            n -= modulus
        }
        Value::integer(&t, n).unwrap()
    };
    let result = match op {
        "min" => a.min(b),
        "max" => a.max(b),
        "add_exact" => return exact(a + b),
        "sub_exact" => return exact(a - b),
        "mul_exact" => {
            return a
                .checked_mul(b)
                .ok_or_else(|| Failure::Panic(format!("{a} × {b} вне диапазона {t}")))
                .and_then(exact);
        }
        "neg_exact" => return exact(-a),
        "add_wrapping" => return Ok(wrap(a + b)),
        "sub_wrapping" => return Ok(wrap(a - b)),
        "mul_wrapping" => return Ok(wrap(a.wrapping_mul(b))),
        "add_saturating" => (a + b).clamp(bounds.0, bounds.1),
        "sub_saturating" => (a - b).clamp(bounds.0, bounds.1),
        "mul_saturating" => {
            return Ok(wrap(
                a.checked_mul(b)
                    .unwrap_or(if (a < 0) ^ (b < 0) {
                        i128::MIN
                    } else {
                        i128::MAX
                    })
                    .clamp(bounds.0, bounds.1),
            ));
        }
        "div_ceil" if !t.starts_with('i') => {
            if b == 0 {
                return Err(Failure::Panic("division by zero or overflow".into()));
            }
            let quotient = a / b;
            if a % b == 0 { quotient } else { quotient + 1 }
        }
        "div" | "rem" => {
            if b == 0 || (t.starts_with('i') && a == bounds.0 && b == -1) {
                return Err(Failure::Panic("division by zero or overflow".into()));
            }
            if op == "div" { a / b } else { a % b }
        }
        "bitand" => a & b,
        "bitor" => a | b,
        "bitxor" => a ^ b,
        "bitnot" => return Ok(wrap(!a)),
        "shl" | "shr" => {
            if b < 0 || b >= bits {
                return Err(Failure::Panic("shift overflow".into()));
            }
            if op == "shl" {
                return Ok(wrap(a << b));
            } else {
                a >> b
            }
        }
        _ => return Err(Failure::Open(format!("unsupported {op}"))),
    };
    exact(result)
}

struct Runner<'a> {
    nodes: &'a BTreeMap<&'a str, &'a Node>,
    options: &'a Options,
    fuel: usize,
    trace: Vec<Step>,
    calls: Vec<Call>,
    simulated: bool,
    deadline: Option<Instant>,
    active: BTreeSet<(String, String)>,
    cache: BTreeMap<(String, String, bool), (Vec<Value>, Reuse)>,
    impure: usize,
}
impl Runner<'_> {
    fn tick(&mut self) -> Result<(), Failure> {
        if self.deadline.is_some_and(|d| Instant::now() >= d) {
            return Err(Failure::Open("execution time budget exhausted".into()));
        }
        if self.fuel == 0 {
            return Err(Failure::Open("execution budget exhausted".into()));
        }
        self.fuel -= 1;
        Ok(())
    }
    fn node(&mut self, id: &str, args: Vec<Value>, simulated: bool) -> Result<Vec<Value>, Failure> {
        grow(|| self.node_inner(id, args, simulated))
    }
    fn node_inner(
        &mut self,
        id: &str,
        args: Vec<Value>,
        simulated: bool,
    ) -> Result<Vec<Value>, Failure> {
        self.tick()?;
        let n = self
            .nodes
            .get(id)
            .copied()
            .ok_or_else(|| Failure::Open(format!("unknown node {id}")))?;
        if args.len() != n.inputs.len() || args.iter().zip(&n.inputs).any(|(v, p)| v.ty() != p.ty) {
            return Err(Failure::Open(format!("invalid inputs to {id}")));
        }
        if !n.has_rule() {
            let v = self
                .options
                .substitutions
                .get(id)
                .ok_or_else(|| Failure::Open(format!("{id} has no behavior")))?;
            if !n.outputs.is_empty()
                && (v.len() != n.outputs.len()
                    || v.iter().zip(&n.outputs).any(|(v, p)| v.ty() != p.ty))
            {
                return Err(Failure::Open(format!("invalid substitution for {id}")));
            }
            for (i, v) in v.iter().enumerate() {
                self.trace.push(Step {
                    node: id.into(),
                    binding: format!("scenario:{i}"),
                    value: v.clone(),
                    simulated: true,
                    reused: None,
                });
            }
            self.simulated = true;
            self.impure = self.impure.saturating_add(1);
            self.calls.push(Call {
                node: id.into(),
                inputs: args,
                outputs: v.clone(),
                simulated: true,
                reused: None,
            });
            return Ok(v.clone());
        }
        if n.has_effects() {
            self.impure = self.impure.saturating_add(1);
        }
        let pure = !n.has_effects();
        let simulated_before = simulated || self.simulated;
        let key = (
            id.to_owned(),
            serde_json::to_string(&args).expect("values serialize"),
        );
        let cache_key = (key.0.clone(), key.1.clone(), simulated_before);
        if pure && let Some((values, reference)) = self.cache.get(&cache_key) {
            let values = values.clone();
            let reference = reference.clone();
            let value = match values.as_slice() {
                [one] => one.clone(),
                _ => Value::Tuple(values.clone()),
            };
            self.trace.push(Step {
                node: id.into(),
                binding: "$reuse".into(),
                value,
                simulated: simulated_before,
                reused: Some(reference.clone()),
            });
            self.calls.push(Call {
                node: id.into(),
                inputs: args,
                outputs: values.clone(),
                simulated: simulated_before,
                reused: Some(reference),
            });
            return Ok(values);
        }
        if !self.active.insert(key.clone()) {
            return Err(Failure::Open(format!(
                "recursive call with unchanged inputs to {id}"
            )));
        }
        let start = self.trace.len();
        let impure = self.impure;
        let inputs = args.clone();
        let result: Result<Vec<Value>, Failure> = (|| {
            let mut env: BTreeMap<_, _> = n.inputs.iter().map(|p| p.id.clone()).zip(args).collect();
            for b in &n.bindings {
                let v = self.operation(&b.op, &b.args, &env, simulated)?;
                self.trace.push(Step {
                    node: id.into(),
                    binding: b.id.clone(),
                    value: v.clone(),
                    simulated: simulated || self.simulated,
                    reused: None,
                });
                env.insert(b.id.clone(), v);
            }
            n.results
                .iter()
                .map(|r| {
                    env.get(&r.r#ref)
                        .cloned()
                        .ok_or_else(|| Failure::Open(format!("unknown result {}", r.r#ref)))
                })
                .collect()
        })();
        self.active.remove(&key);
        if let Ok(values) = &result {
            let index = self.calls.len();
            if pure && self.impure == impure && simulated_before == (simulated || self.simulated) {
                self.cache.insert(
                    cache_key,
                    (
                        values.clone(),
                        Reuse {
                            call: index,
                            start,
                            end: self.trace.len(),
                        },
                    ),
                );
            }
            self.calls.push(Call {
                node: id.into(),
                inputs,
                outputs: values.clone(),
                simulated: simulated || self.simulated,
                reused: None,
            });
        }
        result
    }
    fn expr(
        &mut self,
        e: &Expr,
        env: &BTreeMap<String, Value>,
        simulated: bool,
    ) -> Result<Value, Failure> {
        grow(|| self.expr_inner(e, env, simulated))
    }
    fn expr_inner(
        &mut self,
        e: &Expr,
        env: &BTreeMap<String, Value>,
        simulated: bool,
    ) -> Result<Value, Failure> {
        if !matches!(e, Expr::Op { .. }) {
            self.tick()?;
        }
        match e {
            Expr::Ref(id) => env
                .get(id)
                .cloned()
                .ok_or_else(|| Failure::Open(format!("unknown reference {id}"))),
            Expr::Val(v) => Ok(v.clone()),
            Expr::Op { op, args } => self.operation(op, args, env, simulated),
        }
    }
    fn operation(
        &mut self,
        op: &str,
        args: &[Expr],
        env: &BTreeMap<String, Value>,
        simulated: bool,
    ) -> Result<Value, Failure> {
        // The root of a binding is an operation too, without cloning its tree.
        self.tick()?;
        let arg = |s: &mut Self, i: usize| {
            args.get(i)
                .ok_or_else(|| Failure::Open(format!("missing operand for {op}")))
                .and_then(|e| s.expr(e, env, simulated))
        };
        if op == "if" {
            let Value::Bool(b) = arg(self, 0)? else {
                return Err(Failure::Open("if requires bool".into()));
            };
            return arg(self, if b { 1 } else { 2 });
        }
        if op == "and" || op == "or" {
            let Value::Bool(b) = arg(self, 0)? else {
                return Err(Failure::Open("expected bool".into()));
            };
            if (op == "and" && !b) || (op == "or" && b) {
                return Ok(Value::Bool(b));
            }
            return arg(self, 1);
        }
        let vals = args
            .iter()
            .map(|e| self.expr(e, env, simulated))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(id) = op.strip_prefix("call:") {
            let v = self.node(id, vals, simulated)?;
            return Ok(if v.len() == 1 {
                v[0].clone()
            } else {
                Value::Tuple(v)
            });
        }
        match op {
            "identity" => vals
                .first()
                .cloned()
                .ok_or_else(|| Failure::Open("missing operand".into())),
            "tuple" => Ok(Value::Tuple(vals)),
            "not" => match vals.first() {
                Some(Value::Bool(b)) => Ok(Value::Bool(!b)),
                _ => Err(Failure::Open("expected bool".into())),
            },
            "eq" | "ne" | "lt" | "le" | "gt" | "ge" => {
                if vals.len() != 2 {
                    return Err(Failure::Open("comparison arity".into()));
                }
                let ord = if let (Some(a), Some(b)) = (vals[0].as_int(), vals[1].as_int()) {
                    a.cmp(&b)
                } else {
                    match (&vals[0], &vals[1]) {
                        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
                        _ => return Err(Failure::Open("invalid comparison".into())),
                    }
                };
                Ok(Value::Bool(match op {
                    "eq" => ord.is_eq(),
                    "ne" => !ord.is_eq(),
                    "lt" => ord.is_lt(),
                    "le" => !ord.is_gt(),
                    "gt" => ord.is_gt(),
                    _ => !ord.is_lt(),
                }))
            }
            _ if op.starts_with("field:") => {
                let i = op[6..].parse::<usize>().ok();
                match vals.first() {
                    Some(Value::Tuple(v)) => i
                        .and_then(|i| v.get(i))
                        .cloned()
                        .ok_or_else(|| Failure::Open("invalid field".into())),
                    _ => Err(Failure::Open("expected tuple".into())),
                }
            }
            _ if op.starts_with("cast:") => {
                let t = &op[5..];
                let a = match vals.first() {
                    Some(Value::Bool(b)) => *b as i128,
                    Some(v) => v
                        .as_int()
                        .ok_or_else(|| Failure::Open("invalid cast".into()))?,
                    None => return Err(Failure::Open("invalid cast".into())),
                };
                let bits = match t {
                    "u8" | "i8" => 8,
                    "u16" | "i16" => 16,
                    "u32" | "i32" => 32,
                    "u64" | "i64" => 64,
                    _ => return Err(Failure::Open("invalid cast".into())),
                };
                let m = 1i128 << bits;
                let mut a = a.rem_euclid(m);
                if t.starts_with('i') && a >= m / 2 {
                    a -= m
                }
                integer_result(t, a)
            }
            _ => arithmetic(op, &vals),
        }
    }
}

pub fn execute(
    schema: &Schema,
    node: &str,
    inputs: &BTreeMap<String, Value>,
    options: &Options,
) -> Execution {
    execute_until(schema, node, inputs, options, None)
}

/// Execute until the caller's wall-clock deadline. An interrupted run is open
/// and retains the trace accumulated so far.
pub fn execute_until(
    schema: &Schema,
    node: &str,
    inputs: &BTreeMap<String, Value>,
    options: &Options,
    deadline: Option<Instant>,
) -> Execution {
    let nodes = match index(schema, deadline) {
        Ok(nodes) => nodes,
        Err(Failure::Open(message)) => {
            return Execution {
                outcome: Outcome::Open { message },
                trace: vec![],
                calls: vec![],
            };
        }
        Err(Failure::Panic(_)) => unreachable!(),
    };
    execute_indexed(&nodes, node, inputs, options, deadline)
}

fn index(schema: &Schema, deadline: Option<Instant>) -> Result<BTreeMap<&str, &Node>, Failure> {
    let mut nodes = BTreeMap::new();
    for n in &schema.nodes {
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return Err(Failure::Open("execution time budget exhausted".into()));
        }
        nodes.entry(n.id.as_str()).or_insert(n);
    }
    Ok(nodes)
}

fn execute_indexed(
    nodes: &BTreeMap<&str, &Node>,
    node: &str,
    inputs: &BTreeMap<String, Value>,
    options: &Options,
    deadline: Option<Instant>,
) -> Execution {
    let mut r = Runner {
        nodes,
        options,
        fuel: options.fuel,
        trace: vec![],
        calls: vec![],
        simulated: false,
        deadline,
        active: BTreeSet::new(),
        cache: BTreeMap::new(),
        impure: 0,
    };
    let result = (|| {
        let n = nodes
            .get(node)
            .copied()
            .ok_or_else(|| Failure::Open(format!("unknown node {node}")))?;
        if inputs.len() != n.inputs.len() {
            return Err(Failure::Open("input count mismatch".into()));
        }
        let args = n
            .inputs
            .iter()
            .map(|p| {
                inputs
                    .get(&p.id)
                    .cloned()
                    .ok_or_else(|| Failure::Open(format!("missing {}", p.id)))
            })
            .collect::<Result<_, _>>()?;
        r.node(node, args, false)
    })();
    let outcome = match result {
        Ok(values) => Outcome::Returned { values },
        Err(Failure::Panic(message)) => Outcome::Panic { message },
        Err(Failure::Open(message)) => Outcome::Open { message },
    };
    Execution {
        outcome,
        trace: r.trace,
        calls: r.calls,
    }
}
pub fn scenario(schema: &Schema, s: &Scenario) -> ScenarioRun {
    scenario_until(schema, s, None)
}

/// Run every row against a shared deadline.
pub fn scenario_until(schema: &Schema, s: &Scenario, deadline: Option<Instant>) -> ScenarioRun {
    let mut runs: Vec<Execution> = vec![];
    let mut feedback: BTreeMap<String, Value> = BTreeMap::new();
    let mut error = None;
    let nodes = match index(schema, deadline) {
        Ok(nodes) => nodes,
        Err(_) if s.rows.is_empty() => BTreeMap::new(),
        Err(_) => {
            return ScenarioRun {
                name: s.name.clone(),
                runs,
                error: Some("execution time budget exhausted".into()),
            };
        }
    };
    for row in &s.rows {
        let mut row = row.clone();
        for (input, output) in &s.feedback {
            if let Some(v) = feedback.get(output) {
                row.insert(input.clone(), v.clone());
            }
        }
        let run = execute_indexed(&nodes, &s.node, &row, &Options::default(), deadline);
        feedback.clear();
        if let Outcome::Returned { values } = &run.outcome {
            if let Some(n) = schema.node(&s.node) {
                for (i, r) in n.results.iter().enumerate() {
                    if let Some(v) = values.get(i) {
                        feedback.insert(r.r#ref.clone(), v.clone());
                    }
                }
                for (i, p) in n.outputs.iter().enumerate() {
                    if let Some(v) = values.get(i) {
                        feedback.insert(p.id.clone(), v.clone());
                    }
                }
            }
        } else {
            error = Some("scenario stopped after non-returning execution".into());
        }
        runs.push(run);
        if error.is_some() {
            break;
        }
    }
    ScenarioRun {
        name: s.name.clone(),
        runs,
        error,
    }
}

use anyhow::{Context, Result, anyhow, bail};
pub fn ident(s: &str) -> String {
    let keywords = [
        "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn",
        "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
        "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
        "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do",
        "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try",
        "gen",
    ];
    if s.is_empty()
        || !s
            .chars()
            .enumerate()
            .all(|(i, c)| c.is_ascii_alphabetic() || c == '_' || (i > 0 && c.is_ascii_digit()))
        || keywords.contains(&s)
        || s == "_"
    {
        format!(
            "c_{}",
            s.as_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        )
    } else {
        s.into()
    }
}
fn rust_ty(t: &str) -> Result<String> {
    if scalar(t) {
        return Ok(t.into());
    }
    if let Some(ts) = tuple_fields(t) {
        let fields = ts.iter().map(|t| rust_ty(t)).collect::<Result<Vec<_>>>()?;
        return Ok(format!(
            "({})",
            fields.iter().map(|s| format!("{s},")).collect::<String>()
        ));
    }
    bail!("unsupported Rust type {t}")
}
fn literal(v: &Value) -> Result<String> {
    Ok(match v {
        Value::Bool(x) => x.to_string(),
        Value::Tuple(vs) => format!(
            "({})",
            vs.iter()
                .map(|v| literal(v).map(|s| format!("{s},")))
                .collect::<Result<String>>()?
        ),
        _ => format!("{}{}", v.as_int().context("invalid integer")?, v.ty()),
    })
}
fn emit(e: &Expr, schema: &Schema, env: &BTreeMap<String, String>) -> Result<String> {
    grow(|| emit_inner(e, schema, env))
}
fn emit_inner(e: &Expr, schema: &Schema, env: &BTreeMap<String, String>) -> Result<String> {
    match e {
        Expr::Ref(id) => Ok(ident(id)),
        Expr::Val(v) => literal(v),
        Expr::Op { op, args } => emit_op(op, args, schema, env),
    }
}
fn emit_op(
    op: &str,
    args: &[Expr],
    schema: &Schema,
    env: &BTreeMap<String, String>,
) -> Result<String> {
    grow(|| emit_op_inner(op, args, schema, env))
}
fn emit_op_inner(
    op: &str,
    args: &[Expr],
    schema: &Schema,
    env: &BTreeMap<String, String>,
) -> Result<String> {
    let a = args
        .iter()
        .map(|v| emit(v, schema, env))
        .collect::<Result<Vec<_>>>()?;
    let p = |i: usize| {
        a.get(i)
            .map(String::as_str)
            .ok_or_else(|| anyhow!("missing operand {op}"))
    };
    let x = || p(0);
    let y = || p(1);
    Ok(match op {
        "identity" => x()?.into(),
        "if" => format!("(if {} {{ {} }} else {{ {} }})", x()?, y()?, p(2)?),
        "not" => format!("(!{})", x()?),
        "neg_exact" => format!("({}).checked_neg().expect(\"negation overflow\")", x()?),
        "bitnot" => format!("(!{})", x()?),
        "min" | "max" => format!("std::cmp::{op}({}, {})", x()?, y()?),
        "tuple" => format!(
            "({})",
            a.iter().map(|s| format!("{s},")).collect::<String>()
        ),
        "add_exact" | "sub_exact" | "mul_exact" | "add_wrapping" | "sub_wrapping"
        | "mul_wrapping" | "add_saturating" | "sub_saturating" | "mul_saturating" => {
            let (verb, mode) = op.split_once('_').unwrap();
            let method = match mode {
                "exact" => "checked",
                "wrapping" => "wrapping",
                "saturating" => "saturating",
                _ => unreachable!(),
            };
            let suffix = if mode == "exact" {
                ".expect(\"arithmetic overflow\")"
            } else {
                ""
            };
            format!("({}).{method}_{verb}({}){suffix}", x()?, y()?)
        }
        "div_ceil" => format!("({}).div_ceil({})", x()?, y()?),
        "div" | "rem" => format!(
            "({}).checked_{}({}).expect(\"division by zero or overflow\")",
            x()?,
            if op == "div" { "div" } else { "rem" },
            y()?
        ),
        "shl" | "shr" => format!(
            "({}).checked_{}(u32::try_from({}).expect(\"invalid shift\")).expect(\"shift overflow\")",
            x()?,
            op,
            y()?
        ),
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "and" | "or" | "bitand" | "bitor" | "bitxor" => {
            let operator = match op {
                "eq" => "==",
                "ne" => "!=",
                "lt" => "<",
                "le" => "<=",
                "gt" => ">",
                "ge" => ">=",
                "and" => "&&",
                "or" => "||",
                "bitand" => "&",
                "bitor" => "|",
                _ => "^",
            };
            format!("({} {operator} {})", x()?, y()?)
        }
        s if s.starts_with("cast:") => format!("({} as {})", x()?, &s[5..]),
        s if s.starts_with("field:") => format!("({}).{}", x()?, &s[6..]),
        s if s.starts_with("call:") => format!("{}({})", ident(&s[5..]), a.join(", ")),
        _ => bail!("unsupported operator {op}"),
    })
}
/// Generate a standalone public Rust function. All dependencies use their generated identifiers.
pub fn function(schema: &Schema, node: &str) -> Result<String> {
    let n = schema.node(node).context("unknown node")?;
    if !n.has_rule() {
        bail!("no behavior for {node}")
    }
    let mut names = BTreeSet::new();
    for id in n
        .inputs
        .iter()
        .map(|p| &p.id)
        .chain(n.bindings.iter().map(|b| &b.id))
    {
        if !names.insert(ident(id)) {
            bail!("Rust identifier collision in {node}: {id}")
        }
    }
    let mut env: BTreeMap<_, _> = n
        .inputs
        .iter()
        .map(|p| (p.id.clone(), p.ty.clone()))
        .collect();
    let params = n
        .inputs
        .iter()
        .map(|p| Ok(format!("{}: {}", ident(&p.id), rust_ty(&p.ty)?)))
        .collect::<Result<Vec<_>>>()?
        .join(", ");
    let mut body = String::new();
    for b in &n.bindings {
        let ty =
            infer_op(&b.op, &b.args, &env, schema).map_err(|s| anyhow!("{node}/{}: {s}", b.id))?;
        let code = emit_op(&b.op, &b.args, schema, &env)?;
        body.push_str(&format!("    let {} = {code};\n", ident(&b.id)));
        env.insert(b.id.clone(), ty);
    }
    let types = n
        .results
        .iter()
        .map(|r| env.get(&r.r#ref).cloned().context("unknown result"))
        .collect::<Result<Vec<_>>>()?;
    let ret = rust_ty(&tuple(&types))?;
    let results: Vec<_> = n.results.iter().map(|r| ident(&r.r#ref)).collect();
    let expr = if results.len() == 1 {
        results[0].clone()
    } else {
        format!(
            "({})",
            results.iter().map(|s| format!("{s},")).collect::<String>()
        )
    };
    Ok(format!(
        "pub fn {}({params}) -> {ret} {{\n{body}    {expr}\n}}\n",
        ident(node)
    ))
}
pub fn generate(schema: &Schema) -> Result<Generated> {
    generate_with_manual(schema, &FileMap::new())
}
/// Manual nodes require their original Rust file and a valid bound symbol. Files are preserved.
pub fn generate_with_manual(schema: &Schema, manual: &FileMap) -> Result<Generated> {
    let errors = validate(schema);
    if !errors.is_empty() {
        bail!("invalid schema: {errors:?}")
    }
    let mut files = FileMap::new();
    let mut code = String::new();
    let mut names = BTreeSet::new();
    let mut modules = BTreeSet::<String>::new();
    for n in &schema.nodes {
        if !names.insert(ident(&n.id)) {
            bail!("Rust identifier collision: {}", n.id)
        }
        if n.is_manual() || !n.has_rule() {
            let imp = n
                .implementation
                .as_ref()
                .context("missing manual implementation")?;
            let file = imp
                .file
                .as_ref()
                .context("manual implementation needs file")?;
            let path = std::path::Path::new(file);
            if path.is_absolute()
                || path
                    .components()
                    .any(|c| !matches!(c, std::path::Component::Normal(_)))
                || !file.ends_with(".rs")
            {
                bail!("unsafe file path {file}")
            }
            let contents = manual.get(file).context("missing manual source")?;
            files.insert(file.clone(), contents.clone());
            let symbol = imp.symbol.strip_prefix("crate::").unwrap_or(&imp.symbol);
            let parts: Vec<_> = symbol.split("::").collect();
            if parts.len() < 2 || !parts.iter().all(|p| ident(p) == *p) {
                bail!("manual symbol must be a valid crate module path: {symbol}")
            }
            let module = parts[..parts.len() - 1].join("/");
            if file != &format!("src/{module}.rs") && file != &format!("src/{module}/mod.rs") {
                bail!("file {file} does not match module {module}")
            }
            for i in 1..parts.len() {
                let current = parts[..i].join("/");
                modules.insert(current);
            }
            let params = n
                .inputs
                .iter()
                .map(|p| Ok(format!("{}: {}", ident(&p.id), rust_ty(&p.ty)?)))
                .collect::<Result<Vec<_>>>()?
                .join(", ");
            let types = n.outputs.iter().map(|p| p.ty.clone()).collect::<Vec<_>>();
            if types.is_empty() {
                bail!("manual node needs declared outputs")
            }
            let args = n
                .inputs
                .iter()
                .map(|p| ident(&p.id))
                .collect::<Vec<_>>()
                .join(", ");
            code.push_str(&format!(
                "pub fn {}({params}) -> {} {{ crate::{symbol}({args}) }}\n",
                ident(&n.id),
                rust_ty(&tuple(&types))?
            ));
        } else {
            code.push_str(&function(schema, &n.id)?);
            code.push('\n');
        }
    }
    // Declare the roots of the supplied module tree. Existing module files
    // retain their contents; missing intermediate directories get mod.rs.
    for module in &modules {
        let (parent, name) = module.rsplit_once('/').unwrap_or(("", module));
        if parent.is_empty() {
            code = format!("pub mod {name};\n{code}");
        } else {
            let parent_file = format!("src/{parent}.rs");
            let parent_mod = format!("src/{parent}/mod.rs");
            let declaration = format!("pub mod {name};\n");
            if let Some(source) = files.get(&parent_file).or_else(|| files.get(&parent_mod)) {
                if !source.contains(&format!("mod {name}")) {
                    bail!("parent module {parent} must declare {name}")
                }
            } else {
                let source = files.entry(parent_mod).or_default();
                if !source.contains(&declaration) {
                    source.push_str(&declaration);
                }
            }
        }
    }
    if files.contains_key("src/lib.rs") || files.contains_key("Cargo.toml") {
        bail!("manual source conflicts with generated files")
    }
    files.insert(
        "Cargo.toml".into(),
        "[package]\nname = \"circuit-generated\"\nversion = \"0.1.0\"\nedition = \"2024\"\n".into(),
    );
    files.insert("src/lib.rs".into(), code);
    Ok(Generated { files })
}
/// Export concrete Kani harnesses. Exporting does not establish any theorem.
pub fn kani(schema: &Schema) -> Result<String> {
    let n = schema.entry_node().context("missing entry")?;
    if n.inputs.iter().any(|p| !scalar(&p.ty)) {
        bail!("unsupported input")
    }
    let code = generate(schema)?
        .files
        .remove("src/lib.rs")
        .context("missing source")?;
    let args = n
        .inputs
        .iter()
        .map(|p| format!("let {}: {} = kani::any();", ident(&p.id), p.ty))
        .collect::<Vec<_>>()
        .join("\n    ");
    let call = n
        .inputs
        .iter()
        .map(|p| ident(&p.id))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "{code}\n#[cfg(kani)]\n#[kani::proof]\nfn check_entry() {{\n    {args}\n    let _ = {}({call});\n}}\n",
        ident(&n.id)
    ))
}
/// Render a binding or its nested operand as a Rust expression for a patch preview.
pub fn expression(schema: &Schema, node: &str, binding: &str, path: &[usize]) -> Result<String> {
    let n = schema.node(node).context("unknown node")?;
    let mut env: BTreeMap<_, _> = n
        .inputs
        .iter()
        .map(|p| (p.id.clone(), p.ty.clone()))
        .collect();
    for b in &n.bindings {
        if b.id == binding {
            if let Some((&first, rest)) = path.split_first() {
                let mut expr = b.args.get(first).context("invalid operand path")?;
                for &i in rest {
                    let Expr::Op { args, .. } = expr else {
                        bail!("path enters a leaf")
                    };
                    expr = args.get(i).context("invalid operand path")?;
                }
                infer(expr, &env, schema).map_err(|e| anyhow!(e))?;
                return emit(expr, schema, &env);
            }
            infer_op(&b.op, &b.args, &env, schema).map_err(|e| anyhow!(e))?;
            return emit_op(&b.op, &b.args, schema, &env);
        }
        let ty = infer_op(&b.op, &b.args, &env, schema).map_err(|e| anyhow!(e))?;
        env.insert(b.id.clone(), ty);
    }
    bail!("unknown binding {binding}")
}
/// Export a Kani harness comparing two generated models for every scalar input.
/// The generated harness must be run by Kani to establish the claim.
pub fn kani_equivalence(left: &Schema, right: &Schema) -> Result<String> {
    let a = left.entry_node().context("missing left entry")?;
    let b = right.entry_node().context("missing right entry")?;
    let types_a: Vec<_> = a.inputs.iter().map(|p| &p.ty).collect();
    let types_b: Vec<_> = b.inputs.iter().map(|p| &p.ty).collect();
    if types_a != types_b || types_a.iter().any(|t| !scalar(t)) {
        bail!("entries require matching scalar input types")
    }
    let left_code = generate(left)?
        .files
        .remove("src/lib.rs")
        .context("missing left source")?;
    let right_code = generate(right)?
        .files
        .remove("src/lib.rs")
        .context("missing right source")?;
    let args = a
        .inputs
        .iter()
        .enumerate()
        .map(|(i, p)| format!("let input_{i}: {} = kani::any();", p.ty))
        .collect::<Vec<_>>()
        .join("\n    ");
    let values = (0..a.inputs.len())
        .map(|i| format!("input_{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "mod specification {{\n{left_code}\n}}\nmod implementation {{\n{right_code}\n}}\n#[cfg(kani)]\n#[kani::proof]\nfn check_equivalence() {{\n    {args}\n    assert_eq!(specification::{}({values}), implementation::{}({values}));\n}}\n",
        ident(&a.id),
        ident(&b.id)
    ))
}

mod formula;
pub use formula::{format_formula, parse_formula};
