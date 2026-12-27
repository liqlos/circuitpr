use super::{Edge, Outcome, Protocol};
use anyhow::{Context, Result, bail};
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};
use syn::{Expr, Item, Pat};

/// Compile a deterministic, fully observable protocol into standalone Rust.
/// The caller owns the state and must pass the returned state to the next step.
/// Internal transitions and nondeterminism require a different execution policy.
pub fn compile_rust(protocol: &Protocol) -> Result<String> {
    protocol.validate()?;
    let mut transitions = BTreeMap::new();
    for e in &protocol.edges {
        if protocol.terminal.contains(&e.from) {
            bail!("terminal state has outgoing transitions");
        }
        let Some(event) = &e.event else {
            bail!("internal transitions cannot be compiled as a step");
        };
        if transitions
            .insert((e.from.clone(), event.clone()), e.to.clone())
            .is_some()
        {
            bail!("multiple transitions for the same state and event");
        }
    }
    let mut source = String::from(
        "pub fn step(state: &::core::primitive::str, event: &::core::primitive::str) -> ::core::option::Option<&'static ::core::primitive::str> {\n    match (state, event) {\n",
    );
    for ((from, event), to) in transitions {
        source.push_str(&format!(
            "        ({from:?}, {event:?}) => ::core::option::Option::Some({to:?}),\n"
        ));
    }
    source.push_str("        _ => ::core::option::Option::None,\n    }\n}\n");
    Ok(source)
}

fn literal(p: &Pat) -> Result<String> {
    match p {
        Pat::Lit(l) => match &l.lit {
            syn::Lit::Str(s) => Ok(s.value()),
            _ => bail!("expected string literal"),
        },
        _ => bail!("expected string literal pattern"),
    }
}

/// Parse only the canonical generated step function. All other Rust is rejected.
/// The initial state and terminal set are supplied by the surrounding model.
/// No source is compiled or executed.
pub fn extract_rust(source: &str, initial: &str, terminal: &BTreeSet<String>) -> Result<Protocol> {
    let mut file = syn::parse_file(source).context("invalid Rust syntax")?;
    if file.items.len() != 1 {
        bail!("expected one function");
    }
    let Item::Fn(f) = &mut file.items[0] else {
        bail!("expected function");
    };
    // Formatting may add a trailing comma to the parameter list.
    if f.sig.inputs.trailing_punct() {
        f.sig.inputs.pop_punct();
    }
    if f.block.stmts.len() != 1 {
        bail!("expected one match expression");
    }
    let syn::Stmt::Expr(Expr::Match(m), None) = &f.block.stmts[0] else {
        bail!("expected match");
    };
    let mut states = BTreeSet::from([initial.to_string()]);
    states.extend(terminal.iter().cloned());
    let mut edges = Vec::new();
    for arm in &m.arms {
        if matches!(arm.pat, Pat::Wild(_)) {
            continue;
        }
        let Pat::Tuple(tuple) = &arm.pat else {
            bail!("expected state/event tuple");
        };
        if tuple.elems.len() != 2 {
            bail!("expected two patterns");
        }
        let from = literal(&tuple.elems[0])?;
        let event = literal(&tuple.elems[1])?;
        let Expr::Call(call) = arm.body.as_ref() else {
            bail!("expected Some literal");
        };
        if call.args.len() != 1 {
            bail!("expected one argument");
        }
        let Expr::Lit(lit) = &call.args[0] else {
            bail!("expected string literal");
        };
        let syn::Lit::Str(to) = &lit.lit else {
            bail!("expected string literal");
        };
        let to = to.value();
        states.insert(from.clone());
        states.insert(to.clone());
        edges.push(Edge {
            from,
            to,
            event: Some(event),
        });
    }
    let protocol = Protocol {
        initial: initial.into(),
        states,
        edges,
        terminal: terminal.clone(),
    };
    // Full token comparison also checks signature, guards, attributes, wildcard,
    // function calls, and any unexpected executable code.
    let canonical = syn::parse_file(&compile_rust(&protocol)?)?;
    if canonical.into_token_stream().to_string() != file.into_token_stream().to_string() {
        bail!("unsupported Rust outside canonical step syntax");
    }
    Ok(protocol)
}

/// Compare exact returned states for every state/event pair of the canonical
/// deterministic step function. The witness identifies a function input pair,
/// which need not be reachable from the initial state. Unmatched inputs return
/// None. Unsupported source or model features are OPEN.
///
/// This assumes the standard Rust meaning of `::core` and a standalone module
/// compiled without enclosing conditional compilation or source transformation.
/// Initial and terminal metadata are model inputs, not runtime properties of
/// the step function. Callers, transport effects and scheduling need separate
/// checks. No code from the source is executed.
pub fn check_rust(source: &str, model: &Protocol, limit: usize) -> Result<Outcome> {
    check_table(source, model, |explored| explored >= limit)
}

pub fn check_rust_for(
    source: &str,
    model: &Protocol,
    budget: std::time::Duration,
) -> Result<Outcome> {
    let started = std::time::Instant::now();
    check_table(source, model, |_| started.elapsed() >= budget)
}

