<a id="example"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Next](language.md)

# 1. End-to-end scenario — changing the payout amount

The `payouts-engine` project accepts a batch of requests. For each request it computes a fee and payout, applies quotas, stores the decision, and sends an instruction to a provider. A lost response can lead to a retry. Operations are recorded in an audit log.

~~~text
Request ─► Payout calculation ─► Quotas and order ─► Decision ─► Send ─► Confirmation
                │                      │              │         │            │
           fee and net           balances and     DB and    provider    payment
                                  queue            outbox                 audit
~~~

<a id="section-1-1"></a>

## 1.1. What the diagram shows

The Payout calculation node opens a rule. All amounts are in minor units of one currency. The threshold belongs to the upper range. The fee cannot exceed the request amount.

| Input `amount: u32` | Tariff | Fee `fee` | Payout `net` |
|---|---:|---|---|
| `amount < 5_000_000` | 15 000 | `min(amount, 15_000)` | `amount − fee` |
| `amount ≥ 5_000_000` | 10 000 | `min(amount, 10_000)` | `amount − fee` |

**Without code.** Create `quote` with one input and two outputs in the same units. Enter the two table rows, name the tariff column, and reference it in `fee = min(amount, tariff)`. Enter `net = amount − fee` with exact subtraction. If both rows exclude 5 000 000, the editor shows the uncovered input between them. Clicking it puts that number into the trial run. The author decides where the boundary belongs.

Add a Quota node with 4 990 000 remaining. Connect `net` to the amount to deduct, update the balance on acceptance, and preserve it on rejection. Specify request order. Run the batch in [§1.3](example.md#section-1-3) and see the balance after each step before connecting a database. Connecting `fee` in place of `net` type-checks. Comparing the connections leaves 4 980 000 instead of zero after the first request. The author chooses the port.

Choose Implement → Rust, select a module, and open the proposed files and exported signature. The unconnected sending step has a visible execution boundary. Build and check the calculation separately. Once a real adapter is connected, rerun the batch with a substituted external provider in a test environment and compare steps up to the actual request. Click the amount field to trace its origin.

One valid implementation combines tariff selection and fee capping. It need not retain a separate Rust function for each block.

~~~rust
pub fn quote(amount: u32) -> (u32, u32) {
    let fee = if amount < 15_000 {
        amount
    } else if amount < 5_000_000 {
        15_000
    } else {
        10_000
    };
    (fee, amount - fee)
}
~~~

<a id="section-1-2"></a>

## 1.2. One cycle in both directions

1. **Import.** Recover the rule from `quote`, match both outputs, and check all `u32` inputs including zero and the maximum. Show why subtraction is defined. For a new project, start with the table and generate equivalent code.
2. **Edit the diagram.** Move 5 000 000 into the lower range. In the diagram ≥ becomes >. In this implementation < must become <=. Replacing the same sign textually would produce the wrong patch.
3. **Check before patching.** The old implementation differs from the new diagram on exactly one input. Show the amount, both results, and the branch. The proposed code edit removes the difference and preserves the rest.
4. **Edit the code.** Extract a tariff function, rename variables, and process requests in pairs. Preserve rules and their IDs when correspondence is proven. Show new bindings, operation order, and costs when observable.
5. **Change from code.** Raise the lower tariff to 16 000. Propose a local rule change. If the first branch still uses 15 000, subtraction can panic on 15 000…15 999 with overflow checks enabled. Merely changing the tariff label would hide this. The candidate diagram must reflect behavior or show the discrepancy.
6. **Next diagram edit.** Move confirmation to a single payout key while preserving pending operations from the old version ([§7.3](effects.md#section-7-3)). Navigate from the protocol step to the provider request and back without losing the optimization from step 4.

<a id="section-1-3"></a>

## 1.3. The PR after step 3

~~~text
Payout calculation → Upper tariff      amount ≥ 5 000 000 → amount > 5 000 000

Input              Fee before → after          Payout before → after
4 999 999           15 000 → 15 000              4 984 999 → 4 984 999
5 000 000           10 000 → 15 000              4 990 000 → 4 985 000
5 000 001           10 000 → 10 000              4 990 001 → 4 990 001

Changed local results      exactly one u32 input
Downstream impact          quota → decision → request amount → audit
~~~

This is a report mockup. The phrase exactly one requires a separate check of the difference set. Downstream impact requires its own witness.

**Batch-level witness.** The quota is 4 990 000. Accept requests in order when the remaining quota covers the full payout. The first amount is 5 000 000 and the second is 20 000. Before the edit, the first consumes the quota and the second is rejected. Afterward, 5 000 remains, enough for the second. Show both requests in the PR. Another recipient gets paid even though the rule for 20 000 did not change.

<a id="ambiguity"></a>

<a id="section-1-4"></a>

## 1.4. One implementation, two future edits

Return to the original `quote`, before the threshold edit. The lower tariff is 15 000. Without a previously approved diagram, two explanations are possible. Here `rate` is the selected tariff.

- **A.** `fee = min(amount, rate)`. There is no separate lower boundary.
- **B.** `fee = if amount < 15_000 then amount else rate`. The 15 000 boundary is independent of the tariff.

They agree over all `u32` inputs and can both be checked against the current code. They differ when a person lowers the tariff to 12 000. Both implementations still compute without overflow.

~~~text
Change lower tariff        15 000 → 12 000

Request amount 14 000        Fee       Payout
A  Cap tariff by amount      12 000      2 000
B  Keep separate boundary    14 000          0

Inputs 12 001…14 999 differ. Results agree outside that range.
[Link to tariff] [Keep separate boundary] [Custom rule] [Defer]
~~~

This is a **question about the new edit**. With A already accepted, changing the tariff is unambiguous. Show a choice when a concrete edit has a material unresolved ambiguity. Save the answer in the expression or parameter binding. Defer leaves the project unchanged and allows other work.

**Test.** Import the original function without a hint about `min`. Obtain both alternatives, select each in separate runs, and check 12 000, 12 001, 14 000, 14 999, and 15 000. Reopen and change the tariff to 11 000. The saved binding should work without another question. At 16 000, B requires separate handling of the overflow from [§1.2](example.md#section-1-2). The [appendix](appendix.md) contains the full calculation for the first edit.
