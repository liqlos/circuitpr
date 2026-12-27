use globset::GlobBuilder;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use regex_automata::{
    Anchored, Input, MatchKind,
    dfa::{Automaton, StartKind, dense},
    util::{primitives::StateID, syntax},
};
use std::{
    collections::{HashSet, VecDeque},
    fs,
    time::Instant,
};
use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::Path};

type Machine = dense::DFA<Vec<u32>>;
fn build(patterns: &[String], reverse: bool) -> Result<Machine, dense::BuildError> {
    let limit = 8 << 20;
    dense::Builder::new()
        .thompson(regex_automata::nfa::thompson::Config::new().reverse(reverse))
        .configure(
            dense::Config::new()
                .match_kind(MatchKind::All)
                .start_kind(StartKind::Anchored)
                .dfa_size_limit(Some(limit))
                .determinize_size_limit(Some(limit * 2)),
        )
        .syntax(syntax::Config::new().utf8(false).dot_matches_new_line(true))
        .build_many(patterns)
}
fn init(d: &Machine) -> StateID {
    d.start_state_forward(&Input::new(b"").anchored(Anchored::Yes))
        .unwrap()
}
fn rows(name: &str, side: &str) -> Vec<String> {
    fs::read_to_string(format!("work/{name}-{side}.tsv"))
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}
fn patterns(rows: &[String]) -> Vec<String> {
    rows.iter()
        .map(|r| r.splitn(3, '\t').nth(2).unwrap().to_string())
        .collect()
}
fn states(d: &Machine, alphabet: &[u8]) -> usize {
    let mut seen = HashSet::from([init(d)]);
    let mut todo = VecDeque::from([init(d)]);
    while let Some(q) = todo.pop_front() {
        for &b in alphabet {
            let t = d.next_state(q, b);
            if seen.insert(t) {
                todo.push_back(t);
            }
        }
    }
    seen.len()
}

