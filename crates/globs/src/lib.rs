//! Bounded comparison of normalized gitignore rules. Results describe extracted
//! regex semantics. The native matcher is available for witness replay.
use anyhow::{Context, Result};
use globset::GlobBuilder;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use regex_automata::{
    Anchored, Input, MatchKind,
    dfa::{Automaton, StartKind, dense},
    util::{primitives::StateID, syntax},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    path::Path,
    time::Instant,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rule {
    pub line: usize,
    pub original: String,
    pub actual: String,
    pub regex: String,
    pub directory: bool,
    pub whitelist: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rules {
    pub rules: Vec<Rule>,
    /// Original file, used for native replay.
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Decision {
    pub ignored: bool,
    pub winner: Option<usize>,
    pub ancestor: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Budget {
    pub states: usize,
    pub milliseconds: u64,
    pub max_rules: usize,
    /// Optional process-local working memory budget in bytes.
    #[serde(default)]
    pub memory_bytes: Option<usize>,
}
impl Default for Budget {
    fn default() -> Self {
        Self {
            states: usize::MAX,
            milliseconds: 1500,
            max_rules: usize::MAX,
            memory_bytes: circuit_model::memory::available_memory().map(|n| n / 4),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Witness {
    pub path: String,
    pub bytes: Vec<u8>,
    pub directory: bool,
    pub before: Decision,
    pub after: Decision,
    pub native_confirmed: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Comparison {
    pub status: String,
    pub scope: String,
    pub states: usize,
    pub transitions: usize,
    pub elapsed_ms: u128,
    pub changed_lines: Vec<usize>,
    pub witness: Option<Witness>,
    pub reason: Option<String>,
}
impl Rules {
    pub fn import(source: &str) -> Result<Self> {
        // Ask the upstream parser to validate every line. Preserve its normalization
        // so explanations and regexes use the same spelling as the native matcher.
        let mut rules = Vec::new();
        for (n, raw) in source.lines().enumerate() {
            let line = if raw.ends_with("\\ ") {
                raw
            } else {
                raw.trim_end()
            };
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut s = line;
            let mut whitelist = false;
            let mut absolute = false;
            if s.starts_with("\\!") || s.starts_with("\\#") {
                s = &s[1..];
                absolute = s.starts_with('/');
            } else {
                if s.starts_with('!') {
                    whitelist = true;
                    s = &s[1..];
                }
                if s.starts_with('/') {
                    s = &s[1..];
                    absolute = true;
                }
            }
            let directory = s.ends_with('/');
            if directory {
                s = &s[..s.len() - 1];
                if s.ends_with('\\') {
                    s = &s[..s.len() - 1];
                }
            }
            let mut actual = s.to_owned();
            if !absolute && !s.contains('/') && !actual.starts_with("**/") && actual != "**" {
                actual = format!("**/{actual}");
            }
            if actual.ends_with("/**") {
                actual.push_str("/*");
            }
            let glob = GlobBuilder::new(&actual)
                .literal_separator(true)
                .backslash_escape(true)
                .allow_unclosed_class(true)
                .build()
                .with_context(|| format!("line {}", n + 1))?;
            rules.push(Rule {
                line: n + 1,
                original: line.into(),
                actual,
                regex: glob.regex().into(),
                directory,
                whitelist,
            });
        }
        native(source)?;
        Ok(Self {
            rules,
            source: source.into(),
        })
    }
}
fn native(source: &str) -> Result<Gitignore> {
    let mut b = GitignoreBuilder::new(".");
    for line in source.lines() {
        b.add_line(None, line)?;
    }
    Ok(b.build()?)
}
pub fn replay(source: &str, path: &str, directory: bool, parents: bool) -> Result<Decision> {
    let g = native(source)?;
    replay_with(&g, source, path, directory, parents)
}
fn replay_with(
    g: &Gitignore,
    source: &str,
    path: &str,
    directory: bool,
    parents: bool,
) -> Result<Decision> {
    let path = Path::new(path);
    let mut cursor = Some((path, directory));
    while let Some((p, dir)) = cursor {
        let m = g.matched(p, dir);
        if let Some(rule) = m.inner() {
            let winner = source
                .lines()
                .enumerate()
                .filter(|(_, s)| {
                    let s = if s.ends_with("\\ ") { s } else { s.trim_end() };
                    s == rule.original()
                })
                .map(|(i, _)| i + 1)
                .last();
            let ancestor = if p != path {
                Some(p.to_string_lossy().into_owned())
            } else {
                None
            };
            return Ok(Decision {
                ignored: m.is_ignore(),
                winner,
                ancestor,
            });
        }
        if !parents {
            break;
        }
        cursor = p.parent().map(|p| (p, true));
    }
    Ok(Decision {
        ignored: false,
        winner: None,
        ancestor: None,
    })
}
type Dfa = dense::DFA<Vec<u32>>;
fn machine(pattern: &str, memory: Option<usize>) -> Result<Dfa> {
    Ok(dense::Builder::new()
        .thompson(regex_automata::nfa::thompson::Config::new().nfa_size_limit(memory))
        .configure(
            dense::Config::new()
                .match_kind(MatchKind::All)
                .start_kind(StartKind::Anchored)
                .dfa_size_limit(memory)
                .determinize_size_limit(memory),
        )
        .syntax(syntax::Config::new().utf8(false).dot_matches_new_line(true))
        .build(pattern)?)
}
fn initial(d: &Dfa) -> Result<StateID> {
    Ok(d.start_state_forward(&Input::new(b"").anchored(Anchored::Yes))?)
}
fn matched(d: &Dfa, s: StateID) -> bool {
    d.is_match_state(d.next_eoi_state(s))
}

/// Searches all reachable joint states, merging byte transitions with identical
/// successors. A budget exhaustion or compilation failure leaves the result open.
/// Non-UTF8 witnesses are returned as bytes as well as lossy display text.
pub fn compare(before: &Rules, after: &Rules, budget: &Budget, parents: bool) -> Comparison {
    let start = Instant::now();
    let mut changed_lines = Vec::new();
    let old_lines: HashMap<_, _> = before.rules.iter().map(|r| (r.line, r)).collect();
    let new_lines: HashMap<_, _> = after.rules.iter().map(|r| (r.line, r)).collect();
    let mut visited_lines = std::collections::HashSet::new();
    for r in before.rules.iter().chain(&after.rules) {
        if visited_lines.insert(r.line) && old_lines.get(&r.line) != new_lines.get(&r.line) {
            changed_lines.push(r.line);
        }
    }
    let mut report = Comparison {
        status: "OPEN".into(),
        scope: if parents {
            "regex and ancestors"
        } else {
            "regex direct"
        }
        .into(),
        states: 0,
        transitions: 0,
        elapsed_ms: 0,
        changed_lines,
        witness: None,
        reason: None,
    };
    let result = (|| -> Result<()> {
        if before.rules.len().saturating_add(after.rules.len()) > budget.max_rules {
            anyhow::bail!("rule budget exceeded");
        }
        if before
            .rules
            .iter()
            .map(|r| (&r.regex, r.directory, r.whitelist))
            .eq(after
                .rules
                .iter()
                .map(|r| (&r.regex, r.directory, r.whitelist)))
        {
            report.status = "PROVED".into();
            return Ok(());
        }
        // Equal ordered context can be factored out. Equality of the
        // changed segment's three-way decision (including no match) is
        // sufficient for equality after composing with the common context.
        let signature = |r: &Rule| (r.regex.clone(), r.directory, r.whitelist);
        let prefix = before
            .rules
            .iter()
            .zip(&after.rules)
            .take_while(|(a, b)| signature(a) == signature(b))
            .count();
        let suffix = before.rules[prefix..]
            .iter()
            .rev()
            .zip(after.rules[prefix..].iter().rev())
            .take_while(|(a, b)| signature(a) == signature(b))
            .count();
        if prefix + suffix > 0 {
            let segment = |rules: &Rules| {
                let part = rules.rules[prefix..rules.rules.len() - suffix].to_vec();
                let source = part
                    .iter()
                    .map(|r| r.original.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                Rules {
                    rules: part,
                    source,
                }
            };
            let local_budget = Budget {
                milliseconds: budget.milliseconds / 2,
                ..budget.clone()
            };
            let local = compare(&segment(before), &segment(after), &local_budget, false);
            report.states += local.states;
            report.transitions += local.transitions;
            if local.status == "PROVED" {
                report.status = "PROVED".into();
                report.scope = if parents {
                    "regex and ancestors (ordered context composition)"
                } else {
                    "regex direct (ordered context composition)"
                }
                .into();
                return Ok(());
            }
            // A local difference can be masked by a later rule. Continue
            // with the full ordered context before reporting a witness.
        }
        // Share identical regex machines across both revisions.
        let mut index = HashMap::<String, usize>::new();
        let mut ds: Vec<Dfa> = Vec::new();
        let mut memory = budget.memory_bytes;
        let mut refs = Vec::new();
        for rule in before.rules.iter().chain(&after.rules) {
            if start.elapsed().as_millis() >= u128::from(budget.milliseconds) {
                anyhow::bail!("compilation time budget exceeded");
            }
            let id = if let Some(&id) = index.get(&rule.regex) {
                id
            } else {
                let id = ds.len();
                let dfa = machine(&rule.regex, memory.map(|n| n / 2))?;
                memory = memory.map(|n| n.saturating_sub(dfa.memory_usage()));
                ds.push(dfa);
                index.insert(rule.regex.clone(), id);
                id
            };
            refs.push(id);
        }
        if before
            .rules
            .iter()
            .map(|r| (&r.regex, r.directory, r.whitelist))
            .eq(after
                .rules
                .iter()
                .map(|r| (&r.regex, r.directory, r.whitelist)))
        {
            report.status = "PROVED".into();
            return Ok(());
        }
        let n = before.rules.len();
        let init: Vec<_> = ds.iter().map(initial).collect::<Result<_>>()?;
        // State includes best matching ancestor for each version and current
        // component validity (0 empty, 1 ".", 2 "..", 3 ordinary).
        type Key = (Vec<StateID>, Option<usize>, Option<usize>, u8);
        let first: Key = (init, None, None, 0);
        let mut seen = HashMap::new();
        seen.insert(first.clone(), 0usize);
        let mut nodes = vec![(first, None::<(usize, u8)>)];
        let mut queue = VecDeque::from([0usize]);
        let winner =
            |states: &[StateID], offset: usize, rules: &[Rule], dir: bool| -> Option<usize> {
                rules
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(i, r)| {
                        (!r.directory || dir)
                            && matched(&ds[refs[offset + *i]], states[refs[offset + *i]])
                    })
                    .map(|(i, _)| i)
            };
        while let Some(id) = queue.pop_front() {
            if start.elapsed().as_millis() >= u128::from(budget.milliseconds)
                || nodes.len() > budget.states
            {
                anyhow::bail!("state or time budget exceeded");
            }
            let (key, _) = &nodes[id];
            let (states, pa, pb, component) = key.clone();
            report.states += 1;
            if component == 3 {
                for dir in [false, true] {
                    let a =
                        winner(&states, 0, &before.rules, dir).or(if parents { pa } else { None });
                    let b =
                        winner(&states, n, &after.rules, dir).or(if parents { pb } else { None });
                    let ignored_a = a.is_some_and(|i| !before.rules[i].whitelist);
                    let ignored_b = b.is_some_and(|i| !after.rules[i].whitelist);
                    let outcome_a = a.map(|i| before.rules[i].whitelist);
                    let outcome_b = b.map(|i| after.rules[i].whitelist);
                    if outcome_a != outcome_b {
                        let mut bytes = Vec::new();
                        let mut cur = id;
                        while let Some((prev, b)) = nodes[cur].1 {
                            bytes.push(b);
                            cur = prev;
                        }
                        bytes.reverse();
                        let path = String::from_utf8_lossy(&bytes).into_owned();
                        let decision = |r: &Rules, w: Option<usize>| Decision {
                            ignored: w.is_some_and(|i| !r.rules[i].whitelist),
                            winner: w.map(|i| r.rules[i].line),
                            ancestor: None,
                        };
                        let mut da = decision(before, a);
                        let mut db = decision(after, b);
                        let confirmed = std::str::from_utf8(&bytes).ok().is_some_and(|p| {
                            let ra = replay(&before.source, p, dir, parents);
                            let rb = replay(&after.source, p, dir, parents);
                            if let (Ok(ra), Ok(rb)) = (ra, rb) {
                                let ok = ra.ignored == ignored_a
                                    && rb.ignored == ignored_b
                                    && ra.winner.is_some() == a.is_some()
                                    && rb.winner.is_some() == b.is_some();
                                if ok {
                                    da = ra;
                                    db = rb;
                                }
                                ok
                            } else {
                                false
                            }
                        });
                        report.witness = Some(Witness {
                            path,
                            bytes,
                            directory: dir,
                            before: da,
                            after: db,
                            native_confirmed: confirmed,
                        });
                        report.status = "REFUTED".into();
                        return Ok(());
                    }
                }
            }
            let mut successors = HashMap::<Key, u8>::new();
            let preferred = b"ab/.?0123456789";
            for byte in preferred
                .iter()
                .copied()
                .chain((1..=255u8).filter(|b| !preferred.contains(b)))
            {
                if byte == b'/' && component != 3 {
                    continue;
                }
                let c = if byte == b'/' {
                    0
                } else if byte == b'.' && component < 2 {
                    component + 1
                } else {
                    3
                };
                let a = if parents && byte == b'/' {
                    winner(&states, 0, &before.rules, true).or(pa)
                } else {
                    pa
                };
                let b = if parents && byte == b'/' {
                    winner(&states, n, &after.rules, true).or(pb)
                } else {
                    pb
                };
                let next = (
                    ds.iter()
                        .zip(&states)
                        .map(|(d, s)| d.next_state(*s, byte))
                        .collect(),
                    a,
                    b,
                    c,
                );
                successors.entry(next).or_insert(byte);
            }
            report.transitions += successors.len();
            let mut ordered: Vec<_> = successors.into_iter().collect();
            ordered.sort_by_key(|(_, b)| {
                (
                    preferred.iter().position(|v| v == b).unwrap_or(usize::MAX),
                    *b,
                )
            });
            for (next, byte) in ordered {
                if !seen.contains_key(&next) {
                    if nodes.len() >= budget.states {
                        anyhow::bail!("state budget exceeded");
                    }
                    let key_bytes = ds
                        .len()
                        .saturating_mul(std::mem::size_of::<StateID>())
                        .saturating_mul(2)
                        .saturating_add(
                            2 * std::mem::size_of::<Key>() + std::mem::size_of::<(usize, u8)>(),
                        );
                    if memory.is_some_and(|m| {
                        nodes.len().saturating_add(1).saturating_mul(key_bytes) > m
                    }) {
                        anyhow::bail!("working memory budget exhausted");
                    }
                    let idx = nodes.len();
                    seen.insert(next.clone(), idx);
                    nodes.push((next, Some((id, byte))));
                    queue.push_back(idx);
                }
            }
        }
        report.status = "PROVED".into();
        Ok(())
    })();
    if let Err(e) = result {
        report.reason = Some(format!("{e:#}"));
    }
    report.elapsed_ms = start.elapsed().as_millis();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    const ISSUE: &str = r#"*[\<\>\:\"\/\\\|\?\*]*"#;
    #[test]
    fn imports_and_matches_native() {
        let source = "# comment\n*.log\n!important.log\ncache/\n/root.txt\n**/build/**\n";
        let rules = Rules::import(source).unwrap();
        assert_eq!(rules.rules.len(), 5);
        assert!(rules.rules[1].whitelist);
        assert!(rules.rules[2].directory);
        assert!(replay(source, "foo.log", false, false).unwrap().ignored);
        assert!(
            !replay(source, "important.log", false, false)
                .unwrap()
                .ignored
        );
        let d = replay(source, "cache/nested/data", false, true).unwrap();
        assert!(d.ignored);
        assert_eq!(d.ancestor.as_deref(), Some("cache"));
        assert_eq!(d.winner, Some(4));
    }
    #[test]
    fn comparison_finds_shortest_native_witness() {
        let before = Rules::import("*.log\n").unwrap();
        let after = Rules::import("*.txt\n").unwrap();
        let result = compare(&before, &after, &Budget::default(), true);
        assert_eq!(result.status, "REFUTED", "{result:?}");
        assert!(result.witness.unwrap().native_confirmed);
    }
    #[test]
    fn identical_semantics_and_budget() {
        let a = Rules::import("# first\n*.log\n").unwrap();
        let b = Rules::import("*.log\n# second\n").unwrap();
        assert_eq!(compare(&a, &b, &Budget::default(), false).status, "PROVED");
        let c = Rules::import("*.txt\n").unwrap();
        let budget = Budget {
            states: 1,
            ..Budget::default()
        };
        assert_eq!(compare(&a, &c, &budget, true).status, "OPEN");
    }
    #[test]
    fn priorities_and_directory_only() {
        let a = Rules::import("*.log\n!important.log\n").unwrap();
        let b = Rules::import("!important.log\n*.log\n").unwrap();
        let result = compare(&a, &b, &Budget::default(), false);
        assert_eq!(result.status, "REFUTED", "{result:?}");
        assert!(result.witness.unwrap().native_confirmed);
        let a = Rules::import("cache/\n").unwrap();
        let b = Rules::import("cache\n").unwrap();
        assert_eq!(compare(&a, &b, &Budget::default(), false).status, "REFUTED");
    }
    #[test]
    fn issue_rule_is_normalized() {
        let a = Rules::import(ISSUE).unwrap();
        assert_eq!(a.rules.len(), 1);
        assert!(
            !replay(ISSUE, "folder/bar.txt", false, true)
                .unwrap()
                .ignored
        );
        assert!(replay(ISSUE, "oops?.txt", false, true).unwrap().ignored);
    }
}

/// Native replay of a finite sample against the extracted regex model.
/// Passing this audit establishes agreement on the supplied samples only.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Audit {
    pub checked: usize,
    pub mismatches: Vec<AuditMismatch>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditMismatch {
    pub path: String,
    pub directory: bool,
    pub model: Decision,
    pub native: Decision,
}

pub fn audit(rules: &Rules, paths: &[String], parents: bool) -> Result<Audit> {
    let memory = Budget::default().memory_bytes;
    let machines: Vec<_> = rules
        .rules
        .iter()
        .map(|r| machine(&r.regex, memory.map(|n| n / 2)))
        .collect::<Result<_>>()?;
    let native_matcher = native(&rules.source)?;
    let mut mismatches = Vec::new();
    for path in paths {
        for directory in [false, true] {
            let mut current = Some((Path::new(path), directory));
            let mut model = Decision {
                ignored: false,
                winner: None,
                ancestor: None,
            };
            while let Some((p, dir)) = current {
                let bytes = p.to_string_lossy();
                let found = machines.iter().zip(&rules.rules).rev().find(|(d, r)| {
                    if r.directory && !dir {
                        return false;
                    }
                    let Ok(mut state) = initial(d) else {
                        return false;
                    };
                    for b in bytes.bytes() {
                        state = d.next_state(state, b);
                    }
                    matched(d, state)
                });
                if let Some((_, rule)) = found {
                    model = Decision {
                        ignored: !rule.whitelist,
                        winner: Some(rule.line),
                        ancestor: if p != Path::new(path) {
                            Some(bytes.into_owned())
                        } else {
                            None
                        },
                    };
                    break;
                }
                if !parents {
                    break;
                }
                current = p.parent().map(|p| (p, true));
            }
            let native = replay_with(&native_matcher, &rules.source, path, directory, parents)?;
            if model.ignored != native.ignored
                || model.winner.is_some() != native.winner.is_some()
                || model.ancestor != native.ancestor
            {
                mismatches.push(AuditMismatch {
                    path: path.clone(),
                    directory,
                    model,
                    native,
                });
            }
        }
    }
    Ok(Audit {
        checked: paths.len() * 2,
        mismatches,
    })
}

#[cfg(test)]
mod audit_tests {
    use super::*;
    #[test]
    fn audit_native_priority_and_parents() {
        let rules = Rules::import("*.log\n!keep.log\ncache/\n").unwrap();
        let paths = ["x.log", "keep.log", "cache/data", "a/b", "cache/keep.log"].map(str::to_owned);
        let result = audit(&rules, &paths, true).unwrap();
        assert_eq!(result.checked, 10);
        assert!(result.mismatches.is_empty(), "{:?}", result.mismatches);
    }
    #[test]
    fn changed_rule_masked_by_later_rule() {
        let a = Rules::import("*.log\n*\n").unwrap();
        let b = Rules::import("*.txt\n*\n").unwrap();
        let result = compare(&a, &b, &Budget::default(), true);
        assert_eq!(result.status, "PROVED", "{result:?}");
    }
}

/// Results for a deliberately small independently modeled subset of glob forms.
/// A model proof never implies a proof of the linked native implementation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StrategyProof {
    pub line: usize,
    pub model: Option<String>,
    pub status: String,
    pub states: usize,
    pub reason: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StrategyAudit {
    pub native_status: String,
    pub scope: String,
    pub models: Vec<StrategyProof>,
    pub paths_checked: usize,
    pub singleton_checks: usize,
    pub aggregate_checks: usize,
    pub mismatches: Vec<String>,
    pub elapsed_ms: u128,
    pub reason: Option<String>,
}
fn literal_model(actual: &str) -> Option<(String, String)> {
    fn plain(s: &str) -> bool {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
    }
    if let Some(s) = actual.strip_prefix("**/") {
        if let Some(ext) = s.strip_prefix("*.")
            && plain(ext)
            && !ext.contains('/')
        {
            return Some((
                "basename extension".into(),
                format!("^(?:[^/]+/)*[^/]*\\.{}$", regex::escape(ext)),
            ));
        }
        if plain(s) && !s.contains('/') {
            return Some((
                "basename literal".into(),
                format!("^(?:[^/]+/)*{}$", regex::escape(s)),
            ));
        }
    }
    if let Some(ext) = actual.strip_prefix("*.")
        && plain(ext)
        && !ext.contains('/')
    {
        return Some((
            "path extension".into(),
            format!("^[^/]*\\.{}$", regex::escape(ext)),
        ));
    }
    if plain(actual) {
        return Some((
            "path literal".into(),
            format!("^{}$", regex::escape(actual)),
        ));
    }
    None
}
fn prove_model(pattern: &str, model: &str, budget: &Budget, start: &Instant) -> Result<usize> {
    let a = machine(pattern, budget.memory_bytes.map(|n| n / 3))?;
    let b = machine(&format!("(?-u){model}"), budget.memory_bytes.map(|n| n / 3))?;
    let memory = budget.memory_bytes.map(|n| {
        n.saturating_sub(a.memory_usage())
            .saturating_sub(b.memory_usage())
    });
    // Valid relative Unix paths: nonempty components except "." and "..".
    let first = (initial(&a)?, initial(&b)?, 0u8);
    let mut seen = std::collections::HashSet::from([first]);
    let mut queue = VecDeque::from([first]);
    while let Some((qa, qb, c)) = queue.pop_front() {
        if seen.len() > budget.states
            || start.elapsed().as_millis() >= u128::from(budget.milliseconds)
        {
            anyhow::bail!("state or time budget exceeded");
        }
        if c == 3 && matched(&a, qa) != matched(&b, qb) {
            anyhow::bail!("model differs from extracted regex");
        }
        for byte in 1..=255u8 {
            if byte == b'/' && c != 3 {
                continue;
            }
            let next_c = if byte == b'/' {
                0
            } else if byte == b'.' && c < 2 {
                c + 1
            } else {
                3
            };
            let next = (a.next_state(qa, byte), b.next_state(qb, byte), next_c);
            if seen.insert(next) {
                if memory.is_some_and(|n| {
                    seen.len().saturating_mul(2 * std::mem::size_of_val(&next)) > n
                }) {
                    anyhow::bail!("working memory budget exhausted");
                }
                queue.push_back(next);
            }
        }
    }
    Ok(seen.len())
}
/// Compare the actual public GlobSet implementation, both as one aggregate and
/// as singleton sets, against independently executed extracted regexes on the
/// supplied paths. Prove only the listed simplified models against the extracted
/// regexes for all valid relative Unix paths. Native implementation remains OPEN
/// beyond the finite sample because its internal strategy selection is private.
pub fn strategies(rules: &Rules, paths: &[String], budget: &Budget) -> Result<StrategyAudit> {
    use globset::GlobSetBuilder;
    let start = Instant::now();
    let mut result=StrategyAudit {
        native_status:"OPEN".into(),
        scope:"normalized relative Unix paths without backslashes; native aggregate and singleton sample; simplified model vs regex proof".into(),
        models:Vec::new(), paths_checked:0,singleton_checks:0,aggregate_checks:0,
        mismatches:Vec::new(),elapsed_ms:0,reason:Some("Native strategy internals are private. Finite samples do not establish universal equivalence.".into()),
    };
    if rules.rules.len() > budget.max_rules {
        result.reason = Some("rule budget exceeded".into());
        return Ok(result);
    }
    let mut builder = GlobSetBuilder::new();
    let mut singletons = Vec::new();
    let mut regexes = Vec::new();
    let mut compiled =
        HashMap::<(&str, &str), (std::sync::Arc<globset::GlobSet>, std::sync::Arc<Dfa>)>::new();
    let mut proofs = HashMap::<(&str, &str), StrategyProof>::new();
    let mut memory = budget.memory_bytes;
    for rule in &rules.rules {
        if start.elapsed().as_millis() >= u128::from(budget.milliseconds) {
            result.reason = Some("compilation time budget exceeded".into());
            break;
        }
        let glob = GlobBuilder::new(&rule.actual)
            .literal_separator(true)
            .backslash_escape(true)
            .allow_unclosed_class(true)
            .build()?;
        anyhow::ensure!(
            glob.regex() == rule.regex,
            "rule {} has inconsistent extracted regex",
            rule.line
        );
        builder.add(glob.clone());
        let pair = if let Some(pair) = compiled.get(&(rule.actual.as_str(), rule.regex.as_str())) {
            pair.clone()
        } else {
            match (
                globset::GlobSet::new([glob]),
                machine(&rule.regex, memory.map(|n| n / 2)),
            ) {
                (Ok(singleton), Ok(regex)) => {
                    memory = memory.map(|n| n.saturating_sub(regex.memory_usage()));
                    let pair = (std::sync::Arc::new(singleton), std::sync::Arc::new(regex));
                    compiled.insert((&rule.actual, &rule.regex), pair.clone());
                    pair
                }
                _ => {
                    result.reason = Some(format!(
                        "rule {} could not be compiled within engine limits",
                        rule.line
                    ));
                    result.elapsed_ms = start.elapsed().as_millis();
                    return Ok(result);
                }
            }
        };
        singletons.push(pair.0);
        regexes.push(pair.1);
        if let Some(proof) = proofs.get(&(rule.regex.as_str(), rule.actual.as_str())) {
            let mut proof = proof.clone();
            proof.line = rule.line;
            result.models.push(proof);
            continue;
        }
        let local_budget = Budget {
            memory_bytes: memory,
            ..budget.clone()
        };
        let (model, status, states, reason) =
            if let Some((name, expr)) = literal_model(&rule.actual) {
                match prove_model(&rule.regex, &expr, &local_budget, &start) {
                    Ok(n) => (Some(name), "PROVED_MODEL".into(), n, None),
                    Err(e) => (Some(name), "OPEN".into(), 0, Some(e.to_string())),
                }
            } else {
                (
                    None,
                    "OPEN".into(),
                    0,
                    Some("No independent model for this glob form".into()),
                )
            };
        let proof = StrategyProof {
            line: rule.line,
            model,
            status,
            states,
            reason,
        };
        proofs.insert((&rule.regex, &rule.actual), proof.clone());
        result.models.push(proof);
    }
    if singletons.len() != rules.rules.len() {
        result.elapsed_ms = start.elapsed().as_millis();
        return Ok(result);
    }
    let aggregate = match builder.build() {
        Ok(set) => set,
        Err(e) => {
            result.reason = Some(format!("aggregate compilation failed: {e}"));
            result.elapsed_ms = start.elapsed().as_millis();
            return Ok(result);
        }
    };
    for path in paths {
        if start.elapsed().as_millis() >= u128::from(budget.milliseconds) {
            result.reason =
                Some("sample time budget exceeded; native equivalence remains open".into());
            break;
        }
        if path.is_empty()
            || path
                .split('/')
                .any(|c| c.is_empty() || c == "." || c == "..")
            || path.contains('\0')
            || path.contains('\\')
        {
            result
                .mismatches
                .push(format!("Invalid relative Unix path: {path:?}"));
            continue;
        }
        let mut expected = Vec::new();
        for (i, d) in regexes.iter().enumerate() {
            if start.elapsed().as_millis() >= u128::from(budget.milliseconds) {
                result.reason =
                    Some("sample time budget exceeded; native equivalence remains open".into());
                result.elapsed_ms = start.elapsed().as_millis();
                return Ok(result);
            }
            let state = path.bytes().fold(initial(d)?, |q, b| d.next_state(q, b));
            let yes = matched(d, state);
            if yes {
                expected.push(i);
            }
            let native = singletons[i].is_match(path);
            result.singleton_checks += 1;
            if native != yes {
                result.mismatches.push(format!(
                    "line {} path {path:?}: singleton={native}, regex={yes}",
                    rules.rules[i].line
                ));
            }
        }
        let got = aggregate.matches(path);
        result.aggregate_checks += 1;
        result.paths_checked += 1;
        if got != expected {
            result.mismatches.push(format!(
                "path {path:?}: aggregate={got:?}, regex={expected:?}"
            ));
        }
    }
    if !result.mismatches.is_empty() {
        result.native_status = "MISMATCH".into();
    }
    result.elapsed_ms = start.elapsed().as_millis();
    Ok(result)
}

#[cfg(test)]
mod strategy_tests {
    use super::*;
    #[test]
    fn many_rules_are_limited_only_by_requested_resources() {
        let before = Rules::import(&"*.log\n".repeat(513)).unwrap();
        let after = Rules::import(&"*.log\n".repeat(514)).unwrap();
        let budget = Budget {
            milliseconds: 10_000,
            ..Budget::default()
        };
        let result = compare(&before, &after, &budget, true);
        assert_eq!(result.status, "PROVED", "{result:?}");
        let restricted = Budget {
            max_rules: 1,
            ..budget
        };
        assert_eq!(compare(&before, &after, &restricted, true).status, "OPEN");
    }
    #[test]
    fn automata_can_exceed_the_old_size_limit() {
        let dfa = machine(r"(?-u)^a{70000}$", Some(64 << 20)).unwrap();
        assert!(dfa.memory_usage() > 1 << 20);
        assert!(machine(r"(?-u)^a{70000}$", Some(1 << 20)).is_err());
    }
    #[test]
    fn model_proofs_and_native_samples_are_distinct() {
        let rules = Rules::import("*.rs\nfoo\n/src/file\n[ab]*\n").unwrap();
        let paths = ["main.rs", "src/main.rs", "foo", "src/file", "abc"].map(str::to_owned);
        let audit = strategies(
            &rules,
            &paths,
            &Budget {
                milliseconds: 10000,
                ..Budget::default()
            },
        )
        .unwrap();
        assert_eq!(audit.native_status, "OPEN");
        assert_eq!(audit.paths_checked, 5);
        assert_eq!(audit.singleton_checks, 20);
        assert!(audit.mismatches.is_empty(), "{:?}", audit.mismatches);
        assert!(
            audit.models[..3].iter().all(|m| m.status == "PROVED_MODEL"),
            "{:?}",
            audit.models
        );
        assert_eq!(audit.models[3].status, "OPEN");
    }
    #[test]
    fn proof_budget_and_inconsistent_extraction() {
        let rules = Rules::import("*.rs\n").unwrap();
        let audit = strategies(
            &rules,
            &["a.rs".into()],
            &Budget {
                milliseconds: 0,
                ..Budget::default()
            },
        )
        .unwrap();
        assert_eq!(audit.native_status, "OPEN");
        assert_eq!(audit.paths_checked, 0);
        let mut bad = rules;
        bad.rules[0].regex = "^wrong$".into();
        assert!(strategies(&bad, &[], &Budget::default()).is_err());
    }
}
