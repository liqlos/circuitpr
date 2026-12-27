//! Relational induction for unsigned reductions. Proofs cover all finite slices
//! for the explicit reduction semantics, conditional on the SMT solver.
use anyhow::{Context, Result, bail, ensure};
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Addition {
    Wrapping,
    Saturating,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reduction {
    pub input_bits: u32,
    pub accumulator_bits: u32,
    pub inner_bits: u32,
    pub chunk: usize,
    pub mask: u64,
    pub addition: Addition,
    /// False models chunks_exact without processing the remainder.
    pub tail: bool,
}

impl Reduction {
    pub fn validate(&self) -> Result<()> {
        for w in [self.input_bits, self.accumulator_bits, self.inner_bits] {
            ensure!(
                [8, 16, 32, 64].contains(&w),
                "unsupported unsigned width {w}"
            );
        }
        ensure!(self.chunk != 0, "chunk must be nonzero");
        ensure!(
            self.input_bits == 64 || self.mask < (1u64 << self.input_bits),
            "mask exceeds input width"
        );
        Ok(())
    }
    pub fn evaluate(&self, xs: &[u64]) -> Result<u64> {
        self.validate()?;
        ensure!(
            xs.iter()
                .all(|x| self.input_bits == 64 || *x < (1u64 << self.input_bits)),
            "input outside domain"
        );
        let mut acc = 0;
        for c in xs.chunks(self.chunk) {
            if c.len() < self.chunk && !self.tail {
                break;
            }
            let mut part = 0;
            for &x in c {
                part = self.add(
                    part,
                    (x & self.mask) & mask(self.inner_bits),
                    self.inner_bits,
                );
            }
            acc = self.add(
                acc,
                part & mask(self.accumulator_bits),
                self.accumulator_bits,
            );
        }
        Ok(acc)
    }
    fn add(&self, a: u64, b: u64, w: u32) -> u64 {
        match self.addition {
            Addition::Wrapping => a.wrapping_add(b) & mask(w),
            Addition::Saturating => a.saturating_add(b).min(mask(w)),
        }
    }
}
fn mask(w: u32) -> u64 {
    if w == 64 { u64::MAX } else { (1u64 << w) - 1 }
}
#[derive(Clone, Debug)]
pub struct Options {
    pub solver: PathBuf,
    pub timeout_ms: u64,
    pub max_unroll: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            solver: std::env::var_os("CIRCUIT_Z3")
                .map(PathBuf::from)
                .unwrap_or_else(|| "z3".into()),
            timeout_ms: 3000,
            max_unroll: usize::MAX,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Proved,
    Refuted,
    Open,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub status: Status,
    pub reason: String,
    pub witness: Option<Vec<u64>>,
    pub outputs: Option<[u64; 2]>,
    pub queries: Vec<String>,
    pub alignment: usize,
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}
fn bv(n: u64, w: u32) -> String {
    format!("(_ bv{n} {w})")
}
fn cast(s: String, from: u32, to: u32) -> String {
    if from == to {
        s
    } else if from < to {
        format!("((_ zero_extend {}) {s})", to - from)
    } else {
        format!("((_ extract {} 0) {s})", to - 1)
    }
}
fn add(a: String, b: String, w: u32, op: Addition) -> String {
    let sum = format!("(bvadd {a} {b})");
    match op {
        Addition::Wrapping => sum,
        Addition::Saturating => format!("(ite (bvult {sum} {a}) {} {sum})", bv(mask(w), w)),
    }
}
fn expression(
    r: &Reduction,
    initial: String,
    count: usize,
    final_tail: bool,
    deadline: Instant,
) -> Result<String> {
    // Name intermediate values to keep even saturating expressions linear in size.
    let mut lets: Vec<(String, String)> = Vec::new();
    let mut acc = cast(initial, 64, r.accumulator_bits);
    for start in (0..count).step_by(r.chunk) {
        ensure!(
            Instant::now() < deadline,
            "query construction time budget exhausted"
        );
        let end = start.saturating_add(r.chunk).min(count);
        if end - start < r.chunk && (!final_tail || !r.tail) {
            break;
        }
        let mut p = bv(0, r.inner_bits);
        for i in start..end {
            ensure!(
                Instant::now() < deadline,
                "query construction time budget exhausted"
            );
            let x = cast(format!("x{i}"), r.input_bits, r.inner_bits);
            let m = bv(r.mask & mask(r.inner_bits), r.inner_bits);
            let value = add(p, format!("(bvand {x} {m})"), r.inner_bits, r.addition);
            let id = format!("p{i}");
            lets.push((id.clone(), value));
            p = id;
        }
        let value = add(
            acc,
            cast(p, r.inner_bits, r.accumulator_bits),
            r.accumulator_bits,
            r.addition,
        );
        let id = format!("a{start}");
        lets.push((id.clone(), value));
        acc = id;
    }
    let mut out = String::new();
    for (id, value) in &lets {
        ensure!(
            Instant::now() < deadline,
            "query construction time budget exhausted"
        );
        out.push_str(&format!("(let (({id} {value})) "));
    }
    out.push_str(&cast(acc, r.accumulator_bits, 64));
    out.extend(std::iter::repeat_n(')', lets.len()));
    Ok(out)
}
fn query(
    a: &Reduction,
    b: &Reduction,
    n: usize,
    inductive: bool,
    tail: bool,
    deadline: Instant,
) -> Result<String> {
    let ms = deadline
        .saturating_duration_since(Instant::now())
        .as_millis()
        .min(u128::from(u64::MAX));
    ensure!(ms > 0, "time budget exhausted");
    let mut q = format!("(set-option :timeout {ms})\n(set-logic QF_BV)\n");
    q.push_str("(declare-fun acc () (_ BitVec 64))\n");
    if inductive {
        q.push_str(&format!(
            "(assert (bvule acc {}))\n",
            bv(mask(a.accumulator_bits.min(b.accumulator_bits)), 64)
        ));
    } else {
        q.push_str(&format!("(assert (= acc {}))\n", bv(0, 64)));
    }
    for i in 0..n {
        ensure!(
            Instant::now() < deadline,
            "query construction time budget exhausted"
        );
        q.push_str(&format!(
            "(declare-fun x{i} () (_ BitVec {}))\n",
            a.input_bits
        ));
    }
    let x = expression(a, "acc".into(), n, tail, deadline)?;
    let y = expression(b, "acc".into(), n, tail, deadline)?;
    q.push_str(&format!("(assert (distinct {x} {y}))\n(check-sat)\n"));
    Ok(q)
}
fn run_solver(input: String, o: &Options, deadline: Instant) -> Result<String> {
    let mut child = Command::new(&o.solver)
        .args(["-in", "-smt2"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("start Z3")?;
    let mut stdin = child.stdin.take().context("solver stdin")?;
    let mut stdout = child.stdout.take().context("solver stdout")?;
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let reader = std::thread::spawn(move || {
        let mut out = String::new();
        stdout.read_to_string(&mut out).map(|_| out)
    });
    loop {
        if let Some(status) = child.try_wait()? {
            let written = writer
                .join()
                .map_err(|_| anyhow::anyhow!("solver writer failed"))?;
            written?;
            let output = reader
                .join()
                .map_err(|_| anyhow::anyhow!("solver reader failed"))??;
            ensure!(status.success(), "solver exited with {status}");
            return Ok(output);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = writer.join();
            let _ = reader.join();
            bail!("solver wall-time budget exhausted");
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn solve(q: &str, o: &Options, n: usize, deadline: Instant) -> Result<(String, Vec<u64>)> {
    let out = run_solver(format!("{q}(exit)\n"), o, deadline)?;
    let s = out.trim().to_owned();
    if s != "sat" || n == 0 {
        return Ok((s, vec![]));
    }
    let names = (0..n)
        .map(|i| format!("x{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let out = run_solver(format!("{q}(get-value ({names}))\n(exit)\n"), o, deadline)?;
    let values = out
        .split_whitespace()
        .filter_map(|s| {
            if let Some(x) = s.strip_prefix("#x") {
                u64::from_str_radix(x.trim_end_matches(')'), 16).ok()
            } else if let Some(x) = s.strip_prefix("#b") {
                u64::from_str_radix(x.trim_end_matches(')'), 2).ok()
            } else {
                None
            }
        })
        .collect();
    Ok(("sat".into(), values))
}

/// Prove equality by induction on aligned batches, including every possible
/// final remainder. A failed induction step alone is not a reachable witness.
pub fn check(a: &Reduction, b: &Reduction, o: &Options) -> Report {
    let mut r = Report {
        status: Status::Open,
        reason: String::new(),
        witness: None,
        outputs: None,
        queries: vec![],
        alignment: 0,
    };
    let deadline = Instant::now().checked_add(Duration::from_millis(o.timeout_ms));
    let result = (|| -> Result<()> {
        let deadline = deadline.context("invalid time budget")?;
        ensure!(o.timeout_ms > 0, "time budget exhausted");
        a.validate()?;
        b.validate()?;
        ensure!(a.input_bits == b.input_bits, "different input domains");
        let n = (a.chunk / gcd(a.chunk, b.chunk))
            .checked_mul(b.chunk)
            .context("alignment exceeds addressable input length")?;
        r.alignment = n;
        ensure!(
            n <= o.max_unroll,
            "alignment exceeds requested unroll budget"
        );
        // Both additions are associative on unsigned values of the same width.
        // With identical masks and no discarded tail, chunk boundaries cannot
        // change the result. Verify identity and associativity at this width.
        if a == b
            || a.tail
                && b.tail
                && a.input_bits == b.input_bits
                && a.accumulator_bits == b.accumulator_bits
                && a.inner_bits == a.accumulator_bits
                && b.inner_bits == b.accumulator_bits
                && a.mask == b.mask
                && a.addition == b.addition
        {
            let width = a.accumulator_bits;
            let op = |x: String, y: String| add(x, y, width, a.addition);
            let q = format!(
                "(set-logic QF_BV)\n(declare-fun x () (_ BitVec {width}))\n\
                 (declare-fun y () (_ BitVec {width}))\n(declare-fun z () (_ BitVec {width}))\n\
                 (assert (or (distinct {} {}) (distinct {} x) (distinct {} x)))\n(check-sat)\n",
                op(op("x".into(), "y".into()), "z".into()),
                op("x".into(), op("y".into(), "z".into())),
                op("x".into(), bv(0, width)),
                op(bv(0, width), "x".into()),
            );
            r.queries.push(q.clone());
            let (status, _) = solve(&q, o, 0, deadline)?;
            ensure!(status == "unsat", "associativity proof returned {status}");
            r.status = Status::Proved;
            r.reason = if a == b {
                "identical reductions".into()
            } else {
                "unsigned addition is associative at the common width; all tails are processed"
                    .into()
            };
            return Ok(());
        }
        for size in 1..=n {
            ensure!(Instant::now() < deadline, "time budget exhausted");
            let q = query(a, b, size, true, true, deadline)?;
            r.queries.push(q);
            let (status, _) = solve(r.queries.last().unwrap(), o, size, deadline)?;
            if status == "unsat" {
                continue;
            }
            // A symbolic accumulator may be unreachable. Search from the actual zero state.
            // Try increasingly long reachable prefixes. The step may only
            // fail after the accumulator crosses a width boundary.
            let cap = o.max_unroll;
            let mut length = size;
            loop {
                let concrete = query(a, b, length, false, true, deadline)?;
                r.queries.push(concrete);
                let (state, values) = solve(r.queries.last().unwrap(), o, length, deadline)?;
                if state == "sat" && values.len() == length {
                    let x = a.evaluate(&values)?;
                    let y = b.evaluate(&values)?;
                    if x != y {
                        r.status = Status::Refuted;
                        r.reason = "reachable input differs".into();
                        r.witness = Some(values);
                        r.outputs = Some([x, y]);
                        return Ok(());
                    }
                }
                let next = length.checked_add(n).and_then(|_| {
                    let extra = (length - size + n).checked_mul(2)?;
                    size.checked_add(extra)
                });
                match next {
                    Some(k) if k <= cap => length = k,
                    _ => break,
                }
            }
            bail!(
                "induction not established for batch length {size} ({status}); no reachable witness"
            );
        }
        r.status = Status::Proved;
        r.reason = "zero initial state, equal aligned step and all remainders established".into();
        Ok(())
    })();
    if let Err(e) = result {
        r.reason = format!("{e:#}");
    }
    r
}

fn ty(w: u32) -> String {
    format!("u{w}")
}
fn method(a: Addition) -> &'static str {
    match a {
        Addition::Wrapping => "wrapping_add",
        Addition::Saturating => "saturating_add",
    }
}

/// Emit a standalone safe Rust function. A chunk of one is a scalar fold.
pub fn generate(r: &Reduction, name: &str) -> Result<String> {
    r.validate()?;
    let id: syn::Ident = syn::parse_str(name).context("invalid function name")?;
    let input = ty(r.input_bits);
    let acc = ty(r.accumulator_bits);
    let inner = ty(r.inner_bits);
    let chunks = if r.tail { "chunks" } else { "chunks_exact" };
    let op = method(r.addition);
    let chunk = r.chunk;
    let mask = r.mask;
    let term = if r.input_bits == r.inner_bits {
        format!("x & {mask}{input}")
    } else {
        format!("(x & {mask}{input}) as {inner}")
    };
    let part = if r.inner_bits == r.accumulator_bits {
        "part".to_owned()
    } else {
        format!("part as {acc}")
    };
    Ok(format!(
        "pub fn {id}(xs: &[{input}]) -> {acc} {{\n    let mut acc: {acc} = 0;\n    for chunk in xs.{chunks}({chunk}) {{\n        let mut part: {inner} = 0;\n        for &x in chunk {{\n            part = part.{op}({term});\n        }}\n        acc = acc.{op}({part});\n    }}\n    acc\n}}\n"
    ))
}

/// Recognize precisely the emitted AST, accepting whitespace and comments.
/// Unsupported functions return an error and must remain OPEN.
pub fn extract(source: &str, name: &str) -> Result<Reduction> {
    let file = syn::parse_file(source)?;
    ensure!(
        file.attrs.iter().all(|a| a.path().is_ident("doc")),
        "module attributes require resolved compilation context"
    );
    let f = file
        .items
        .iter()
        .filter_map(|i| {
            if let syn::Item::Fn(f) = i {
                Some(f)
            } else {
                None
            }
        })
        .find(|f| f.sig.ident == name)
        .context("function not found")?;
    ensure!(
        file.items
            .iter()
            .all(|item| matches!(item, syn::Item::Fn(_))),
        "module imports, aliases, attributes or other items require resolved types"
    );
    let actual = f.to_token_stream().to_string();
    if let Some(r) = extract_fold(f, &actual)? {
        return Ok(r);
    }

    // Extract candidates from literals and method names, then compare the entire AST.
    struct Scan {
        nums: Vec<u64>,
        methods: Vec<String>,
        types: Vec<String>,
    }
    impl<'ast> syn::visit::Visit<'ast> for Scan {
        fn visit_lit_int(&mut self, n: &'ast syn::LitInt) {
            if let Ok(v) = n.base10_parse() {
                self.nums.push(v)
            }
        }
        fn visit_ident(&mut self, n: &'ast syn::Ident) {
            self.types.push(n.to_string());
        }
    }
    use syn::visit::Visit;
    let mut scan = Scan {
        nums: vec![],
        methods: vec![],
        types: vec![],
    };
    scan.visit_item_fn(f);
    let _ = &scan.methods;
    let widths: Vec<u32> = [8, 16, 32, 64]
        .into_iter()
        .filter(|w| scan.types.contains(&ty(*w)) || actual.contains(&ty(*w)))
        .collect();
    for &input_bits in &widths {
        for &accumulator_bits in &widths {
            for &inner_bits in &widths {
                for &chunk in &scan.nums {
                    if chunk == 0 || usize::try_from(chunk).is_err() {
                        continue;
                    }
                    for &m in &scan.nums {
                        for addition in [Addition::Wrapping, Addition::Saturating] {
                            for tail in [true, false] {
                                let r = Reduction {
                                    input_bits,
                                    accumulator_bits,
                                    inner_bits,
                                    chunk: chunk as usize,
                                    mask: m,
                                    addition,
                                    tail,
                                };
                                if let Ok(src) = generate(&r, name) {
                                    let candidate: syn::ItemFn = syn::parse_str(&src)?;
                                    if candidate.to_token_stream().to_string() == actual {
                                        return Ok(r);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    bail!("function is outside the supported canonical reduction syntax")
}

// Recognize an ordinary iterator fold by comparing the complete function AST
// with a generated candidate. This excludes side effects and hidden branches.
fn extract_fold(f: &syn::ItemFn, actual: &str) -> Result<Option<Reduction>> {
    let Some(arg) = f.sig.inputs.first() else {
        return Ok(None);
    };
    let syn::FnArg::Typed(arg) = arg else {
        return Ok(None);
    };
    let syn::Pat::Ident(arg) = arg.pat.as_ref() else {
        return Ok(None);
    };
    let Some(syn::Stmt::Expr(syn::Expr::MethodCall(fold), None)) = f.block.stmts.first() else {
        return Ok(None);
    };
    if fold.method != "fold" || fold.args.len() != 2 {
        return Ok(None);
    }
    let Some(syn::Expr::Closure(closure)) = fold.args.last() else {
        return Ok(None);
    };
    if closure.inputs.len() != 2 {
        return Ok(None);
    }
    let mut names = Vec::new();
    for pat in &closure.inputs {
        let pat = match pat {
            syn::Pat::Reference(r) => r.pat.as_ref(),
            p => p,
        };
        let syn::Pat::Ident(id) = pat else {
            return Ok(None);
        };
        names.push(id.ident.to_string());
    }
    let mut literals = Vec::<syn::LitInt>::new();
    struct L<'a>(&'a mut Vec<syn::LitInt>);
    impl<'ast> syn::visit::Visit<'ast> for L<'_> {
        fn visit_lit_int(&mut self, n: &'ast syn::LitInt) {
            self.0.push(n.clone());
        }
    }
    use syn::visit::Visit;
    L(&mut literals).visit_expr(closure.body.as_ref());
    let Some(mask_lit) = literals.first() else {
        return Ok(None);
    };
    let Ok(mask_value) = mask_lit.base10_parse::<u64>() else {
        return Ok(None);
    };
    let vis = f.vis.to_token_stream().to_string();
    let name = &f.sig.ident;
    let arg = &arg.ident;
    let acc = &names[0];
    let x = &names[1];
    let Some(syn::Expr::Lit(init_lit)) = fold.args.first() else {
        return Ok(None);
    };
    let syn::Lit::Int(init_int) = &init_lit.lit else {
        return Ok(None);
    };
    if init_int.base10_parse::<u64>().ok() != Some(0) {
        return Ok(None);
    }
    let init = fold.args.first().unwrap().to_token_stream().to_string();
    let mask_text = mask_lit.to_string();
    for width in [8, 16, 32, 64] {
        for addition in [Addition::Wrapping, Addition::Saturating] {
            for deref in ["&", ""] {
                for receiver in ["iter()", "iter().copied()"] {
                    let op = method(addition);
                    let ty = ty(width);
                    let src = format!(
                        "{vis} fn {name}({arg}: &[{ty}]) -> {ty} {{ {arg}.{receiver}.fold({init}, |{acc}, {deref}{x}| {acc}.{op}({x} & {mask_text})) }}"
                    );
                    let Ok(candidate) = syn::parse_str::<syn::ItemFn>(&src) else {
                        continue;
                    };
                    if candidate.to_token_stream().to_string() == actual {
                        let r = Reduction {
                            input_bits: width,
                            accumulator_bits: width,
                            inner_bits: width,
                            chunk: 1,
                            mask: mask_value,
                            addition,
                            tail: true,
                        };
                        r.validate()?;
                        return Ok(Some(r));
                    }
                }
            }
        }
    }
    Ok(None)
}

pub fn check_source(source: &str, name: &str, spec: &Reduction, options: &Options) -> Report {
    match extract(source, name) {
        Ok(actual) => check(spec, &actual, options),
        Err(e) => Report {
            status: Status::Open,
            reason: format!("{e:#}"),
            witness: None,
            outputs: None,
            queries: vec![],
            alignment: 0,
        },
    }
}

/// Store a reduction in the shared schema without claiming it has been verified.
pub fn attach(node: &mut circuit_model::Node, reduction: &Reduction) -> Result<()> {
    reduction.validate()?;
    node.kind = "reduction".into();
    node.behavior = Some(serde_json::to_value(reduction)?);
    Ok(())
}
pub fn from_node(node: &circuit_model::Node) -> Result<Reduction> {
    ensure!(node.kind == "reduction", "expected reduction node");
    let r: Reduction = serde_json::from_value(
        node.behavior
            .clone()
            .context("missing reduction behavior")?,
    )?;
    r.validate()?;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Reduction {
        Reduction {
            input_bits: 32,
            accumulator_bits: 32,
            inner_bits: 32,
            chunk: 1,
            mask: 15,
            addition: Addition::Wrapping,
            tail: true,
        }
    }
    #[test]
    fn roundtrip_and_native() {
        let a = base();
        let mut b = a.clone();
        b.chunk = 2;
        let src = generate(&a, "one").unwrap() + &generate(&b, "two").unwrap();
        assert_eq!(extract(&src, "one").unwrap(), a);
        assert_eq!(extract(&src, "two").unwrap(), b);
        let dir = std::env::temp_dir().join(format!("circuit-loops-native-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("test.rs");
        let bin = dir.join("test");
        std::fs::write(&input,format!("{src}\nfn main() {{for n in 0..100 {{let x:Vec<u32>=(0..n).map(|v|v*17).collect();assert_eq!(one(&x),two(&x));}}}}")).unwrap();
        assert!(
            Command::new("rustc")
                .args(["--edition=2024"])
                .arg(&input)
                .arg("-o")
                .arg(&bin)
                .status()
                .unwrap()
                .success()
        );
        assert!(Command::new(bin).status().unwrap().success());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn unsupported_is_open() {
        let r = check_source(
            "pub fn f(xs: &[u32]) -> u32 { xs.len() as u32 }",
            "f",
            &base(),
            &Options::default(),
        );
        assert!(matches!(r.status, Status::Open));
        let mut b = base();
        b.chunk = 0;
        assert!(matches!(
            check(&base(), &b, &Options::default()).status,
            Status::Open
        ));
    }
    #[test]
    fn solver_checks() {
        let o = Options::default();
        if Command::new(&o.solver).arg("-version").output().is_err() {
            eprintln!("Z3 unavailable; symbolic tests skipped");
            return;
        }
        let a = base();
        let mut b = a.clone();
        b.chunk = 2;
        let p = check(&a, &b, &o);
        assert!(matches!(p.status, Status::Proved), "{}", p.reason);
        b.tail = false;
        let p = check(&a, &b, &o);
        assert!(matches!(p.status, Status::Refuted), "{}", p.reason);
        assert_ne!(p.outputs.unwrap()[0], p.outputs.unwrap()[1]);
        b.tail = true;
        b.inner_bits = 8;
        b.chunk = 32;
        b.mask = 15;
        let p = check(&a, &b, &o);
        assert!(matches!(p.status, Status::Refuted), "{}", p.reason);
    }
    #[test]
    fn missing_solver_and_budget_are_open() {
        let mut o = Options {
            solver: "/nonexistent/circuit-z3".into(),
            ..Options::default()
        };
        assert!(matches!(check(&base(), &base(), &o).status, Status::Open));
        o.max_unroll = 0;
        assert!(matches!(check(&base(), &base(), &o).status, Status::Open));
    }
    #[test]
    fn idiomatic_fold_and_reject_hidden_behavior() {
        let source = "pub fn sum(xs: &[u32]) -> u32 { xs.iter().fold(0u32, |acc, &x| acc.wrapping_add(x & 15)) }";
        assert_eq!(extract(source, "sum").unwrap(), base());
        for bad in [
            source.replace("0u32", "1u32"),
            source.replace("wrapping_add", "wrapping_sub"),
            source.replace("x & 15", "unknown(x)"),
            source.replace("acc.wrapping_add", "panic!(); acc.wrapping_add"),
            format!("type u32 = u8; {source}"),
        ] {
            assert!(extract(&bad, "sum").is_err(), "{bad}");
        }
    }
    #[test]
    fn tails_and_widths_match_native_semantics() {
        let mut a = Reduction {
            input_bits: 8,
            accumulator_bits: 8,
            inner_bits: 8,
            chunk: 1,
            mask: 255,
            addition: Addition::Wrapping,
            tail: true,
        };
        assert_eq!(a.evaluate(&[]).unwrap(), 0);
        for x in 0..=255u64 {
            for y in 0..=255u64 {
                assert_eq!(
                    a.evaluate(&[x, y]).unwrap(),
                    u64::from((x as u8).wrapping_add(y as u8))
                );
            }
        }
        a.addition = Addition::Saturating;
        for x in 0..=255u64 {
            for y in 0..=255u64 {
                assert_eq!(
                    a.evaluate(&[x, y]).unwrap(),
                    u64::from((x as u8).saturating_add(y as u8))
                );
            }
        }
        a.chunk = 3;
        a.tail = false;
        assert_eq!(a.evaluate(&[1, 2]).unwrap(), 0);
        assert_eq!(a.evaluate(&[1, 2, 3, 4]).unwrap(), 6);
        a.tail = true;
        assert_eq!(a.evaluate(&[1, 2, 3, 4]).unwrap(), 10);
    }
    #[test]
    fn width_mutation_requires_reachable_witness() {
        let o = Options::default();
        if Command::new(&o.solver).arg("-version").output().is_err() {
            return;
        }
        let a = Reduction {
            input_bits: 8,
            accumulator_bits: 16,
            inner_bits: 16,
            chunk: 1,
            mask: 255,
            addition: Addition::Wrapping,
            tail: true,
        };
        let mut b = a.clone();
        b.accumulator_bits = 8;
        b.inner_bits = 8;
        let report = check(&a, &b, &o);
        assert!(
            matches!(report.status, Status::Refuted),
            "{}",
            report.reason
        );
        let witness = report.witness.unwrap();
        assert_ne!(a.evaluate(&witness).unwrap(), b.evaluate(&witness).unwrap());
        assert!(witness.len() > 1);
    }

    #[test]
    fn large_chunks_use_associativity_without_unrolling() {
        let mut a = base();
        a.chunk = 1_000;
        let mut b = a.clone();
        b.chunk = 1_001;
        let source = generate(&a, "sum").unwrap();
        assert_eq!(extract(&source, "sum").unwrap(), a);
        let o = Options::default();
        if Command::new(&o.solver).arg("-version").output().is_err() {
            return;
        }
        let report = check(&a, &b, &o);
        assert!(matches!(report.status, Status::Proved), "{}", report.reason);
        assert_eq!(report.alignment, 1_001_000);
        assert_eq!(report.queries.len(), 1);
        let limited = Options {
            max_unroll: 100,
            ..o
        };
        assert!(matches!(check(&a, &b, &limited).status, Status::Open));
    }
}