fn hits(d: &Machine, q: StateID) -> u64 {
    let end = d.next_eoi_state(q);
    if !d.is_match_state(end) {
        return 0;
    }
    (0..d.match_len(end)).fold(0, |mask, i| {
        mask | (1 << d.match_pattern(end, i).as_usize())
    })
}
fn read_rules(name: &str) -> Gitignore {
    let mut g = GitignoreBuilder::new(".");
    assert!(g.add(name).is_none());
    g.build().unwrap()
}
const BAD: &[u8] = b"<>:\"\\|?*";
fn direct(side: &str) {
    // The full native matcher, including its dispatch to optimized matching strategies.
    let g = read_rules("work/issue.ignore");
    let start = Instant::now();
    let mut tried = 0u64;
    let mut files = 0u64;
    let mut parents = 0u64;
    let mut p = Vec::new();
    let alphabet = b"ab?./";
    for n in 1..=9 {
        p.resize(n, b'a');
        for mut x in 0..alphabet.len().pow(n as u32) {
            for b in p.iter_mut() {
                *b = alphabet[x % alphabet.len()];
                x /= alphabet.len();
            }
            if !p
                .split(|&c| c == b'/')
                .all(|s| !s.is_empty() && s != b"." && s != b"..")
            {
                continue;
            }
            let path = Path::new(OsStr::from_bytes(&p));
            let slash = p.iter().filter(|&&c| c == b'/').count();
            let bad = p.iter().any(|b| BAD.contains(b));
            let old = side == "base";
            let file = g.matched(path, false).is_ignore();
            let tree = g.matched_path_or_any_parents(path, false).is_ignore();
            let first_bad = p
                .iter()
                .take_while(|&&c| c != b'/')
                .any(|b| BAD.contains(b));
            assert_eq!(file, (slash == 0 && bad) || (old && slash == 1), "{path:?}");
            assert_eq!(tree, first_bad || (old && slash >= 1), "{path:?}");
            tried += 1;
            files += file as u64;
            parents += tree as u64;
        }
        if n >= 6 {
            println!(
                "native {side} n<={n} tests={tried} ignored={files} with_parents={parents} ms={:.2}",
                start.elapsed().as_secs_f64() * 1000.
            );
        }
    }
}
// Component 0 = empty, 1 = ".", 2 = "..", 3 = usable. All continuations of
// an invalid closed component are invalid, so that edge can be discarded.
fn issue_proof() {
    let ds = ["base", "head"].map(|side| build(&patterns(&rows("issue", side)), false).unwrap());
    let t = Instant::now();
    let start = (init(&ds[0]), init(&ds[1]), 0u8, false, 0u8, false, 0u8);
    let mut pending = VecDeque::from([(start, Vec::<u8>::new())]);
    let mut seen = HashSet::from([start]);
    let mut witness = None;
    let mut transitions = 0;
    let mut class_edges = 0;
    while let Some(((a, b, sl, bad, component, first_bad, ancestor), path)) = pending.pop_front() {
        if component == 3 {
            let old = hits(&ds[0], a) != 0;
            let new = hits(&ds[1], b) != 0;
            assert_eq!(old, (sl == 0 && bad) || sl == 1);
            assert_eq!(new, sl == 0 && bad);
            assert_eq!(old != new, sl == 1);
            assert_eq!(old || ancestor & 1 != 0, first_bad || sl >= 1);
            assert_eq!(new || ancestor & 2 != 0, first_bad);
            if old != new && witness.is_none() {
                witness = Some(path.clone());
            }
        }
        let mut representatives = [None; 4];
        for byte in std::iter::once(b'a').chain((1..=255).filter(|&x| x != b'a')) {
            let slash = byte == b'/';
            if slash && component != 3 {
                continue;
            }
            let c = if slash {
                0
            } else if byte == b'.' && component < 2 {
                component + 1
            } else {
                3
            };
            let state = (
                ds[0].next_state(a, byte),
                ds[1].next_state(b, byte),
                (sl + slash as u8).min(2),
                bad || BAD.contains(&byte),
                c,
                first_bad || (sl == 0 && BAD.contains(&byte)),
                if slash {
                    ancestor | (hits(&ds[0], a) as u8) | ((hits(&ds[1], b) as u8) << 1)
                } else {
                    ancestor
                },
            );
            transitions += 1;
            let class = match byte {
                b'/' => 0,
                b'.' => 1,
                x if BAD.contains(&x) => 2,
                _ => 3,
            };
            if let Some(target) = representatives[class] {
                assert_eq!(target, state);
                continue;
            }
            representatives[class] = Some(state);
            class_edges += 1;
            if seen.insert(state) {
                let mut next = path.clone();
                next.push(byte);
                pending.push_back((state, next));
            }
        }
    }
    println!(
        "proof issue states={} edges={transitions} class_edges={class_edges} witness={} ms={:.3}",
        seen.len(),
        String::from_utf8(witness.unwrap()).unwrap(),
        t.elapsed().as_secs_f64() * 1000.
    );
}
// Verify each block against its individual rule automata before comparing their priorities.
fn block_proof(block: &Machine, pats: &[String]) -> usize {
    let small: Vec<_> = pats
        .iter()
        .map(|s| build(std::slice::from_ref(s), false).unwrap())
        .collect();
    let machines: Vec<_> = std::iter::once(block).chain(small.iter()).collect();
    let initial: Vec<_> = machines.iter().map(|d| init(d)).collect();
    let mut pending = VecDeque::from([initial.clone()]);
    let mut seen = HashSet::from([initial]);
    let mut next = Vec::with_capacity(machines.len());
    while let Some(q) = pending.pop_front() {
        let expected = small
            .iter()
            .enumerate()
            .fold(0u64, |m, (i, d)| m | (hits(d, q[i + 1]) << i));
        assert_eq!(hits(block, q[0]), expected);
        for byte in 0..=255 {
            next.clear();
            next.extend(
                machines
                    .iter()
                    .zip(&q)
                    .map(|(d, id)| d.next_state(*id, byte)),
            );
            if !seen.contains(&next) {
                seen.insert(next.clone());
                pending.push_back(next.clone());
            }
        }
    }
    seen.len()
}

