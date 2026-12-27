# Payout and quota

An example of two-way editing. `src/fees.rs` calculates fees and `src/partner.rs` remains manually managed. `circuit.json` defines formulas and two input sequences. The previous request's remainder becomes the next request's quota. Amounts are integer minor units.

Run `cargo run --example batch` and `circuit verify --mir` from this directory. In Studio select the fee calculation, replace ≥ with > and observe the second request. Use `circuit ui --demo` from the CircuitPR root for a working-copy experiment.

This project also serves as an integration example. Archive after replacing dependent demonstrations and tests.

## Ask an agent to change a rule

Run these commands from the CircuitPR root. Independent examples express the human's intent during proposal generation. They do not modify the project on disk.

```sh
C=target/release/circuit
P=examples/payouts
"$C" -C "$P" inspect --agent
printf '%s\n' '{"changes":[{"op":"set","node":"fees::quote","binding":"upper","formula":"amount > 5000000"}]}' |
  "$C" -C "$P" sync --changes - --brief --expect "$P/examples/fee-boundary.json"
```

One attempt suffices if the example already distinguishes the two interpretations. When changing the ordinary fee to 12,000, the example “amount 12,001, fee 12,000” distinguishes a cap of `min(amount, fee)` from the previous independent limit of 15,000. At 12,000 both agree. No plan is ready until the choice is made.

## An agent mistake

In an experiment a small model removed the over-quota check while changing equality behavior. Reproduce it first without `--expect`, then with it.

```sh
wrong='{"changes":[{"op":"set","node":"limits::allows","binding":"result","formula":"if(requested == remaining, false, true)"}]}'
printf '%s\n' "$wrong" | "$C" -C "$P" sync --changes - --brief
printf '%s\n' "$wrong" | "$C" -C "$P" sync --changes - --brief --expect "$P/examples/quota-boundary.json"
```

The first call shows two decision changes and causes a panic with a payout of 15,001 and zero quota. A remainder of 1 is left after fees, and subtracting it from zero exceeds the `u32` range. In the second call example 2, with remainder 1, disagrees with the desired rejection, giving exit code 3. `requested < remaining` satisfies the three given cases. See [agent trials](../../research/workflow/README.md#agent-proposals-before-a-pr).
