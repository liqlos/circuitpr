//! Finite labelled transition systems. Labels are observable events; absent labels
//! are internal steps. Guarantees apply to the supplied model only.
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

/// A transition can have an internal (None) or observable event.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub event: Option<String>,
}

/// States are declared explicitly. Terminal states need no outgoing edges.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Protocol {
    pub initial: String,
    pub states: BTreeSet<String>,
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub terminal: BTreeSet<String>,
}

/// Result of a finite-state check. A limit never produces a proof.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Proved {
        explored: usize,
    },
    Refuted {
        explored: usize,
        trace: Vec<String>,
        reason: String,
    },
    Open {
        explored: usize,
        reason: String,
    },
}

impl Protocol {
    /// Reject malformed models before analysis.
    pub fn validate(&self) -> Result<()> {
        if !self.states.contains(&self.initial) {
            bail!("unknown initial state");
        }
        if !self.terminal.is_subset(&self.states) {
            bail!("unknown terminal state");
        }
        for edge in &self.edges {
            if !self.states.contains(&edge.from) || !self.states.contains(&edge.to) {
                bail!("unknown transition endpoint: {} -> {}", edge.from, edge.to);
            }
        }
        Ok(())
    }

    fn closure(&self, seeds: BTreeSet<String>) -> BTreeSet<String> {
        let mut seen = seeds;
        let mut todo: Vec<_> = seen.iter().cloned().collect();
        while let Some(q) = todo.pop() {
            for e in self
                .edges
                .iter()
                .filter(|e| e.from == q && e.event.is_none())
            {
                if seen.insert(e.to.clone()) {
                    todo.push(e.to.clone());
                }
            }
        }
        seen
    }
    fn advance(&self, states: &BTreeSet<String>, event: &str) -> BTreeSet<String> {
        self.closure(
            self.edges
                .iter()
                .filter(|e| states.contains(&e.from) && e.event.as_deref() == Some(event))
                .map(|e| e.to.clone())
                .collect(),
        )
    }
    /// Replay an observable prefix, returning all possible current states.
    pub fn replay(&self, events: &[String]) -> Result<BTreeSet<String>> {
        self.validate()?;
        let mut states = self.closure(BTreeSet::from([self.initial.clone()]));
        for event in events {
            states = self.advance(&states, event);
        }
        Ok(states)
    }
}

/// Check inclusion of finite observable prefixes in a possibly nondeterministic
/// specification. Internal transitions are closed on both sides. Does not prove
/// termination, fairness, or inclusion of infinite traces.
pub fn inclusion(
    implementation: &Protocol,
    specification: &Protocol,
    limit: usize,
) -> Result<Outcome> {
    implementation.validate()?;
    specification.validate()?;
    let initial = (
        implementation.closure(BTreeSet::from([implementation.initial.clone()])),
        specification.closure(BTreeSet::from([specification.initial.clone()])),
    );
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::from([(initial, Vec::<String>::new())]);
    while let Some(((a, b), trace)) = queue.pop_front() {
        if !seen.insert((a.clone(), b.clone())) {
            continue;
        }
        if seen.len() > limit {
            return Ok(Outcome::Open {
                explored: limit,
                reason: "state budget exhausted".into(),
            });
        }
        if b.is_empty() {
            return Ok(Outcome::Refuted {
                explored: seen.len(),
                trace,
                reason: "observable prefix forbidden by specification".into(),
            });
        }
        let events: BTreeSet<_> = implementation
            .edges
            .iter()
            .filter(|e| a.contains(&e.from))
            .filter_map(|e| e.event.clone())
            .collect();
        for event in events {
            let next_a = implementation.advance(&a, &event);
            let next_b = specification.advance(&b, &event);
            let mut path = trace.clone();
            path.push(event);
            queue.push_back(((next_a, next_b), path));
        }
    }
    Ok(Outcome::Proved {
        explored: seen.len(),
    })
}

