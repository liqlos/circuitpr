//! Ground evaluation of the actual generated SMT terms against Rust primitives.
//! Each solver process handles an entire input matrix.
use super::*;
use circuit_model::Expr;

fn solver() -> Option<String> {
    let path = std::env::var("CIRCUIT_Z3").unwrap_or_else(|_| "z3".into());
    if Command::new(&path).arg("-version").output().is_ok() {
        Some(path)
    } else {
        assert!(
            std::env::var_os("CIRCUIT_REQUIRE_Z3").is_none(),
            "Z3 required"
        );
        None
    }
}

fn oracle(op: &str, signed: bool, bits: u32, a: u64, b: u64) -> Option<u64> {
    macro_rules! run {
        ($ty:ty) => {{
            let a = a as $ty;
            let b = b as $ty;
            let result = match op {
                "add_exact" => a.checked_add(b),
                "sub_exact" => a.checked_sub(b),
                "mul_exact" => a.checked_mul(b),
                "add_wrapping" => Some(a.wrapping_add(b)),
                "sub_wrapping" => Some(a.wrapping_sub(b)),
                "mul_wrapping" => Some(a.wrapping_mul(b)),
                "add_saturating" => Some(a.saturating_add(b)),
                "sub_saturating" => Some(a.saturating_sub(b)),
                "mul_saturating" => Some(a.saturating_mul(b)),
                "div" => a.checked_div(b),
                "rem" => a.checked_rem(b),
                "shl" => u32::try_from(b).ok().and_then(|n| a.checked_shl(n)),
                "shr" => u32::try_from(b).ok().and_then(|n| a.checked_shr(n)),
                "bitand" => Some(a & b),
                "bitor" => Some(a | b),
                "bitxor" => Some(a ^ b),
                "min" => Some(a.min(b)),
                "max" => Some(a.max(b)),
                "eq" => Some((a == b) as $ty),
                "ne" => Some((a != b) as $ty),
                "lt" => Some((a < b) as $ty),
                "le" => Some((a <= b) as $ty),
                "gt" => Some((a > b) as $ty),
                "ge" => Some((a >= b) as $ty),
                _ => panic!("unknown operation {op}"),
            };
            result.map(|r| (r as u64) & (u64::MAX >> (64 - bits)))
        }};
    }
    match (signed, bits) {
        (false, 8) => run!(u8),
        (true, 8) => run!(i8),
        (false, 16) => run!(u16),
        (true, 16) => run!(i16),
        (false, 32) => run!(u32),
        (true, 32) => run!(i32),
        (false, 64) => run!(u64),
        (true, 64) => run!(i64),
        _ => unreachable!(),
    }
}
const OPS: &[&str] = &[
    "add_exact",
    "sub_exact",
    "mul_exact",
    "add_wrapping",
    "sub_wrapping",
    "mul_wrapping",
    "add_saturating",
    "sub_saturating",
    "mul_saturating",
    "div",
    "rem",
    "shl",
    "shr",
    "bitand",
    "bitor",
    "bitxor",
    "min",
    "max",
    "eq",
    "ne",
    "lt",
    "le",
    "gt",
    "ge",
];

fn matrix(solver: &str, op: &str, signed: bool, bits: u32, values: &[u64]) {
    let ty = Ty::Int(signed, bits);
    let env = HashMap::from([
        ("a".into(), atom(ty.clone(), "a".into())),
        ("b".into(), atom(ty.clone(), "b".into())),
    ]);
    let mut translation = Translation {
        stack: HashSet::new(),
        deadline: Instant::now() + Duration::from_secs(60),
        cancel: None,
        definitions: vec![],
        names: HashMap::new(),
        calls: HashMap::new(),
        arithmetic: HashMap::new(),
    };
    let term = eval_op(
        op,
        &[Expr::var("a"), Expr::var("b")],
        &env,
        &Schema::default(),
        &mut translation,
    )
    .unwrap();
    let scoped = |text: &str| {
        translation
            .definitions
            .iter()
            .rev()
            .fold(text.to_owned(), |body, (name, _, expression)| {
                format!("(let (({name} {expression})) {body})")
            })
    };
    let mut script = format!(
        "(set-logic QF_BV)\n(define-fun valid ((a {0}) (b {0})) Bool {1})\n(define-fun result ((a {0}) (b {0})) {2} {3})\n",
        ty.sort(),
        scoped(&term.ok),
        term.ty.sort(),
        scoped(&term.text)
    );
    for &a in values {
        for &b in values {
            script.push_str(&format!("(simplify (valid (_ bv{a} {bits}) (_ bv{b} {bits})))\n(simplify (result (_ bv{a} {bits}) (_ bv{b} {bits})))\n"));
        }
    }
    let mut child = Command::new(solver)
        .args(["-in", "-smt2"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || input.write_all(script.as_bytes()));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    assert!(
        output.status.success(),
        "{}: {}",
        op,
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let mut lines = stdout.lines();
    let mask = u64::MAX >> (64 - bits);
    for &a in values {
        for &b in values {
            let ok = lines.next().unwrap();
            let value = lines.next().unwrap();
            let expected = oracle(op, signed, bits, a, b);
            assert_eq!(
                ok == "true",
                expected.is_some(),
                "{op} signed={signed} bits={bits} a={a} b={b} ok={ok}"
            );
            if let Some(expected) = expected {
                let actual = if term.ty == Ty::Bool {
                    (value == "true") as u64
                } else if let Some(hex) = value.strip_prefix("#x") {
                    u64::from_str_radix(hex, 16).unwrap()
                } else if let Some(bin) = value.strip_prefix("#b") {
                    u64::from_str_radix(bin, 2).unwrap()
                } else {
                    panic!("unexpected value {value}")
                };
                assert_eq!(
                    actual & mask,
                    expected,
                    "{op} signed={signed} bits={bits} a={a} b={b}"
                );
            }
        }
    }
    assert!(lines.next().is_none());
}

#[test]
#[ignore = "exhaustive Z3/Rust differential matrix; run with cargo test -p circuit-prove --lib -- --ignored"]
fn exhaustive_eight_bit_translation() {
    let Some(z3) = solver() else { return };
    let values: Vec<_> = (0..=255).collect();
    for signed in [false, true] {
        for op in OPS {
            matrix(&z3, op, signed, 8, &values);
        }
    }
}

#[test]
fn wide_integer_boundaries() {
    let Some(z3) = solver() else { return };
    for bits in [16, 32, 64] {
        let mask = u64::MAX >> (64 - bits);
        let sign = 1u64 << (bits - 1);
        let mut values = vec![
            0,
            1,
            2,
            7,
            8,
            15,
            16,
            bits as u64 - 1,
            bits as u64,
            bits as u64 + 1,
            sign - 2,
            sign - 1,
            sign,
            sign + 1,
            mask - 2,
            mask - 1,
            mask,
        ];
        values.sort_unstable();
        values.dedup();
        for signed in [false, true] {
            for op in OPS {
                matrix(&z3, op, signed, bits, &values);
            }
        }
    }
}
