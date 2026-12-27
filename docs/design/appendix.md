<a id="lab"></a>

[Recorded checks · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](evaluation.md)

# Appendix. Checking the original examples

The following four checks have been performed. They establish expected results for a future implementation. Editor studies, integration with a real queue and measurement of maintenance costs remain to be done.

**1. Native Rust.** The [payout function](example.md) and its copy using `<= 5_000_000` were compiled with `rustc 1.100.1` using `--edition=2024 -O -C overflow-checks=yes`. For each of the 4,294,967,296 `u32` values, both tuples were compared against the corresponding table calculation using `min`. Neither table differed. The versions differ only at `5_000_000`. Run [payout.rs](../../research/design/payout.rs) using the [reproduction instructions](../../research/design/README.md). With sequential quota consumption in [§1.3](example.md#section-1-3), the second request's decision changed.

**2. Formulas.** Manually written bit-vector formulas were separately checked in Z3 4.15.4. The [Python checks](../../research/design/formulas.py) use `z3-solver==4.15.4.0`. `unsat` means no counterexample to the formula. Checking one step does not automatically establish correctness of array traversal.

From the repository root run

```sh
python3 -B research/design/formulas.py
```

For [§6.4](loops.md#section-6-4) the general formula was checked over all `u32` values and each of the four regions separately. Exactly one region predicate holds for any input. `before` and `fused` are manual translations of Rust branches, and `old` and `new` translate schema formulas. The same manual translation error on both sides remains possible.

**Partitioning cost in this example.** One `check(claim)` call was compared with five calls, checking membership in exactly one region and `check(z.Implies(p, claim))` for each `p`. Both used the same `claim` in [formulas.py](../../research/design/formulas.py). Version expressions and four input predicates were already constructed. Time includes new solvers and query preparation, excluding Rust import, version construction and boundary search. After two warmups per variant, 30 pairs were measured with alternating order on macOS arm64, Python 3.15.2 and Z3 4.15.4. The historical medians were **3.5 ms** for the whole query and **10.5 ms** for partitioning. Run the benchmark using [the reproduction instructions](../../research/design/README.md). Additional queries cost more in that measurement. Speed conclusions for large projects require the partitioning study in [the evaluation plan](evaluation.md).

For [§1.4](example.md#section-1-4) the original variants matched over the whole domain and the exact difference set after the tariff change contained 2,999 inputs. Raising the tariff to 16,000 yielded exactly 1,000 inputs with `fee > amount` for B. The subtraction behavior depends on overflow mode.

**3. Two-worker interleavings.** All ways to choose three positions for the first worker among six steps were enumerated. The model assumes instant atomic provider deduplication, permanent key storage and no failures. Results appear in [§7.3](effects.md#section-7-3).

~~~python
from collections import Counter
from itertools import combinations

def trace(first):
    done = False
    enabled = [False, False]
    pc = [0, 0]
    requests = []
    for pos in range(6):
        w = 0 if pos in first else 1
        if pc[w] == 0:
            enabled[w] = not done
        elif pc[w] == 1 and enabled[w]:
            requests.append(w)
        elif pc[w] == 2 and enabled[w]:
            done = True
        pc[w] += 1
    return tuple(requests)

def observe(calls, shared):
    keys = ["payment" if shared else ("payment", w) for w in calls]
    return len(keys), len(set(keys))

traces = Counter(trace(s) for s in combinations(range(6), 3))
assert traces == {(0,): 1, (1,): 1, (0, 1): 9, (1, 0): 9}

def counts(shared):
    result = Counter()
    for calls, n in traces.items():
        result[observe(calls, shared)] += n
    return result

for shared in (False, True):
    observed = set(counts(shared))
    assert observed == {observe(c, shared) for c in [(0,), (0, 1)]}

assert counts(False) == {(2, 2): 18, (1, 1): 2}
assert counts(True) == {(2, 1): 18, (1, 1): 2}
~~~

The code uses zero-based numbering. Four sequences were checked with multiplicities 1, 1, 9 and 9. Two representatives yield the same set of request-count and charge-count pairs for each key mode. Recovering multiplicities also requires class sizes.

**4. Failure during audit publication.** One payment has already been confirmed. Compare three points of a single failure followed by successful recovery. With direct sending, repeated confirmation is ignored and no other queue exists. With an outbox, the record is created atomically with payment confirmation. The broker here delivers each accepted publication once. The consumer either applies all publications or atomically combines recording the ID with applying the event.

~~~python
def audit(outbox, crash):
    pending = outbox
    accepted = []
    event = "audit:payment-1"
    if crash != "before_publish":
        accepted.append(event)
        if crash != "before_mark":
            pending = False
    if pending:
        accepted.append(event)
    return len(accepted), len(set(accepted))

cuts = ["before_publish", "before_mark", "after_mark"]
assert [audit(False, c) for c in cuts] == [(0, 0), (1, 1), (1, 1)]
assert [audit(True, c) for c in cuts] == [(1, 1), (2, 1), (1, 1)]
~~~

At the first crash point direct sending loses the event. At the second the outbox leads to two publications with the same ID. Each run reports the number of applications without and with deduplication. This finite check illustrates differences in observations. It assumes atomic operations and successful restart, leaving verification of those assumptions in the implementation as a separate task.
