//! Lossless projection from source expressions to the editable rule view.
//! Keep the unprojected program separately as the right hand side of verification.
use circuit_lift::{ExprLocation, Lifted};
use circuit_model::{Binding, Expr, Node, Output, Schema};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Choice {
    pub node: String,
    pub binding: String,
    pub tariff: String,
    pub threshold: String,
    pub linked: Binding,
    pub independent: Binding,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Projection {
    pub schema: Schema,
    pub expressions: Vec<ExprLocation>,
    pub choices: Vec<Choice>,
    #[serde(skip)]
    pub(crate) groups: Vec<(String, [String; 3])>,
}

fn cmp(op: &str) -> Option<&'static str> {
    match op {
        "lt" => Some("ge"),
        "le" => Some("gt"),
        "gt" => Some("le"),
        "ge" => Some("lt"),
        "eq" => Some("ne"),
        "ne" => Some("eq"),
        _ => None,
    }
}

fn fresh(node: &Node, prefix: &str) -> String {
    let mut name = prefix.to_string();
    let mut i = 2;
    while node.binding(&name).is_some() || node.inputs.iter().any(|p| p.id == name) {
        name = format!("{prefix}_{i}");
        i += 1;
    }
    name
}

struct Cap<'a> {
    input: &'a Expr,
    threshold: &'a Expr,
    comparison: &'a str,
    cutoff: &'a Expr,
    lower: &'a Expr,
    upper: &'a Expr,
    can_link: bool,
}
fn cap(b: &Binding) -> Option<Cap<'_>> {
    if b.op != "if" {
        return None;
    }
    let [
        Expr::Op { op, args },
        x @ Expr::Ref(_),
        Expr::Op {
            op: op2,
            args: otherwise,
        },
    ] = b.args.as_slice()
    else {
        return None;
    };
    if op != "lt" || op2 != "if" {
        return None;
    }
    let [y, threshold @ Expr::Val(t)] = args.as_slice() else {
        return None;
    };
    let [
        Expr::Op {
            op: comparison,
            args: c,
        },
        lower @ Expr::Val(lo),
        upper @ Expr::Val(hi),
    ] = otherwise.as_slice()
    else {
        return None;
    };
    if !matches!(comparison.as_str(), "lt" | "le") {
        return None;
    }
    let [z, cutoff @ Expr::Val(v)] = c.as_slice() else {
        return None;
    };
    if x != y || y != z || t.ty() != lo.ty() || t.ty() != v.ty() || t.ty() != hi.ty() {
        return None;
    }
    // The first cutoff may be replaced by min only when the later rate fits
    // every input reaching it and the lower branch does not cross the cutoff.
    let pivot = v.as_int()? + i128::from(comparison == "le");
    let can_link = lo == t && t.as_int()? <= pivot && hi.as_int()? <= pivot;
    Some(Cap {
        input: x,
        threshold,
        comparison,
        cutoff,
        lower,
        upper,
        can_link,
    })
}

fn relabel(
    source: &[ExprLocation],
    to: &mut Vec<ExprLocation>,
    id: &str,
    old: &[usize],
    new: &[usize],
) {
    for src in source.iter().filter(|p| p.path.matches(old)) {
        let mut p = src.clone();
        p.binding = id.to_owned();
        p.path = new.to_owned().into();
        to.push(p);
    }
}

