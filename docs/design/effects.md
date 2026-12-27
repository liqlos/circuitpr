<a id="effects"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](loops.md) · [Next](review.md)

# 7. State, external effects and concurrency

<a id="section-7-1"></a>

## 7.1. Where to observe an action

In [ReFlex, §§4.5 and 5.3](https://arxiv.org/html/2612.17672), the initial OpenRaft check constructed messages from the engine's intent to send. The actual message was assembled later. Moving the verification boundary exposed a mix of entries from an old term and the commit position of a new one. In another case, actual calling code violated the assumption that persistence always preceded sending.

**CircuitPR rule.** Show the chain from decision to observable event for every external operation. For a payment this is `decision → outbox write → worker read → serialization → actual request → response or lost response → local commit`. A proof about the intent stops at an unverified data transformation.

An action has operation and attempt IDs, resource, actual data, causal predecessors, result and, where known, a point of irreversibility. Time, randomness, database state and service responses are explicit environment inputs. Account for errors, cancellation, partial sends and crash recovery. During import, look for bypasses of declared ports, including indirect calls and background tasks. A port binding must not replace the original call with a convenient stub.

For generation, use typed interfaces and pass access capabilities only to nodes that need them. A token provides a design constraint. Check the actual build separately for other access paths.

<a id="section-7-2"></a>

## 7.2. When one schema step spans several actions

Connect the implementation to the automaton through a logical action log used in the proof. For each region prove two things.

1. The log reflects actual state changes and messages. Extract verification data independently from the real I/O path.
2. The entries can be assembled into a permitted automaton history, preserving observable dependencies, unfinished operations, failures and commit order. Count every observable action with its correct multiplicity.

These obligations establish the direction from code to an allowed schema history. If the schema allows two outcomes and code implements only one, this direction may hold. Exact correspondence requires reverse inclusion, and progress requires a separate proof under [§5.2](verification.md#section-5-2).

The approach builds on ReFlex. Automatically recovering such links remains a research task. Start with operation keys and data sources, then check grouping rules inferred from successful and failed traces as general claims.

Preserve effect order by default. To reduce permutations, prove that each action preserves the other's availability in the permitted state, both orders lead to related states and produce the same observations, including responses, errors and available continuations. Reordering `ClockRead` and `DbRead(tariff)` at midnight needs separate justification. The name `Read` supplies none.

<a id="section-7-3"></a>

## 7.3. Double-charge experiment

Check the same operation at three levels: the automaton, concurrent implementation and actual provider boundary in a controlled environment. Define initial state, transitions and failure rules for the automaton, for example.

~~~text
New → Pending send → Response unknown
                       ├─ confirmation         → Completed
                       ├─ permanent rejection  → Rejected
                       ├─ safe to retry        → Pending send with same key
                       └─ outcome unavailable  → Reconciliation required
~~~

A lost response after a charge leaves the local system unaware of the outcome. After restart, reconcile the record against the same payment ID, amount, currency and recipient. Check key lifetime and uniqueness scope, handling of conflicting data, key persistence after a crash and provider reconciliation after expiry. Preventing duplicate charges and guaranteeing completion require different proofs.

**Migration between versions.** Before the update, a worker sent a request with an attempt key and crashed. Simply assigning a new payment key risks another charge. In the [§1](example.md) scenario, retain old keys, reconcile outcomes with the provider and retry only when safe. Otherwise enter an explicit reconciliation state. Check crashes during migration, repeated migration and simultaneous old and new workers. If an old worker can send after reconciliation, the protocol must exclude the race or explicitly require stopping old senders.

**Minimal distinguishing example.** Two workers each perform three atomic steps. `R` reads the completion flag, `G` conditionally contacts the provider and `W` conditionally writes the flag. Each worker bases `G/W` on its own `R`. In order `R₁ R₂ G₁ G₂ W₁ W₂`, both send a request. The provider atomically executes the first request for each unseen key.

| Observation over 20 orders preserving each worker's steps | Attempt key | Shared payment key |
|---|---:|---:|
| Two physical requests | 18 | 18 |
| Two charges | 18 | 0 |
| One charge | 2 | 20 |

Changing the key eliminates duplicate charges **in this model**. If the schema promises exactly one HTTP request, it still differs from the implementation. Do not change the observation during the proof. The number of schedules is no estimate of probability.

**Removing repeated orders.** Here two cases suffice. If one worker completes `W` before the other's `R`, the second does not send. There are two such orders. In all remaining orders both read the original flag and both send. Accounting for sender identity leaves four request sequences, `1`, `2`, `1→2`, `2→1`. Swapping worker IDs preserves the rules and both counters. If only request and charge counts are observed, representatives `1` and `1→2` suffice. The appendix checks this grouping against all 20 orders.

For the general case use partial order reduction (POR). When selecting adjacent independent steps, check the conditions in [§7.2](effects.md#section-7-2). Explore alternative orders of dependent steps and provide a representative of each relevant class. [Chalupa et al., pp. 2–3](https://arxiv.org/pdf/1610.01188#page=2) also describe grouping by the write observed by each read under sequential consistency. External charges and their order must appear in our model if observable. Identical local database reads do not guarantee this.

**Checking the reduction.** Give one worker the old key algorithm or include sender ID in the report. Renaming workers is no longer justified without a new proof. If time, failure or infinite waiting matters, reestablish preservation of deadlines and progress. Grouping completed traces in the appendix checks the choice of classes. To accelerate search, prune equivalent continuations during exploration and compare with exhaustive search on small finite models.

**Extensions of the same experiment**

- Insert a crash after charging and before the local write, deliver an event twice, cancel a task at `await`, and separate provider acknowledgment from queue acknowledgment. Check recovery, key persistence and audit behavior.
- Corrupt the key after the application records its intent. Check the data actually sent. Separately model a provider that forgets keys.
- For shared-memory tasks, check the memory model, atomic ordering and synchronization. For distributed actions, check delivery, persistence and failure models. Simple interleavings do not cover weak memory. [RustMC](https://arxiv.org/abs/2502.06293) is a candidate for relevant Rust fragments.
- Move from bounded search to a proof for arbitrary attempts using an invariant over operation ID and stored provider state. Prove independence across IDs or account for shared limits. If progress depends on service availability, state the required fairness condition.

Check real execution records for a consistent model history. If events are missing, identify the steps reconstructed. As [Validating Traces of Distributed Programs Against TLA+ Specifications](https://arxiv.org/abs/2404.16075) shows, checking a finite observation has value of its own. Failure may indicate a code, schema or instrumentation error. Successful replay does not prove all executions.

<a id="section-7-4"></a>

## 7.4. Check gaps between actions

**Designer rule.** Separate database commit, send, external acceptance and acknowledgment receipt in the automaton. Between distinct atomicity boundaries the editor offers “Insert failure”. Show surviving data, in-flight operations and the first permitted step after restart. If two actions are declared atomic, identify what enforces that in the implementation.

| Where to stop | Risk | Required response |
|---|---|---|
| After committing “Completed”, before publishing audit | A repeated acknowledgment creates nothing and the event is lost | Create the outbox record in the same transaction. After restart the sender finds it without a new acknowledgment |
| Broker accepted the message, delivery marker lost | Publication repeats | Reuse the event ID. For one consumer result, verify atomic deduplication with the state change. Count transmissions separately |
| First worker stopped after authorization, second acquired the job | Old worker wakes and sends a forbidden request | Reject stale attempts at operation acceptance or establish sufficient idempotency for both deliveries. A local recheck before networking leaves a gap |
| Retry queued before protection expires, delivered afterward | The same key may cause a second charge | Check when the provider starts the clock, maximum delivery delay and clock skew. Without a guarantee, reconcile. Avoid blind retries |
| Old request remains in flight after reconciliation finds nothing | Both delayed and new operations may execute | Tie reconciliation to cancellation of the old attempt or a provider guarantee. Otherwise the outcome remains unknown |

**Who continues after failure.** Stopping at “Reconciliation required” may preserve safety. It does not prove completion. Show how to obtain a confirmed outcome, who owns the next action and when processing can continue. For each row run a protected version and one with the protection removed. Do not contact real providers in tests.
