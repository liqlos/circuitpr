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

if __name__ == "__main__":
    import argparse
    import statistics
    import time

    parser = argparse.ArgumentParser()
    parser.add_argument("--benchmark", action="store_true")
    args = parser.parse_args()
    if args.benchmark:
        membership = z.Sum([z.If(p, 1, 0) for p in parts]) == 1

        def whole():
            check(claim)

        def partitioned():
            check(membership)
            for p in parts:
                check(z.Implies(p, claim))

        for _ in range(2):
            whole()
            partitioned()
        times = {"whole": [], "partitioned": []}
        for i in range(30):
            order = [("whole", whole), ("partitioned", partitioned)]
            if i % 2:
                order.reverse()
            for name, run in order:
                start = time.perf_counter_ns()
                run()
                times[name].append((time.perf_counter_ns() - start) / 1_000_000)
        print({name: statistics.median(values) for name, values in times.items()})