/// Check whether a forbidden state is reachable. Internal transitions are
/// represented in the witness by their state endpoints.
pub fn safety(protocol: &Protocol, forbidden: &BTreeSet<String>, limit: usize) -> Result<Outcome> {
    protocol.validate()?;
    if !forbidden.is_subset(&protocol.states) {
        bail!("unknown forbidden state");
    }
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::from([(protocol.initial.clone(), Vec::<String>::new())]);
    while let Some((state, trace)) = queue.pop_front() {
        if !seen.insert(state.clone()) {
            continue;
        }
        if seen.len() > limit {
            return Ok(Outcome::Open {
                explored: limit,
                reason: "state budget exhausted".into(),
            });
        }
        if forbidden.contains(&state) {
            return Ok(Outcome::Refuted {
                explored: seen.len(),
                trace,
                reason: format!("forbidden state {state}"),
            });
        }
        for edge in protocol.edges.iter().filter(|e| e.from == state) {
            let mut path = trace.clone();
            path.push(
                edge.event
                    .clone()
                    .unwrap_or_else(|| format!("{} -> {}", edge.from, edge.to)),
            );
            queue.push_back((edge.to.clone(), path));
        }
    }
    Ok(Outcome::Proved {
        explored: seen.len(),
    })
}

/// Find reachable deadlocks outside declared terminal states.
pub fn deadlock_free(protocol: &Protocol, limit: usize) -> Result<Outcome> {
    protocol.validate()?;
    let sources: BTreeSet<_> = protocol.edges.iter().map(|e| e.from.clone()).collect();
    let forbidden = protocol
        .states
        .difference(&sources)
        .filter(|s| !protocol.terminal.contains(*s))
        .cloned()
        .collect();
    safety(protocol, &forbidden, limit)
}

/// Build a finite protocol from an adjacency list, useful for adapters.
pub fn from_edges(
    initial: &str,
    edges: &[(&str, Option<&str>, &str)],
    terminal: &[&str],
) -> Protocol {
    let mut states = BTreeSet::from([initial.to_string()]);
    let edges = edges
        .iter()
        .map(|(a, e, b)| {
            states.insert(a.to_string());
            states.insert(b.to_string());
            Edge {
                from: a.to_string(),
                event: e.map(str::to_string),
                to: b.to_string(),
            }
        })
        .collect();
    let terminal = terminal.iter().map(|s| s.to_string()).collect();
    Protocol {
        initial: initial.into(),
        states,
        edges,
        terminal,
    }
}

/// Bounded two-worker payment model. A send is observable separately from a debit.
/// Workers read a completion flag, send if it was clear, and finally mark done.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PaymentOptions {
    pub shared_key: bool,
    /// Whether the provider forgets the key between sends.
    pub expire_between_sends: bool,
    /// Whether a response can be lost after the debit.
    pub lose_response: bool,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
