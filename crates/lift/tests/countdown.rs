use circuit_lift::{has_loop_summary, lift};
use circuit_model::{Expr, FileMap};
use std::collections::BTreeMap;

fn extract(source: &str) -> circuit_lift::Lifted {
    lift(&FileMap::from([("src/lib.rs".into(), source.into())]), "f").unwrap()
}

fn evaluate(e: &Expr, env: &BTreeMap<String, u128>) -> u128 {
    match e {
        Expr::Ref(name) => env[name],
        Expr::Val(v) => v.as_int().unwrap().try_into().unwrap(),
        Expr::Op { op, args } if op == "identity" => evaluate(&args[0], env),
        Expr::Op { op, args } => {
            let a = evaluate(&args[0], env);
            let b = evaluate(&args[1], env);
            let result = match op.as_str() {
                "add_exact" => a + b,
                "mul_exact" => a * b,
                "div" => a / b,
                "rem" => a % b,
                "shl" => a << b,
                "bitor" => a | b,
                _ => panic!("unexpected operation {op}"),
            };
            result & u128::from(u8::MAX)
        }
    }
}

#[test]
fn countdown_matches_native_for_all_u8_inputs() {
    fn native(byte: u8) -> (u8, u8) {
        let mut high = 0u8;
        let mut value = byte;
        while value >= 10 {
            high += 1;
            value -= 10;
        }
        (high, (high << 4) | value)
    }
    for body in ["high += 1; value -= 10;", "value -= 10; high += 1;"] {
        let source = format!(
            "fn f(byte:u8)->(u8,u8) {{ let mut high:u8=0; let mut value=byte; while value >= 10 {{ {body} }} (high, (high << 4) | value) }}"
        );
        let result = extract(&source);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let node = result.schema.entry_node().unwrap();
        assert!(has_loop_summary(node));
        for byte in 0..=u8::MAX {
            let mut env = BTreeMap::from([("byte".into(), u128::from(byte))]);
            for binding in &node.bindings {
                let value = evaluate(&binding.expr(), &env);
                env.insert(binding.id.clone(), value);
            }
            let actual: Vec<_> = node.results.iter().map(|o| env[&o.r#ref]).collect();
            let (high, low) = native(byte);
            assert_eq!(actual, [u128::from(high), u128::from(low)], "byte={byte}");
        }
    }
}

#[test]
fn countdown_preserves_nonzero_initial_counter_and_increment() {
    fn native(mut x: u8) -> (u8, u8) {
        let mut count = 5u8;
        while x >= 10 {
            x -= 10;
            count += 3;
        }
        (x, count)
    }
    let result = extract(
        "fn f(x:u8)->(u8,u8) { let mut x=x; let mut count=5u8; while x>=10 {x-=10; count+=3;} (x,count) }",
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let node = result.schema.entry_node().unwrap();
    assert!(has_loop_summary(node));
    for x in 0..=u8::MAX {
        let mut env = BTreeMap::from([("x".into(), u128::from(x))]);
        for binding in &node.bindings {
            let value = evaluate(&binding.expr(), &env);
            env.insert(binding.id.clone(), value);
        }
        let actual: Vec<_> = node.results.iter().map(|o| env[&o.r#ref]).collect();
        let (remainder, count) = native(x);
        assert_eq!(actual, [u128::from(remainder), u128::from(count)]);
    }
}

#[test]
fn rejects_unproven_or_observable_loops() {
    for source in [
        "fn f(x:u8)->u8 {let mut x=x; let mut c=0u8; while x>=0 {c+=1;x-=0;} c}",
        "fn f(x:i8)->i8 {let mut x=x; let mut c=0i8; while x>=10 {c+=1;x-=10;} c}",
        "fn f(x:u8)->u8 {let mut x=x; let mut c=250u8; while x>=10 {c+=1;x-=10;} c}",
        "fn f(x:u8)->u8 {let mut x=x; let mut c=0u8; while x>=10 {c+=20;x-=10;} c}",
        "fn f(x:u8)->u8 {let mut x=x; let mut c=0u8; while x>=10 {c+=1;x-=9;} c}",
        "fn f(x:u8)->u8 {let mut x=x; let mut c=0u8; while x>=10 {side_effect();c+=1;x-=10;} c}",
        "fn f(x:u8,d:u8)->u8 {let mut x=x; let mut c=0u8; while x>=d {c+=1;x-=d;} c}",
        "fn f(x:u8)->u8 {let mut x=x; let mut c=0u8; while x>=10 {c+=1;x-=10;break;} c}",
        "fn f(x:u8)->u8 {let mut x=x; let mut c=0u8; while x>=10 {#[cfg(test)] c+=1;x-=10;} c}",
        "fn f(x:u8)->u8 {let mut x=x; let mut c=0u8; while x>=10 {c+=1;x-=10;} x=0; c}",
        "fn f(x:u8,c:u8)->u8 {let mut x=x; let mut c=c; while x>=10 {c+=1;x-=10;} c}",
    ] {
        let result = extract(source);
        assert_eq!(
            result.schema.entry_node().unwrap().kind,
            "opaque",
            "{source}"
        );
        assert!(
            !has_loop_summary(result.schema.entry_node().unwrap()),
            "{source}"
        );
    }
}
