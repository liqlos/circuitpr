use circuit_model::Node;

#[test]
fn effect_presence_is_centralized() {
    let mut node = Node::default();
    assert!(!node.has_effects());
    node.effects = Some(serde_json::Value::Null);
    assert!(node.has_effects());
    node.effects = Some(serde_json::json!({"observe": true}));
    assert!(node.has_effects());
}

#[test]
fn serialized_null_effects_remain_present() {
    let node: Node = serde_json::from_str(r#"{"id":"n","kind":"pure","effects":null}"#).unwrap();
    assert!(node.has_effects());
    let encoded = serde_json::to_string(&node).unwrap();
    let decoded: Node = serde_json::from_str(&encoded).unwrap();
    assert!(decoded.has_effects());
    let missing: Node = serde_json::from_str(r#"{"id":"n","kind":"pure"}"#).unwrap();
    assert!(!missing.has_effects());
}
