//! This fixture is compiled by Cargo as normal test code. Reading arbitrary
//! project source through check_rust never executes it.
use circuit_effects::{Outcome, check_rust, check_trace, compile_rust, from_edges};
#[path = "fixtures/payment_step.rs"]
mod generated;

fn model() -> circuit_effects::Protocol {
    from_edges(
        "pending",
        &[
            ("pending", Some("send:key=stable"), "sent"),
            ("sent", Some("ack"), "done"),
        ],
        &["done"],
    )
}

// Capture the event at the actual transport boundary. The mock has no network
// access. A local log may have recorded the intended key before adaptation.
fn execute(adapter_key: &str) -> Vec<String> {
    let local_key = "stable";
    let _local_log = format!("send:key={local_key}");
    let wire_request = format!("send:key={adapter_key}");
    let mut state = "pending";
    let mut trace = vec![wire_request.clone()];
    if let Some(next) = generated::step(state, &wire_request) {
        state = next;
    }
    // A provider may acknowledge even a request with the wrong key.
    trace.push("ack".into());
    let _next = generated::step(state, "ack");
    trace
}

#[test]
fn native_step_and_actual_wire_trace() {
    let p = model();
    let source = include_str!("fixtures/payment_step.rs");
    assert!(matches!(
        check_rust(source, &p, 100).unwrap(),
        Outcome::Proved { .. }
    ));
    assert!(matches!(
        check_rust(&compile_rust(&p).unwrap(), &p, 100).unwrap(),
        Outcome::Proved { .. }
    ));
    assert!(matches!(
        check_trace(&p, &execute("stable")).unwrap(),
        Outcome::Proved { .. }
    ));
    let bad = execute("attempt");
    assert!(
        matches!(check_trace(&p,&bad).unwrap(),Outcome::Refuted{trace,..} if trace==["send:key=attempt"])
    );
}

#[test]
fn json_example_matches_native_fixture() {
    let p: circuit_effects::Protocol =
        serde_json::from_str(include_str!("../examples/payment-protocol.json")).unwrap();
    assert!(matches!(
        check_rust(include_str!("fixtures/payment_step.rs"), &p, 100).unwrap(),
        Outcome::Proved { .. }
    ));
}
