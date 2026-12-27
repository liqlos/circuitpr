use super::*;

// Recover an input-only output guard. Consuming each binding once prevents
// exponential expansion of shared subexpressions in a printed predicate.
fn output_guard(schema: &Schema, vars: &[(String, Ty)]) -> Option<Expr> {
    fn expand(
        e: &Expr,
        n: &circuit_model::Node,
        vars: &[(String, Ty)],
        bindings: &mut HashMap<&str, &circuit_model::Binding>,
    ) -> Option<Expr> {
        grow_stack(|| match e {
            Expr::Ref(id) => {
                if let Some(i) = n.inputs.iter().position(|p| &p.id == id) {
                    return Some(Expr::var(&vars.get(i)?.0));
                }
                let b = bindings.remove(id.as_str())?;
                expand(&b.expr(), n, vars, bindings)
            }
            Expr::Val(_) => Some(e.clone()),
            Expr::Op { op, args } if !op.starts_with("call:") => Some(Expr::op(
                op,
                args.iter()
                    .map(|a| expand(a, n, vars, bindings))
                    .collect::<Option<Vec<_>>>()?,
            )),
            _ => None,
        })
    }
    let n = schema.entry_node()?;
    let mut bindings = n
        .bindings
        .iter()
        .map(|b| (b.id.as_str(), b))
        .collect::<HashMap<_, _>>();
    let mut common = None;
    for r in &n.results {
        let mut b = *bindings.get(r.r#ref.as_str())?;
        while let ("identity", [Expr::Ref(next)]) = (b.op.as_str(), b.args.as_slice()) {
            b = *bindings.get(next.as_str())?;
        }
        if b.op != "if" || common.is_some_and(|prev| b.args.first() != Some(prev)) {
            return None;
        }
        common = b.args.first();
    }
    expand(common?, n, vars, &mut bindings)
}

// Widening before a comparison and saturating at the input's width can
// differ only at the boundary. Try that alternative on a composite guard.
// This is a hypothesis. The solver must certify the full result and panic.
fn clipped_guard(e: &Expr, vars: &[(String, Ty)]) -> Option<Expr> {
    let Expr::Op { op, args } = e else {
        return None;
    };
    if matches!(op.as_str(), "or" | "and" | "not") {
        let mut changed = false;
        let args = args
            .iter()
            .map(|a| {
                if let Some(c) = grow_stack(|| clipped_guard(a, vars)) {
                    changed = true;
                    c
                } else {
                    a.clone()
                }
            })
            .collect::<Vec<_>>();
        return changed.then(|| Expr::op(op, args));
    }
    let (wide, limit) = match (op.as_str(), args.as_slice()) {
        ("gt", [x, y]) | ("lt", [y, x]) => (x, y),
        _ => return None,
    };
    let Expr::Op {
        op: cast,
        args: source,
    } = limit
    else {
        return None;
    };
    let [Expr::Ref(id)] = source.as_slice() else {
        return None;
    };
    let ty = cast.strip_prefix("cast:")?;
    let Ty::Int(false, bits) = Ty::parse(ty).ok()? else {
        return None;
    };
    let (_, narrow) = vars.iter().find(|(name, _)| name == id)?;
    if !matches!(narrow,Ty::Int(false,n) if *n<bits) {
        return None;
    }
    let max = Expr::Val(Value::integer(ty, narrow.bounds()?.1)?);
    Some(Expr::op(
        "gt",
        [Expr::op("min", [wide.clone(), max]), limit.clone()],
    ))
}

// Every positive example narrows the set of order tests that can still
// describe all differences. A mixed cell means this vocabulary is too coarse.
pub(super) fn explain(
    session: &mut Session<'_>,
    diff: &str,
    initial: &BTreeMap<String, Value>,
    left: &Schema,
    right: &Schema,
    translation: &mut Translation<'_>,
) -> Option<Condition> {
    let vars = session.vars.clone();
    if vars.is_empty() {
        return None;
    }
    let env: HashMap<_, _> = vars
        .iter()
        .enumerate()
        .map(|(i, (name, ty))| (name.clone(), atom(ty.clone(), var(i))))
        .collect();
    if vars.len() > 1 {
        let a = output_guard(left, &vars);
        let b = output_guard(right, &vars);
        let alternatives = a.iter().chain(&b).filter_map(|test| {
            let other = clipped_guard(test, &vars)?;
            Some(Expr::op("ne", [test.clone(), other]))
        });
        let branch = a
            .as_ref()
            .zip(b.as_ref())
            .filter(|(x, y)| x != y)
            .map(|(x, y)| Expr::op("ne", [x.clone(), y.clone()]));
        let guards = branch.into_iter().chain(alternatives).collect::<Vec<_>>();
        for candidate in session.options.candidates.iter().chain(&guards) {
            // Calls in a candidate resolve against their own version. The
            // caller may mask a change, change its arguments, or panic first.
            translation.calls.clear();
            let Ok(a) = eval_expr(candidate, &env, left, translation) else {
                continue;
            };
            translation.calls.clear();
            let Ok(b) = eval_expr(candidate, &env, right, translation) else {
                continue;
            };
            if a.ty != Ty::Bool || b.ty != Ty::Bool {
                continue;
            }
            let check = format!(
                "(or (not {}) (not {}) (xor {} {}) (xor {diff} {}))",
                a.ok, b.ok, a.text, b.text, a.text
            );
            session.definitions = translation.definitions.clone();
            match session.query(&check) {
                Answer::Unsat => return Some(condition(session, &check, candidate.clone())),
                Answer::Sat(_) => {}
                Answer::Unknown(_) => return None,
            }
        }
    }
    let mut pairs = Vec::new();
    for (i, (name, ty)) in vars.iter().enumerate() {
        translation.tick().ok()?;
        if ty == &Ty::Bool {
            pairs.push((name.clone(), None, 0u8));
        } else {
            for (other, t) in &vars[i + 1..] {
                translation.tick().ok()?;
                if t == ty {
                    pairs.push((name.clone(), Some(other.clone()), 0));
                }
            }
        }
    }
    if pairs.is_empty() {
        return None;
    }
    let mut certify = |predicate: Expr| {
        let t = eval_expr(&predicate, &env, left, translation).ok()?;
        session.definitions = translation.definitions.clone();
        let check = format!("(or (not {}) (xor {diff} {}))", t.ok, t.text);
        match session.query(&check) {
            Answer::Unsat => Some(Ok(condition(session, &check, predicate))),
            Answer::Unknown(_) => None,
            Answer::Sat(w) => Some(Err(w)),
        }
    };
    let mut example = initial.clone();
    // Each iteration adds at least one observed ordering to a finite mask.
    // Stop when the vocabulary no longer distinguishes the new witness.
    loop {
        let previous = pairs.clone();
        let mut parts = Vec::new();
        for (name, other, mask) in &mut pairs {
            let a = example.get(name)?;
            let x = Expr::var(name.as_str());
            let Some(b) = other else {
                let Value::Bool(value) = a else { return None };
                *mask |= if *value { 1 } else { 2 };
                match *mask {
                    1 => parts.push(x),
                    2 => parts.push(Expr::op("not", [x])),
                    _ => {}
                }
                continue;
            };
            *mask |= match a.as_int()?.cmp(&example.get(b)?.as_int()?) {
                std::cmp::Ordering::Less => 1,
                std::cmp::Ordering::Equal => 2,
                std::cmp::Ordering::Greater => 4,
            };
            let op = match *mask {
                1 => "lt",
                2 => "eq",
                3 => "le",
                4 => "gt",
                5 => "ne",
                6 => "ge",
                _ => continue,
            };
            parts.push(Expr::op(op, [x, Expr::var(b.as_str())]));
        }
        if previous == pairs {
            break;
        }
        let Some(predicate) = parts.into_iter().reduce(|a, b| Expr::op("and", [a, b])) else {
            break;
        };
        match certify(predicate)? {
            Ok(condition) => return Some(condition),
            Err(witness) => example = witness,
        }
    }
    // A shifted diagonal needs one singleton box per pair. The initial
    // witness determines its only possible modular offset. Check both
    // directions of the proposed equality over the full input domain.
    for (x, other, _) in pairs {
        let Some(y) = other else { continue };
        let a = initial.get(&x)?;
        let b = initial.get(&y)?;
        let (lo, hi) = env.get(&x)?.ty.bounds()?;
        let shift = (a.as_int()? - b.as_int()? - lo).rem_euclid(hi - lo + 1) + lo;
        if shift == 0 {
            continue;
        }
        let constant = Expr::Val(Value::integer(&a.ty(), shift)?);
        let shifted = Expr::op("add_wrapping", [Expr::var(y), constant]);
        let predicate = Expr::op("eq", [Expr::var(x), shifted]);
        if let Ok(condition) = certify(predicate)? {
            return Some(condition);
        }
    }
    None
}

fn condition(session: &Session<'_>, check: &str, predicate: Expr) -> Condition {
    let mut smt = session.script(check);
    if let Some(i) = smt.find("(get-value") {
        smt.truncate(i);
    }
    Condition { predicate, smt }
}

/// Each proposed cut sees only the inputs and earlier shared variables.
/// Prove equality of each definition *before* replacing it, and of the final
/// outputs, for all assignments to those variables. Induction in binding order
/// then gives equality for the original programs. A model may be spurious.
pub(super) fn cutpoints(
    session: &mut Session<'_>,
    left: &Schema,
    right: &Schema,
) -> Option<String> {
    let count = |n: &circuit_model::Node| {
        n.bindings
            .iter()
            .filter(|b| b.id.starts_with(circuit_model::CUT_PREFIX))
            .count()
    };
    let n = count(left.entry_node()?);
    if n == 0 || n != count(right.entry_node()?) {
        return None;
    }
    let now = Instant::now();
    let deadline = now + session.deadline.saturating_duration_since(now) / 2;
    let mut t = Translation::new(session.options, deadline);
    let mut encode = |schema: &Schema| {
        let args = session
            .vars
            .iter()
            .enumerate()
            .map(|(i, (_, ty))| atom(ty.clone(), var(i)))
            .collect();
        let mut cuts = Vec::new();
        t.calls.clear();
        let value =
            grow_stack(|| eval_node_inner(schema, &schema.entry, args, &mut t, Some(&mut cuts)))
                .ok()?;
        Some((cuts, value))
    };
    let (a, l) = encode(left)?;
    let (b, r) = encode(right)?;
    let mut vars = session.vars.clone();
    let mut equal = vec![l.ok.clone(), r.ok.clone(), same(&l, &r).ok()?];
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        equal.push(same(x, y).ok()?);
        vars.push((format!("cut_{i}"), x.ty.clone()));
    }
    let check = neg(&conj(equal));
    let mut proof = Session::new(session.options, deadline, vars, t.definitions);
    proof.queries = session.queries;
    let answer = proof.query(&check);
    session.queries = proof.queries;
    matches!(answer, Answer::Unsat).then(|| proof.script(&check))
}
