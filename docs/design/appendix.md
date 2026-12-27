<a id="lab"></a>

[Recorded checks · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](evaluation.md)

# Appendix. Checking the original examples

The following four checks have been performed. They establish expected results for a future implementation. Editor studies, integration with a real queue and measurement of maintenance costs remain to be done.

**1. Native Rust.** The §1 function and its copy using `<= 5_000_000` were compiled with `rustc 1.100.1` using `--edition=2024 -O -C overflow-checks=yes`. For each of the 4,294,967,296 `u32` values, both tuples were compared against the corresponding table calculation using `min`. Neither table differed. The versions differ only at `5_000_000`. With sequential quota consumption in §1.3, the second request's decision changed.

**2. Formulas.** Manually written bit-vector formulas were separately checked in Z3 4.15.4. The following reproduces them in Python with `z3-solver==4.15.4.0`. `unsat` means no counterexample to the formula. Checking one step does not automatically establish correctness of array traversal.

~~~python
import z3 as z

x, a, b, c = z.BitVecs("x a b c", 32)
T = 5_000_000
low, high = z.BitVecVal(15_000, 32), z.BitVecVal(10_000, 32)

def cap(t):
    return z.If(z.ULE(x, t), x, t)

def add(p, q):
    return z.If(z.ULT(p + q, p), z.BitVecVal(2**32 - 1, 32), p + q)

def check(claim, expected=z.unsat):
    solver = z.Solver()
    solver.add(z.Not(claim))
    assert solver.check() == expected

old = cap(z.If(z.UGE(x, T), high, low))
new = cap(z.If(z.UGT(x, T), high, low))
fused = z.If(z.ULT(x, low), x, z.If(z.ULE(x, T), low, high))
check((old != new) == (x == T))
check(z.And(z.ULE(new, x), new == fused, x - new == x - fused))
check(z.Implies(x == T, x - new == new - new), z.sat)
check(add(add(a, b), c) == add(a, add(b, c)))
check(add(add(a, b), c) == add(a, b + c), z.sat)
step = z.If((b & 1) == 0, b + 2, b + 1)
check(z.Implies(a == b, a + 2 == step), z.sat)
check(z.Implies(z.And(a == b, (a & 1) == 0),
                z.And(a + 2 == step, ((a + 2) & 1) == 0)))

before = z.If(z.ULT(x, low), x, z.If(z.ULT(x, T), low, high))
def obs(f):
    return f, x - f

def same(f, g):
    return z.And(*(u == v for u, v in zip(obs(f), obs(g))))

search = z.Solver()
search.add(z.Not(same(before, fused)))
assert search.check() == z.sat
point = search.model().eval(x).as_long()
search.add(x != point)
assert search.check() == z.unsat
assert point == T

claim = z.And(same(old, before), same(new, fused),
              z.ULE(before, x), z.ULE(fused, x),
              z.Not(same(before, fused)) == (x == T))
check(claim)

regions = [(0, 14_999, x, x), (15_000, T-1, low, low),
           (T, T, high, low), (T+1, 2**32-1, high, high)]
parts = [z.And(z.UGE(x, lo), z.ULE(x, hi)) for lo, hi, _, _ in regions]
check(z.Sum([z.If(p, 1, 0) for p in parts]) == 1)
assert sum(hi-lo+1 for lo, hi, _, _ in regions) == 2**32
for p, (lo, hi, f, g) in zip(parts, regions):
    assert 0 <= lo <= hi < 2**32
    check(z.Implies(p, z.And(same(before, f), same(fused, g),
                            z.ULE(f, x), z.ULE(g, x),
                            same(f, g) == (lo != T))))

def variants(tariff):
    rate = z.If(z.ULT(x, T), z.BitVecVal(tariff, 32), high)
    return cap(rate), z.If(z.ULT(x, low), x, rate)

a0, b0 = variants(15_000)
check(z.And(a0 == b0, a0 == old))
a1, b1 = variants(12_000)
check(z.And(z.ULE(a1, x), z.ULE(b1, x)))
check((a1 != b1) == z.And(z.UGT(x, 12_000), z.ULT(x, 15_000)))
check(z.Implies(x == 14_000, z.And(x - a1 == 2_000, x - b1 == 0)))
a2, b2 = variants(16_000)
check(z.ULE(a2, x))
check(z.UGT(b2, x) == z.And(z.UGE(x, 15_000), z.ULT(x, 16_000)))
~~~

For §6.4 the general formula was checked over all `u32` values and each of the four regions separately. Exactly one region predicate holds for any input. `before` and `fused` are manual translations of Rust branches, and `old` and `new` translate schema formulas. The same manual translation error on both sides remains possible.

**Partitioning cost in this example.** One `check(claim)` call was compared with five calls, checking membership in exactly one region and `check(z.Implies(p, claim))` for each `p`. Both used the same `claim` from the listing. Version expressions and four input predicates were already constructed. Time includes new solvers and query preparation, excluding Rust import, version construction and boundary search. After two warmups per variant, 30 pairs were measured with alternating order on macOS arm64, Python 3.15.2 and Z3 4.15.4. Medians were **3.5 ms** for the whole query and **10.5 ms** for partitioning. Additional queries cost more for this small computation. Speed conclusions for large projects require E3.

For §1.4 the original variants matched over the whole domain and the exact difference set after the tariff change contained 2,999 inputs. Raising the tariff to 16,000 yielded exactly 1,000 inputs with `fee > amount` for B. The subtraction behavior depends on overflow mode.

**3. Two-worker interleavings.** All ways to choose three positions for the first worker among six steps were enumerated. The model assumes instant atomic provider deduplication, permanent key storage and no failures. Results appear in §7.3.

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