fn project_caps(
    node: &mut Node,
    loc: &mut Vec<ExprLocation>,
    choices: &mut Vec<Choice>,
    groups: &mut Vec<(String, [String; 3])>,
    expected: Option<&Node>,
) {
    for i in (0..node.bindings.len()).rev() {
        let binding = node.bindings[i].clone();
        let Some(c) = cap(&binding) else {
            continue;
        };
        let upper = fresh(node, "upper");
        let tariff = fresh(node, "tariff");
        let id = &binding.id;
        let linked = Binding::new(id, Expr::op("min", [c.input.clone(), Expr::var(&tariff)]));
        let independent = Binding::new(
            id,
            Expr::op(
                "if",
                [
                    Expr::op("lt", [c.input.clone(), c.threshold.clone()]),
                    c.input.clone(),
                    Expr::var(&tariff),
                ],
            ),
        );
        let link = c.can_link
            && expected
                .and_then(|n| n.binding(id))
                .is_none_or(|b| b.op == "min");
        let chosen = if link {
            linked.clone()
        } else {
            independent.clone()
        };
        if c.can_link {
            choices.push(Choice {
                node: node.id.clone(),
                binding: id.clone(),
                threshold: upper.clone(),
                tariff: tariff.clone(),
                linked,
                independent,
            });
        }
        let upper_rule = Binding::new(
            &upper,
            Expr::op(
                cmp(c.comparison).unwrap(),
                [c.input.clone(), c.cutoff.clone()],
            ),
        );
        let rate = Binding::new(
            &tariff,
            Expr::op("if", [Expr::var(&upper), c.upper.clone(), c.lower.clone()]),
        );
        let old: Vec<_> = loc
            .iter()
            .filter(|e| e.node == node.id && e.binding == *id)
            .cloned()
            .collect();
        loc.retain(|e| e.node != node.id || e.binding != *id);
        for (from, to) in [
            (vec![2, 0], vec![]),
            (vec![2, 0, 0], vec![0]),
            (vec![2, 0, 1], vec![1]),
        ] {
            relabel(&old, loc, &upper, &from, &to);
        }
        relabel(&old, loc, &tariff, &[2], &[]);
        relabel(&old, loc, &tariff, &[2, 0], &[0]);
        for src in &old {
            let path = Vec::from(src.path.clone());
            if path == [2, 1] || path == [2, 2] || path == [2, 2, 0] {
                let idx = if path[1] == 1 { 2 } else { 1 };
                // Prefer the literal over the surrounding block.
                if path == [2, 2] && old.iter().any(|p| p.path.matches(&[2, 2, 0])) {
                    continue;
                }
                loc.push(ExprLocation {
                    binding: tariff.clone(),
                    path: vec![idx].into(),
                    ..src.clone()
                });
            }
        }
        relabel(&old, loc, id, &[], &[]);
        if link {
            relabel(&old, loc, &tariff, &[0, 1], &[2]);
            relabel(&old, loc, id, &[1], &[0]);
            relabel(&old, loc, id, &[2], &[1]);
        } else {
            for src in &old {
                let path = Vec::from(src.path.clone());
                if path.first().is_some_and(|i| *i <= 1) || path == [2] {
                    loc.push(src.clone());
                }
            }
        }
        groups.push((node.id.clone(), [upper, tariff, id.clone()]));
        node.bindings.splice(i..=i, [upper_rule, rate, chosen]);
    }
}

fn simplify_outputs(node: &mut Node, loc: &mut [ExprLocation]) {
    let mut removed = BTreeSet::new();
    let mut renames = BTreeMap::new();
    for (i, res) in node.results.iter().enumerate() {
        let old = &res.r#ref;
        if !old.starts_with("__result_") {
            continue;
        }
        let Some(b) = node.binding(old) else { continue };
        if b.op == "identity"
            && let [Expr::Ref(name)] = b.args.as_slice()
        {
            renames.insert(old.clone(), name.clone());
            removed.insert(old.clone());
        } else {
            let name = if b.op == "sub_exact" && i == 1 && node.results.len() == 2 {
                "net".to_owned()
            } else if node.results.len() == 1 {
                "result".to_owned()
            } else {
                format!("out_{i}")
            };
            renames.insert(old.clone(), fresh(node, &name));
        }
    }
    node.bindings.retain(|b| !removed.contains(&b.id));
    for b in &mut node.bindings {
        if let Some(s) = renames.get(&b.id) {
            b.id = s.clone();
        }
    }
    for (i, o) in node.results.iter_mut().enumerate() {
        if let Some(s) = renames.get(&o.r#ref) {
            *o = Output::new(s);
            if let Some(port) = node.outputs.get_mut(i) {
                port.id = s.clone();
            }
        }
    }
    for e in loc.iter_mut().filter(|e| e.node == node.id) {
        if let Some(s) = renames.get(&e.binding) {
            e.binding = s.clone();
        }
    }
}

pub fn project(raw: &mut Lifted, target: Option<&Schema>) -> Projection {
    let mut p = Projection {
        schema: raw.schema.clone(),
        expressions: std::mem::take(&mut raw.expressions),
        choices: vec![],
        groups: vec![],
    };
    for n in &mut p.schema.nodes {
        simplify_outputs(n, &mut p.expressions);
        let expected = target.and_then(|t| t.nodes.iter().find(|x| x.symbol() == n.symbol()));
        project_caps(
            n,
            &mut p.expressions,
            &mut p.choices,
            &mut p.groups,
            expected,
        );
    }
    p
}
