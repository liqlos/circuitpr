//! Recover rule locations after alpha-renaming or extraction of a pure helper.
//! A match is only a proposed layout. Verification always uses the unmodified raw program.
use crate::{edits::same_local, projection::Projection};
use circuit_lift::ExprLocation;
use circuit_model::{Expr, Node, Schema, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Address {
    node: String,
    binding: String,
    path: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Head {
    Input(usize),
    Literal(Value),
    Op(String),
}
struct Term {
    head: Head,
    args: Vec<usize>,
    site: Option<Address>,
}

struct Expand<'a> {
    model: &'a Schema,
    contract: &'a Schema,
    terms: Vec<Term>,
    active: BTreeSet<String>,
    calls: BTreeMap<(String, Vec<usize>), Vec<usize>>,
}

impl<'a> Expand<'a> {
    fn new(model: &'a Schema, contract: &'a Schema) -> Self {
        Self {
            model,
            contract,
            terms: vec![],
            active: BTreeSet::new(),
            calls: BTreeMap::new(),
        }
    }
    fn term(&mut self, t: Term) -> usize {
        let id = self.terms.len();
        self.terms.push(t);
        id
    }
    fn node(&mut self, n: &Node, params: Vec<usize>) -> Option<Vec<usize>> {
        if n.kind != "pure" || n.effects.is_some() || params.len() != n.inputs.len() {
            return None;
        }
        let key = (n.id.clone(), params.clone());
        if let Some(outputs) = self.calls.get(&key) {
            return Some(outputs.clone());
        }
        if !self.active.insert(n.id.clone()) {
            return None;
        }
        let mut env: BTreeMap<_, _> = n.inputs.iter().map(|p| p.id.clone()).zip(params).collect();
        for b in &n.bindings {
            let mut site = Address {
                node: n.id.clone(),
                binding: b.id.clone(),
                path: vec![],
            };
            let t = self.expr(&b.expr(), &env, &mut site)?;
            if env.insert(b.id.clone(), t).is_some() {
                return None;
            }
        }
        let outputs = n
            .results
            .iter()
            .map(|r| env.get(&r.r#ref).copied())
            .collect::<Option<Vec<_>>>()?;
        self.active.remove(&n.id);
        self.calls.insert(key, outputs.clone());
        Some(outputs)
    }
    fn expr(
        &mut self,
        e: &Expr,
        env: &BTreeMap<String, usize>,
        site: &mut Address,
    ) -> Option<usize> {
        stacker::maybe_grow(256 * 1024, 2 * 1024 * 1024, || {
            let mut children = Vec::new();
            let head = match e {
                Expr::Ref(name) => return env.get(name).copied(),
                Expr::Val(x) => Head::Literal(x.clone()),
                Expr::Op { op, args } => {
                    for (i, a) in args.iter().enumerate() {
                        site.path.push(i);
                        children.push(self.expr(a, env, site)?);
                        site.path.pop();
                    }
                    if op == "identity" && children.len() == 1 {
                        return children.pop();
                    }
                    if let Some(id) = op.strip_prefix("call:")
                        && self.contract.node(id).is_none()
                    {
                        let callee = self.model.node(id)?;
                        if callee.is_manual() || callee.results.len() != 1 {
                            return None;
                        }
                        return self.node(callee, children)?.pop();
                    }
                    Head::Op(op.clone())
                }
            };
            Some(self.term(Term {
                head,
                args: children,
                site: Some(site.clone()),
            }))
        })
    }
    fn outputs(&mut self, n: &Node) -> Option<Vec<usize>> {
        let args = (0..n.inputs.len())
            .map(|i| {
                self.term(Term {
                    head: Head::Input(i),
                    args: vec![],
                    site: None,
                })
            })
            .collect();
        self.node(n, args)
    }
}

fn polarity(h: &Head) -> Option<bool> {
    match h {
        Head::Op(op) => match op.as_str() {
            "ge" | "gt" => Some(true),
            "lt" | "le" => Some(false),
            _ => None,
        },
        _ => None,
    }
}
fn invert(h: &Head) -> Option<Head> {
    let Head::Op(op) = h else { return None };
    Some(Head::Op(
        match op.as_str() {
            "lt" => "ge",
            "le" => "gt",
            "gt" => "le",
            "ge" => "lt",
            _ => return None,
        }
        .into(),
    ))
}

#[derive(Default)]
struct Match {
    slots: BTreeMap<Address, (Head, BTreeSet<Address>)>,
    seen: BTreeSet<(usize, usize, bool)>,
}
impl Match {
    fn walk(&mut self, left: &[Term], right: &[Term], x: usize, y: usize) -> Option<()> {
        let mut todo = vec![(x, y, false)];
        while let Some((x, y, flip)) = todo.pop() {
            if !self.seen.insert((x, y, flip)) {
                continue;
            }
            let (a, b) = (&left[x], &right[y]);
            if a.args.len() != b.args.len() {
                return None;
            }
            let new = if flip {
                invert(&b.head)?
            } else {
                b.head.clone()
            };
            if a.head != new {
                match (&a.head, &new) {
                    (Head::Literal(x), Head::Literal(y)) if x.ty() == y.ty() => (),
                    (x, y) if polarity(x).is_some() && polarity(x) == polarity(y) => (),
                    _ => return None,
                }
            }
            if let (Some(from), Some(to)) = (&a.site, &b.site) {
                let slot = self
                    .slots
                    .entry(from.clone())
                    .or_insert_with(|| (new.clone(), BTreeSet::new()));
                if slot.0 != new {
                    return None;
                }
                slot.1.insert(to.clone());
            }
            let rev = matches!(&a.head,Head::Op(op) if op=="if")
                && a.args.len() == 3
                && matches!((polarity(&left[a.args[0]].head),polarity(&right[b.args[0]].head)),(Some(x),Some(y)) if x!=y);
            for (i, x) in a.args.iter().enumerate() {
                let j = if rev && i != 0 { 3 - i } else { i };
                todo.push((*x, b.args[j], rev && i == 0));
            }
        }
        Some(())
    }
    fn reconstruct(
        &self,
        model: &Node,
        actual: &Node,
        sites: &[ExprLocation],
    ) -> Option<(Node, Vec<ExprLocation>)> {
        // Do not hide extra declarations or reintroduce dead bindings from the contract.
        if model
            .bindings
            .iter()
            .any(|b| !self.slots.keys().any(|k| k.binding == b.id))
        {
            return None;
        }
        let mut result = actual.clone();
        result.inputs = model.inputs.clone();
        result.outputs = model.outputs.clone();
        for p in result.inputs.iter_mut().chain(&mut result.outputs) {
            p.unit = None;
        }
        result.bindings = model.bindings.clone();
        result.results = model.results.clone();
        let mut mapped = Vec::new();
        for (dst, (value, src)) in &self.slots {
            let b = result.bindings.iter_mut().find(|x| x.id == dst.binding)?;
            if dst.path.is_empty() {
                if let Head::Op(op) = value {
                    b.op.clone_from(op);
                } else {
                    return None;
                }
            } else {
                let mut part = b.args.get_mut(dst.path[0])?;
                for &i in &dst.path[1..] {
                    let Expr::Op { args, .. } = part else {
                        return None;
                    };
                    part = args.get_mut(i)?;
                }
                match (part, value) {
                    (Expr::Val(v), Head::Literal(value)) => v.clone_from(value),
                    (Expr::Op { op, .. }, Head::Op(value)) => op.clone_from(value),
                    _ => return None,
                }
            }
            for key in src {
                for loc in sites.iter().filter(|e| {
                    e.node == key.node && e.binding == key.binding && e.path.matches(&key.path)
                }) {
                    let mut item = loc.clone();
                    item.node = dst.node.clone();
                    item.binding = dst.binding.clone();
                    item.path = dst.path.clone().into();
                    mapped.push(item);
                }
            }
        }
        Some((result, mapped))
    }
}

fn recover(n: &Node, contract: &Schema, p: &Projection) -> Option<(Node, Vec<ExprLocation>)> {
    let actual = p.schema.node(&n.id)?;
    if n.is_manual()
        || same_local(n, actual)
        || n.bindings.is_empty()
        || actual.bindings.is_empty()
        || !n
            .inputs
            .iter()
            .map(|p| &p.ty)
            .eq(actual.inputs.iter().map(|p| &p.ty))
        || !n
            .outputs
            .iter()
            .map(|p| &p.ty)
            .eq(actual.outputs.iter().map(|p| &p.ty))
        || n.bindings
            .iter()
            .map(|b| &b.id)
            .eq(actual.bindings.iter().map(|b| &b.id))
    {
        return None;
    }
    let mut a = Expand::new(contract, contract);
    let mut b = Expand::new(&p.schema, contract);
    let left = a.outputs(n)?;
    let right = b.outputs(actual)?;
    if left.len() != right.len() || left.is_empty() {
        return None;
    }
    let mut matched = Match::default();
    for (&x, &y) in left.iter().zip(&right) {
        matched.walk(&a.terms, &b.terms, x, y)?;
    }
    matched.reconstruct(n, actual, &p.expressions)
}

pub fn rebind(p: &mut Projection, contract: &Schema) {
    let replacements: Vec<_> = contract
        .nodes
        .iter()
        .filter_map(|n| recover(n, contract, p))
        .collect();
    for (n, locations) in replacements {
        let id = n.id.clone();
        p.expressions.retain(|e| e.node != id);
        p.expressions.extend(locations);
        *p.schema.node_mut(&id).unwrap() = n;
    }
}