fn check_table(
    source: &str,
    model: &Protocol,
    exhausted: impl Fn(usize) -> bool,
) -> Result<Outcome> {
    let open = |explored| Outcome::Open {
        explored,
        reason: "transition budget exhausted".into(),
    };
    if exhausted(0) {
        return Ok(open(0));
    }
    model.validate()?;
    let extracted = match extract_rust(source, &model.initial, &model.terminal) {
        Ok(p) => p,
        Err(e) => {
            return Ok(Outcome::Open {
                explored: 0,
                reason: format!("unsupported Rust: {e:#}"),
            });
        }
    };
    // State names are values returned to the caller. Compare the complete
    // transition table, including unreachable inputs, rather than hiding them
    // behind equivalence of future event prefixes.
    fn table(p: &Protocol) -> Result<BTreeMap<(String, String), String>> {
        let mut result = BTreeMap::new();
        for edge in &p.edges {
            if p.terminal.contains(&edge.from) {
                bail!("terminal state has outgoing transitions");
            }
            let Some(event) = &edge.event else {
                bail!("internal transition");
            };
            if result
                .insert((edge.from.clone(), event.clone()), edge.to.clone())
                .is_some()
            {
                bail!("nondeterministic transition");
            }
        }
        Ok(result)
    }
    let expected = match table(model) {
        Ok(table) => table,
        Err(e) => {
            return Ok(Outcome::Open {
                explored: 0,
                reason: format!("unsupported model: {e}"),
            });
        }
    };
    let actual = table(&extracted)?;
    let keys: BTreeSet<_> = expected.keys().chain(actual.keys()).cloned().collect();
    for (index, key) in keys.iter().enumerate() {
        if exhausted(index) {
            return Ok(open(index));
        }
        if expected.get(key) != actual.get(key) {
            return Ok(Outcome::Refuted {
                explored: index + 1,
                trace: vec![format!("state:{}", key.0), format!("event:{}", key.1)],
                reason: format!(
                    "returned state differs: model {:?}, Rust {:?}",
                    expected.get(key),
                    actual.get(key)
                ),
            });
        }
    }
    Ok(Outcome::Proved {
        explored: keys.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::from_edges;
    #[test]
    fn generated_roundtrip_and_mutation() {
        let model = from_edges(
            "pending",
            &[
                ("pending", Some("send:key=stable"), "sent"),
                ("sent", Some("ack"), "done"),
            ],
            &["done"],
        );
        let source = compile_rust(&model).unwrap();
        assert!(matches!(
            check_rust(&source, &model, 100).unwrap(),
            Outcome::Proved { .. }
        ));
        let changed = source.replace("send:key=stable", "send:key=attempt");
        assert!(matches!(
            check_rust(&changed, &model, 100).unwrap(),
            Outcome::Refuted { .. }
        ));
        let arbitrary = source.replace(
            "match (state, event)",
            "{ println!(\"side effect\"); } match (state, event)",
        );
        assert!(matches!(
            check_rust(&arbitrary, &model, 100).unwrap(),
            Outcome::Open { .. }
        ));
    }
}

#[cfg(test)]
mod soundness_tests {
    use super::*;
    use crate::from_edges;

    fn model() -> Protocol {
        from_edges(
            "a",
            &[("a", Some("go"), "b"), ("b", Some("ack"), "c")],
            &["c"],
        )
    }

    #[test]
    fn reject_noncanonical_executable_context() {
        let p = model();
        let s = compile_rust(&p).unwrap();
        let mutations = [
            s.replace("state: &", "_state: &"),
            s.replace("match (state, event)", "match (event, state)"),
            s.replace("match (state, event)", "match (state, event) /* comment */"),
            s.replace("::core::option::Option::Some(\"b\")", "Some(\"b\")"),
            s.replace("::core::option::Option::None", "None"),
            s.replace("(\"a\", \"go\") =>", "(\"a\", \"go\") if true =>"),
            format!("#[cfg(any())]\\n{s}").replace("\\n", "\n"),
            format!("#![cfg(any())]\\n{s}").replace("\\n", "\n"),
            format!("{s} fn step() {{}}"),
            s.replace(
                "match (state, event)",
                "{ let state = \"a\"; match (state, event)",
            ),
        ];
        for (i, source) in mutations.iter().enumerate() {
            if i == 2 {
                // Comments have no executable meaning.
                assert!(matches!(
                    check_rust(source, &p, 100).unwrap(),
                    Outcome::Proved { .. }
                ));
            } else {
                assert!(
                    matches!(check_rust(source, &p, 100).unwrap(), Outcome::Open { .. }),
                    "mutation {i}"
                );
            }
        }
    }

    #[test]
    fn returned_state_is_observed_even_if_future_traces_match() {
        let p = model();
        let s = compile_rust(&p).unwrap();
        let changed = s.replace("Option::Some(\"c\")", "Option::Some(\"different\")");
        assert!(matches!(
            check_rust(&changed, &p, 100).unwrap(),
            Outcome::Refuted { .. }
        ));
        assert!(matches!(
            check_rust(&s, &p, 0).unwrap(),
            Outcome::Open { .. }
        ));
    }

    #[test]
    fn terminal_has_no_step() {
        let p = from_edges(
            "a",
            &[("a", Some("go"), "done"), ("done", Some("again"), "a")],
            &["done"],
        );
        assert!(compile_rust(&p).is_err());
        let s = compile_rust(&model()).unwrap();
        assert!(matches!(
            check_rust(&s, &p, 100).unwrap(),
            Outcome::Open { .. }
        ));
    }

    #[test]
    fn reject_nondeterminism_and_internal_edges() {
        let p = from_edges(
            "a",
            &[("a", Some("go"), "b"), ("a", Some("go"), "c")],
            &["b", "c"],
        );
        assert!(compile_rust(&p).is_err());
        let s = compile_rust(&model()).unwrap();
        assert!(matches!(
            check_rust(&s, &p, 100).unwrap(),
            Outcome::Open { .. }
        ));
        let p = from_edges("a", &[("a", None, "b")], &["b"]);
        assert!(compile_rust(&p).is_err());
        assert!(matches!(
            check_rust(&s, &p, 100).unwrap(),
            Outcome::Open { .. }
        ));
    }
}