struct PaymentState {
    pc: [u8; 2],
    done: bool,
    keys: u8,
    sends: u8,
    debits: u8,
    lost: bool,
    expired: bool,
}
impl PaymentState {
    fn name(self) -> String {
        format!(
            "pc={},{} done={} keys={} sends={} debits={} lost={} expired={}",
            self.pc[0],
            self.pc[1],
            self.done,
            self.keys,
            self.sends,
            self.debits,
            self.lost,
            self.expired
        )
    }
}
/// Enumerate all interleavings of the finite model, including optional loss and
/// key expiry. A state name encodes counters so safety can be queried explicitly.
/// The returned terminal states have both workers finished.
pub fn payment(options: PaymentOptions) -> Protocol {
    let initial = PaymentState {
        pc: [0, 0],
        done: false,
        keys: 0,
        sends: 0,
        debits: 0,
        lost: false,
        expired: false,
    };
    let mut seen = std::collections::BTreeSet::from([initial]);
    let mut todo = VecDeque::from([initial]);
    let mut edges = Vec::new();
    let mut terminal = BTreeSet::new();
    while let Some(s) = todo.pop_front() {
        if s.pc == [3, 3] {
            terminal.insert(s.name());
            continue;
        }
        let mut add = |n: PaymentState, event: String| {
            edges.push(Edge {
                from: s.name(),
                to: n.name(),
                event: Some(event),
            });
            if seen.insert(n) {
                todo.push_back(n);
            }
        };
        for w in 0..2 {
            let mut n = s;
            match s.pc[w] {
                0 => {
                    n.pc[w] = if s.done { 3 } else { 1 };
                    add(n, format!("read:{w}:{}", s.done));
                }
                1 => {
                    let key = if options.shared_key { 0 } else { w };
                    let fresh = s.keys & (1 << key) == 0;
                    n.keys |= 1 << key;
                    n.sends += 1;
                    if fresh {
                        n.debits += 1;
                    }
                    n.pc[w] = 2;
                    add(
                        n,
                        format!(
                            "send:{w}:key={key}:{}",
                            if fresh { "debit" } else { "deduplicated" }
                        ),
                    );
                    if options.lose_response && !s.lost {
                        let mut retry = n;
                        retry.lost = true;
                        retry.pc[w] = 1;
                        // One retry only, as recorded by lost.
                        add(
                            retry,
                            format!(
                                "send:{w}:key={key}:{}:response_lost",
                                if fresh { "debit" } else { "deduplicated" }
                            ),
                        );
                    }
                }
                2 => {
                    n.pc[w] = 3;
                    n.done = true;
                    add(n, format!("complete:{w}"));
                }
                _ => {}
            }
        }
        if options.expire_between_sends && s.keys != 0 && !s.expired {
            let mut n = s;
            n.keys = 0;
            n.expired = true;
            add(n, "provider:key_expired".into());
        }
    }
    Protocol {
        initial: initial.name(),
        states: seen.into_iter().map(PaymentState::name).collect(),
        edges,
        terminal,
    }
}
/// Check the maximum number of physical sends and provider debits in a payment
/// model. This checks explicit counters in generated states.
pub fn payment_bound(
    protocol: &Protocol,
    max_sends: u8,
    max_debits: u8,
    limit: usize,
) -> Result<Outcome> {
    let forbidden = protocol
        .states
        .iter()
        .filter(|s| {
            let value = |key: &str| {
                s.split_whitespace()
                    .find_map(|p| p.strip_prefix(key))
                    .and_then(|v| v.parse::<u8>().ok())
            };
            value("sends=").is_some_and(|v| v > max_sends)
                || value("debits=").is_some_and(|v| v > max_debits)
        })
        .cloned()
        .collect();
    safety(protocol, &forbidden, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn opts(shared_key: bool, expire_between_sends: bool, lose_response: bool) -> PaymentOptions {
        PaymentOptions {
            shared_key,
            expire_between_sends,
            lose_response,
        }
    }
    #[test]
    fn inclusion_handles_nondeterminism_and_silent_steps() {
        let a = from_edges("a", &[("a", None, "b"), ("b", Some("send"), "c")], &["c"]);
        let b = from_edges(
            "x",
            &[("x", Some("send"), "y"), ("x", Some("send"), "z")],
            &["y", "z"],
        );
        assert!(matches!(
            inclusion(&a, &b, 20).unwrap(),
            Outcome::Proved { .. }
        ));
        assert!(a.replay(&["send".into()]).unwrap().contains("c"));
        assert!(a.replay(&["debit".into()]).unwrap().is_empty());
        assert!(matches!(
            inclusion(&a, &b, 0).unwrap(),
            Outcome::Open { .. }
        ));
        let bad = from_edges("x", &[("x", Some("debit"), "y")], &["y"]);
        assert!(
            matches!(inclusion(&a,&bad,20).unwrap(),Outcome::Refuted{trace,..} if trace==["send"])
        );
    }
    #[test]
    fn concurrent_payment_and_expiry() {
        let shared = payment(opts(true, false, false));
        assert!(matches!(
            payment_bound(&shared, 2, 1, 10000).unwrap(),
            Outcome::Proved { .. }
        ));
        assert!(matches!(
            payment_bound(&shared, 1, 1, 10000).unwrap(),
            Outcome::Refuted { .. }
        ));
        assert!(matches!(
            payment_bound(&payment(opts(false, false, false)), 2, 1, 10000).unwrap(),
            Outcome::Refuted { .. }
        ));
        assert!(matches!(
            payment_bound(&payment(opts(true, true, false)), 2, 1, 10000).unwrap(),
            Outcome::Refuted { .. }
        ));
        assert!(matches!(
            payment_bound(&payment(opts(true, false, true)), 3, 1, 10000).unwrap(),
            Outcome::Proved { .. }
        ));
        assert!(matches!(
            deadlock_free(&shared, 10000).unwrap(),
            Outcome::Proved { .. }
        ));
    }
    #[test]
    fn outbox_crash_requires_durable_record() {
        let unsafe_model = from_edges(
            "committed",
            &[
                ("committed", Some("crash"), "lost"),
                ("committed", Some("publish"), "done"),
            ],
            &["done"],
        );
        let durable = from_edges(
            "committed",
            &[
                ("committed", Some("crash"), "pending"),
                ("pending", Some("publish"), "done"),
                ("committed", Some("publish"), "done"),
            ],
            &["done"],
        );
        assert!(matches!(
            deadlock_free(&unsafe_model, 100).unwrap(),
            Outcome::Refuted { .. }
        ));
        assert!(matches!(
            deadlock_free(&durable, 100).unwrap(),
            Outcome::Proved { .. }
        ));
    }
    #[test]
    fn malformed_rejected() {
        let p = from_edges("a", &[("a", Some("x"), "b")], &["b"]);
        let mut bad = p.clone();
        bad.states.remove("b");
        assert!(bad.validate().is_err());
    }
}

/// Check universal eventual termination under arbitrary scheduling. A reachable
/// nonterminal cycle refutes this property even if an exit exists. No fairness
/// assumption is made. The witness contains a prefix and one traversal of a cycle.
pub fn eventually_terminal(protocol: &Protocol, limit: usize) -> Result<Outcome> {
    protocol.validate()?;
    // Discover all reachable states before checking cycles.
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::from([(protocol.initial.clone(), Vec::<String>::new())]);
    let mut paths = std::collections::BTreeMap::new();
    while let Some((q, path)) = queue.pop_front() {
        if !seen.insert(q.clone()) {
            continue;
        }
        if seen.len() > limit {
            return Ok(Outcome::Open {
                explored: limit,
                reason: "state budget exhausted".into(),
            });
        }
        paths.insert(q.clone(), path.clone());
        if protocol.terminal.contains(&q) {
            continue;
        }
        let outgoing: Vec<_> = protocol.edges.iter().filter(|e| e.from == q).collect();
        if outgoing.is_empty() {
            return Ok(Outcome::Refuted {
                explored: seen.len(),
                trace: path,
                reason: format!("nonterminal deadlock: {q}"),
            });
        }
        for e in outgoing {
            let mut next = path.clone();
            next.push(
                e.event
                    .clone()
                    .unwrap_or_else(|| format!("{} -> {}", e.from, e.to)),
            );
            queue.push_back((e.to.clone(), next));
        }
    }
    // Iterative DFS avoids recursion on long protocols.
    let mut finished = BTreeSet::new();
    for root in &seen {
        if finished.contains(root) || protocol.terminal.contains(root) {
            continue;
        }
        let mut active = BTreeSet::from([root.clone()]);
        let mut stack = vec![(root.clone(), 0usize)];
        while let Some((q, index)) = stack.last_mut() {
            let outgoing: Vec<_> = protocol.edges.iter().filter(|e| e.from == *q).collect();
            if *index == outgoing.len() {
                let q = q.clone();
                active.remove(&q);
                finished.insert(q);
                stack.pop();
                continue;
            }
            let edge = outgoing[*index];
            *index += 1;
            let next = &edge.to;
            if protocol.terminal.contains(next) || finished.contains(next) {
                continue;
            }
            if active.contains(next) {
                let mut trace = paths.get(next).cloned().unwrap_or_default();
                let start = stack.iter().position(|(q, _)| q == next).unwrap();
                for pair in stack[start..].windows(2) {
                    let e = protocol
                        .edges
                        .iter()
                        .find(|e| e.from == pair[0].0 && e.to == pair[1].0)
                        .unwrap();
                    trace.push(
                        e.event
                            .clone()
                            .unwrap_or_else(|| format!("{} -> {}", e.from, e.to)),
                    );
                }
                trace.push(
                    edge.event
                        .clone()
                        .unwrap_or_else(|| format!("{} -> {}", edge.from, edge.to)),
                );
                return Ok(Outcome::Refuted {
                    explored: seen.len(),
                    trace,
                    reason: format!("nonterminal cycle through {next}"),
                });
            }
            active.insert(next.clone());
            stack.push((next.clone(), 0));
        }
    }
    Ok(Outcome::Proved {
        explored: seen.len(),
    })
}

#[cfg(test)]
mod progress_tests {
    use super::*;
    #[test]
    fn deadlock_freedom_does_not_imply_progress() {
        let p = from_edges(
            "pending",
            &[
                ("pending", Some("retry"), "pending"),
                ("pending", Some("ack"), "done"),
            ],
            &["done"],
        );
        assert!(matches!(
            deadlock_free(&p, 20).unwrap(),
            Outcome::Proved { .. }
        ));
        assert!(
            matches!(eventually_terminal(&p,20).unwrap(),Outcome::Refuted{trace,..} if trace==["retry"])
        );
        let done = from_edges("pending", &[("pending", Some("ack"), "done")], &["done"]);
        assert!(matches!(
            eventually_terminal(&done, 20).unwrap(),
            Outcome::Proved { .. }
        ));
        assert!(matches!(
            eventually_terminal(&done, 0).unwrap(),
            Outcome::Open { .. }
        ));
    }
}

mod rust;
pub use rust::{check_rust, check_rust_for, compile_rust, extract_rust};

/// Check an observed execution prefix against the model. This establishes
/// conformance for this trace only. It does not establish universal conformance.
pub fn check_trace(protocol: &Protocol, events: &[String]) -> Result<Outcome> {
    protocol.validate()?;
    let mut states = protocol.closure(BTreeSet::from([protocol.initial.clone()]));
    for (index, event) in events.iter().enumerate() {
        states = protocol.advance(&states, event);
        if states.is_empty() {
            return Ok(Outcome::Refuted {
                explored: index + 1,
                trace: events[..=index].to_vec(),
                reason: format!("unexpected observed event at index {index}: {event}"),
            });
        }
    }
    Ok(Outcome::Proved {
        explored: events.len(),
    })
}

/// Model a committed payment and its audit delivery. A single crash may occur
/// before publication or before the delivery marker is persisted. A broker
/// accepts every publish; optional consumer deduplication is atomic.
pub fn outbox(durable: bool, deduplicate: bool) -> Protocol {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct State {
        phase: u8,
        pending: bool,
        published: u8,
        applied: u8,
        crashed: bool,
    }
    impl State {
        fn name(self) -> String {
            format!(
                "phase={} pending={} published={} applied={} crashed={}",
                self.phase, self.pending, self.published, self.applied, self.crashed
            )
        }
    }
    let start = State {
        phase: 0,
        pending: false,
        published: 0,
        applied: 0,
        crashed: false,
    };
    let mut seen = BTreeSet::from([start]);
    let mut todo = VecDeque::from([start]);
    let mut edges = Vec::new();
    let mut terminal = BTreeSet::new();
    while let Some(s) = todo.pop_front() {
        if s.phase == 3 {
            terminal.insert(s.name());
            continue;
        }
        let mut add = |n: State, event: &str| {
            edges.push(Edge {
                from: s.name(),
                to: n.name(),
                event: Some(event.into()),
            });
            if seen.insert(n) {
                todo.push_back(n);
            }
        };
        match s.phase {
            0 => add(
                State {
                    phase: 1,
                    pending: durable,
                    ..s
                },
                "commit",
            ),
            1 => {
                if !s.crashed {
                    add(
                        State {
                            phase: if s.pending { 1 } else { 4 },
                            crashed: true,
                            ..s
                        },
                        "crash:before_publish",
                    );
                }
                let applied = if deduplicate && s.published > 0 {
                    s.applied
                } else {
                    s.applied + 1
                };
                add(
                    State {
                        phase: 2,
                        published: s.published + 1,
                        applied,
                        ..s
                    },
                    "publish",
                );
            }
            2 => {
                if !s.crashed {
                    add(
                        State {
                            phase: if s.pending { 1 } else { 4 },
                            crashed: true,
                            ..s
                        },
                        "crash:before_mark",
                    );
                }
                add(
                    State {
                        phase: 3,
                        pending: false,
                        ..s
                    },
                    "mark_delivered",
                );
            }
            _ => {}
        }
    }
    Protocol {
        initial: start.name(),
        states: seen.into_iter().map(State::name).collect(),
        edges,
        terminal,
    }
}

#[cfg(test)]
mod outbox_tests {
    use super::*;
    fn applied_twice(p: &Protocol) -> BTreeSet<String> {
        p.states
            .iter()
            .filter(|s| s.contains("applied=2"))
            .cloned()
            .collect()
    }
    #[test]
    fn durable_outbox_can_duplicate_delivery_and_consumer_dedup_prevents_duplicate_effect() {
        let missing = outbox(false, false);
        assert!(matches!(
            deadlock_free(&missing, 100).unwrap(),
            Outcome::Refuted { .. }
        ));
        let duplicate = outbox(true, false);
        assert!(matches!(
            deadlock_free(&duplicate, 100).unwrap(),
            Outcome::Proved { .. }
        ));
        assert!(
            matches!(safety(&duplicate,&applied_twice(&duplicate),100).unwrap(),Outcome::Refuted{trace,..} if trace.iter().any(|e|e=="crash:before_mark"))
        );
        let safe = outbox(true, true);
        assert!(matches!(
            safety(&safe, &applied_twice(&safe), 100).unwrap(),
            Outcome::Proved { .. }
        ));
        assert!(matches!(
            eventually_terminal(&safe, 100).unwrap(),
            Outcome::Proved { .. }
        ));
    }
}