fn corpus(name: &str) {
    let base = rows(name, "base");
    let head = rows(name, "head");
    let diff = base.iter().zip(&head).filter(|(a, b)| a != b).count();
    assert_eq!(base.len(), head.len());
    println!("corpus {name} patterns={} changed={diff}", head.len());
    if name != "issue" {
        assert_eq!(base, head);
    }
    let ps = patterns(&head);
    let all: Vec<u8> = (0..=255).collect();
    for n in [16, 32, 64, 96, 128, 234] {
        let n = n.min(head.len());
        let t = Instant::now();
        match build(&ps[..n], false) {
            Ok(d) => {
                let ms = t.elapsed().as_secs_f64() * 1000.;
                println!(
                    "dense {name} {n} states={} bytes={} ms={ms:.2}",
                    states(&d, &all),
                    d.memory_usage()
                );
            }
            Err(e) => println!(
                "dense {name} {n} OPEN {e} ms={:.2}",
                t.elapsed().as_secs_f64() * 1000.
            ),
        }
        if n == head.len() {
            break;
        }
    }
    if name == "issue" {
        return;
    }
    let t = Instant::now();
    let block_size = 16;
    let blocks: Vec<_> = ps
        .chunks(block_size)
        .map(|p| build(p, false).unwrap())
        .collect();
    let ms = t.elapsed().as_secs_f64() * 1000.;
    let size: usize = blocks.iter().map(|d| d.memory_usage()).sum();
    let largest = blocks.iter().map(|d| d.memory_usage()).max().unwrap();
    let t = Instant::now();
    let verified: usize = blocks
        .iter()
        .zip(ps.chunks(block_size))
        .map(|(d, chunk)| block_proof(d, chunk))
        .sum();
    println!(
        "blocks {name} width={block_size} n={} bytes={size} largest={largest} ms={ms:.2} proof_states={verified} proof_ms={:.2}",
        blocks.len(),
        t.elapsed().as_secs_f64() * 1000.
    );
    // Compare ordered rule composition with the optimized matcher, with folder-only rules and exceptions.
    let g = read_rules(&format!("work/{name}.ignore"));
    let flags: Vec<_> = head
        .iter()
        .map(|r| {
            let mut fields = r.split('\t');
            (
                fields.next().unwrap() == "true",
                fields.next().unwrap() == "true",
            )
        })
        .collect();
    let mut counts = [0u64; 3];
    let mut first_wrong = 0;
    let mut order_witness = None;
    for path in fs::read_to_string("work/paths.txt").unwrap().lines() {
        let hits_per_block: Vec<u64> = blocks
            .iter()
            .map(|d| {
                let q = path.bytes().fold(init(d), |q, b| d.next_state(q, b));
                hits(d, q)
            })
            .collect();
        for dir in [false, true] {
            let mut winner = 0usize;
            let mut first = 0;
            for (j, mask) in hits_per_block.iter().copied().enumerate() {
                let mut m = mask;
                while m != 0 {
                    let i = j * block_size + m.trailing_zeros() as usize;
                    m &= m - 1;
                    if flags[i].0 && !dir {
                        continue;
                    }
                    winner = 1 + (flags[i].1 as usize);
                    if first == 0 {
                        first = winner;
                    }
                }
            }
            let answer = g.matched(path, dir);
            assert_eq!(
                winner,
                if answer.is_ignore() {
                    1
                } else if answer.is_whitelist() {
                    2
                } else {
                    0
                },
                "{name} {path} dir={dir}"
            );
            counts[winner] += 1;
            if first != winner {
                first_wrong += 1;
                if order_witness.is_none() {
                    order_witness = Some((path.to_string(), dir));
                }
            }
        }
    }
    println!(
        "priority {name} none/ignore/whitelist={counts:?} wrong_if_first={first_wrong} example={order_witness:?}"
    );
}

