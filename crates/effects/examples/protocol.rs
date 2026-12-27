//! Generate and check a standalone deterministic step function.
//! Usage: cargo run -p circuit-effects --example protocol
use circuit_effects::{check_rust, check_trace, compile_rust, from_edges};

fn main() -> anyhow::Result<()> {
    if let Some(root) = std::env::args_os().nth(1) {
        let root = std::path::PathBuf::from(root);
        let schema: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root.join("circuit.json"))?)?;
        let node = schema["nodes"]
            .as_array()
            .and_then(|nodes| nodes.iter().find(|n| n["id"] == schema["entry"]))
            .ok_or_else(|| anyhow::anyhow!("missing entry node"))?;
        let model: circuit_effects::Protocol = serde_json::from_value(node["behavior"].clone())?;
        let file = node["implementation"]["file"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("missing implementation file"))?;
        if node["implementation"]["symbol"] != "step" {
            anyhow::bail!("expected symbol step");
        }
        let source = std::fs::read_to_string(root.join(file))?;
        let result = check_rust(&source, &model, 100_000)?;
        println!("{}", serde_json::to_string_pretty(&result)?);
        if !matches!(result, circuit_effects::Outcome::Proved { .. }) {
            anyhow::bail!("protocol check did not prove the step");
        }
        return Ok(());
    }
    let model = from_edges(
        "pending",
        &[
            ("pending", Some("send:key=stable"), "sent"),
            ("sent", Some("ack"), "done"),
        ],
        &["done"],
    );
    let rust = compile_rust(&model)?;
    println!("{rust}");
    println!(
        "Rust: {}",
        serde_json::to_string(&check_rust(&rust, &model, 100)?)?
    );
    for wire_key in ["stable", "attempt"] {
        let trace = vec![format!("send:key={wire_key}"), "ack".into()];
        println!(
            "Wire {wire_key}: {}",
            serde_json::to_string(&check_trace(&model, &trace)?)?
        );
    }
    Ok(())
}
