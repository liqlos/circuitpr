use circuit_execute::parse_formula;
use circuit_model::{Node, Port, Schema};

#[test]
fn parses_deep_formula() {
    let schema = Schema {
        nodes: vec![Node {
            id: "f".into(),
            inputs: vec![Port::new("x", "u32")],
            ..Node::default()
        }],
        ..Schema::default()
    };
    let mut formula = "x".to_owned();
    for _ in 0..500 {
        formula = format!("1 + ({formula})");
    }
    assert!(parse_formula(&formula, "u32", &schema, "f", "").is_ok());
}
