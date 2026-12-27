# Payout dispatch protocol

A small standalone Rust project demonstrates sending, timeout, retry with the same key, and acknowledgement.

- `src/lib.rs` contains the pure `step` function. The caller stores state.
- `circuit.json` binds the function to a finite protocol.
- `tests/step.rs` checks the sequence and rejection of a different key.

Run `cargo test --locked` here. From the CircuitPR root, run `cargo run -p circuit-effects --example protocol -- examples/dispatch` to check the bound Rust and model without executing the source. Repeated timeouts can continue indefinitely. A termination claim needs an additional environment assumption. The example models events and sends no real payments. The event string represents the key in the model. Sending the actual key over the network needs a separate check at the adapter boundary.

Archive this folder after integration development, retaining it as a regression example if needed.