fn suffix_proof(d: &Machine, k: usize) -> usize {
    // Reading from the end: skip k bytes, then require 'a'. A separator always rejects.
    let initial = (init(d), 0usize);
    let mut todo = VecDeque::from([initial]);
    let mut seen = HashSet::from([initial]);
    while let Some((q, i)) = todo.pop_front() {
        assert_eq!(hits(d, q) != 0, i == k + 1);
        for c in 0..=255 {
            let j = if c == b'/' || (i == k && c != b'a') {
                k + 2
            } else if i <= k {
                i + 1
            } else {
                i
            };
            let s = (d.next_state(q, c), j);
            if seen.insert(s) {
                todo.push_back(s);
            }
        }
    }
    seen.len()
}
fn suffix() {
    for k in [4, 8, 10, 12, 14, 15, 16, 17, 18, 20, 32, 64, 128, 256] {
        let glob = GlobBuilder::new(&format!("*a{}", "?".repeat(k)))
            .literal_separator(true)
            .build()
            .unwrap();
        let re = [glob.regex().to_string()];
        let t = Instant::now();
        let result = if k <= 20 {
            match build(&re, false) {
                Ok(d) => {
                    let ms = t.elapsed().as_secs_f64() * 1000.;
                    let count = states(&d, b"ab");
                    assert_eq!(count, (1 << (k + 1)) + 1);
                    format!("states_ab={count} bytes={} ms={ms:.3}", d.memory_usage())
                }
                Err(e) => format!("OPEN {e} ms={:.2}", t.elapsed().as_secs_f64() * 1000.),
            }
        } else {
            "skipped".to_string()
        };
        let t = Instant::now();
        let rev = build(&re, true).unwrap();
        let us = t.elapsed().as_micros();
        let product = suffix_proof(&rev, k);
        let n = states(&rev, b"ab");
        let matcher = glob.compile_matcher();
        let mut checks = 0;
        for len in [0, k, k + 1, k + 2, 2 * k + 4] {
            for at in 0..=len {
                let mut path = vec![b'b'; len];
                if at < len {
                    path[at] = b'a';
                }
                let input = Path::new(OsStr::from_bytes(&path));
                assert_eq!(matcher.is_match(input), len > k && at == len - k - 1);
                checks += 1;
            }
        }
        println!(
            "suffix k={k} forward {result} reverse states_ab={n} bytes={} build_us={us} proof_states={product} native={checks}",
            rev.memory_usage()
        );
    }
}
fn boundaries() {
    let pats = patterns(&rows("vs", "head"));
    let all: Vec<u8> = (0..=255).collect();
    let trial = |label: String, patterns: &[String], rev: bool| {
        let t = Instant::now();
        match build(patterns, rev) {
            Ok(d) => {
                let ms = t.elapsed().as_secs_f64() * 1000.;
                println!(
                    "trial {label} states={} bytes={} ms={ms:.2}",
                    states(&d, &all),
                    d.memory_usage()
                );
                true
            }
            Err(e) => {
                println!(
                    "trial {label} OPEN {e} ms={:.2}",
                    t.elapsed().as_secs_f64() * 1000.
                );
                false
            }
        }
    };
    trial("all-reverse".into(), &pats, true);
    let (mut lo, mut hi) = (96, 128);
    while hi - lo > 1 {
        let n = (lo + hi) / 2;
        if trial(format!("prefix-{n}"), &pats[..n], false) {
            lo = n
        } else {
            hi = n
        }
    }
    println!("adjacent {lo} {hi} added={}", pats[hi - 1]);
    for drop in [vec![34], vec![43], vec![34, 43]] {
        let subset: Vec<_> = pats[..64]
            .iter()
            .enumerate()
            .filter(|(i, _)| !drop.contains(&(i + 1)))
            .map(|(_, p)| p.clone())
            .collect();
        trial(format!("first64-except-{drop:?}"), &subset, false);
    }
}
fn compare_stack(side: &str) {
    let common = read_rules("work/vs.ignore");
    let issue = read_rules("work/issue.ignore");
    let mut stats = [0u64; 3];
    for put_first in [true, false] {
        let mut g = GitignoreBuilder::new(".");
        let order = if put_first {
            ["issue", "vs"]
        } else {
            ["vs", "issue"]
        };
        for name in order {
            assert!(g.add(format!("work/{name}.ignore")).is_none());
        }
        let combined = g.build().unwrap();
        let mut overrides = 0;
        for path in fs::read_to_string("work/paths.txt").unwrap().lines() {
            for dir in [false, true] {
                let default = common.matched(path, dir);
                let change = issue.matched(path, dir);
                let observed = combined.matched(path, dir);
                let changed_rule_wins = change.is_ignore() && (!put_first || default.is_none());
                let predicted = if changed_rule_wins { &change } else { &default };
                assert_eq!(observed.is_ignore(), predicted.is_ignore());
                assert_eq!(observed.is_whitelist(), predicted.is_whitelist());
                assert_eq!(
                    observed.inner().map(|g| g.original()),
                    predicted.inner().map(|g| g.original())
                );
                if observed.is_ignore() != default.is_ignore() {
                    overrides += 1;
                }
                if put_first && path.matches('/').count() == 1 {
                    stats[if default.is_ignore() {
                        1
                    } else if default.is_whitelist() {
                        2
                    } else {
                        0
                    }] += 1;
                }
            }
        }
        println!("stack {side} issue_first={put_first} changed_vs_template={overrides}");
    }
    println!("stack {side} one_separator_by_default_none_ignore_whitelist={stats:?}");
}

