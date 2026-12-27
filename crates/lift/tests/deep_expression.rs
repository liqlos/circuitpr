use circuit_model::FileMap;

#[test]
fn extracts_nested_expressions_beyond_the_previous_depth_limit() {
    let mut expression = "x".to_owned();
    for _ in 0..500 {
        expression = format!("1 + ({expression})");
    }
    let files = FileMap::from([(
        "src/lib.rs".into(),
        format!("pub fn f(x: u32) -> u32 {{ {expression} }}"),
    )]);
    let index = circuit_lift::Index::new(&files);
    let lifted = index.lift("f").unwrap();
    assert!(
        lifted.schema.node("f").is_some_and(|n| n.has_rule()),
        "{:?}",
        lifted.diagnostics
    );
}

#[test]
fn delimiters_in_strings_do_not_hide_syntax_nesting() {
    let mut expression = "x".to_owned();
    for _ in 0..160 {
        expression = format!("f(\")\x29\x29\x29\", ({expression}))");
    }
    let files = FileMap::from([(
        "src/lib.rs".into(),
        format!("fn f(x: u32) -> u32 {{ {expression} }}"),
    )]);
    let index = circuit_lift::Index::new(&files);
    assert!(index.lift("f").is_ok());
}

#[test]
fn nested_not_uses_the_operand_type() {
    use circuit_model::Expr;
    for (ty, op) in [("bool", "not"), ("u32", "bitnot")] {
        let expression = format!("{}x", "!".repeat(144));
        let files = FileMap::from([(
            "src/lib.rs".into(),
            format!("pub fn f(x: {ty}) -> {ty} {{ {expression} }}"),
        )]);
        let lifted = circuit_lift::lift(&files, "f").unwrap();
        let node = lifted.schema.node("f").unwrap();
        assert!(node.has_rule(), "{:?}", lifted.diagnostics);
        let binding = &node.bindings[0];
        assert_eq!(binding.op, op);
        let mut arg = &binding.args[0];
        for _ in 1..144 {
            let Expr::Op { op: actual, args } = arg else {
                panic!("expected unary operation")
            };
            assert_eq!(actual, op);
            arg = &args[0];
        }
    }
}