fn widths() {
    let ps = patterns(&rows("vs", "head"));
    let paths = fs::read_to_string("work/paths.txt").unwrap();
    let mut expected_hits = None;
    for width in [1, 4, 8, 16, 32] {
        let mut times = Vec::new();
        let mut proofs = Vec::new();
        let mut scans = Vec::new();
        let mut total = 0;
        for _ in 0..3 {
            let t = Instant::now();
            let blocks: Vec<_> = ps.chunks(width).map(|p| build(p, false).unwrap()).collect();
            times.push(t.elapsed().as_micros());
            total = blocks.iter().map(|d| d.memory_usage()).sum();
            let t = Instant::now();
            for (d, p) in blocks.iter().zip(ps.chunks(width)) {
                if p.len() > 1 {
                    block_proof(d, p);
                }
            }
            proofs.push(t.elapsed().as_micros());
            let t = Instant::now();
            let mut count = 0;
            for _ in 0..20 {
                for path in std::hint::black_box(&paths).lines() {
                    for d in &blocks {
                        let q = path.bytes().fold(init(d), |q, c| d.next_state(q, c));
                        count += hits(d, q).count_ones();
                    }
                }
            }
            scans.push(t.elapsed().as_micros());
            assert_eq!(*expected_hits.get_or_insert(count), count);
        }
        times.sort();
        proofs.sort();
        scans.sort();
        println!(
            "width {width} bytes={total} build_us={} block_check_us={} scan_us={} paths={}",
            times[1],
            proofs[1],
            scans[1],
            paths.lines().count() * 20
        );
    }
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "trace" => {
            read_rules(&args[2]);
        }
        "native" => {
            direct(&args[2]);
            compare_stack(&args[2]);
        }
        "measure" => {
            for name in ["issue", "rg", "rust", "vs"] {
                corpus(name);
            }
            suffix();
        }
        "proof" => issue_proof(),
        "boundaries" => boundaries(),
        "widths" => widths(),
        _ => panic!("unknown operation"),
    }
}
