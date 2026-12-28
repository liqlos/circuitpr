"""Mine local numeric differences from GitHub files JSON. Never execute patch text."""
import itertools
import json
import re
import sys
from pathlib import Path

NAME = r'[A-Za-z_]\w*(?:\.\w+(?:\(\))?)*'
BOUND = rf'(?:{NAME}|\d+(?:\s*\*\s*\d+)*)'


def search(old, new):
    # Leaves are independent local observations, including getter results.
    for m in re.finditer(rf'({NAME})\.(min|max)\(({BOUND})\)', new):
        x, op, y = m.groups()
        if not re.search(rf'(?<![\w.]){re.escape(x)}(?![\w.])', old):
            continue
        if y[0].isdigit():
            import math
            bound = math.prod(map(int, y.split('*')))
            pairs = [(v, bound) for v in sorted({0, bound, bound + 1})]
        elif y != x:
            pairs = itertools.product(range(3), repeat=2)
        else:
            continue
        for a, b in pairs:
            result = (min if op == 'min' else max)(a, b)
            if a != result:
                yield x, m.group(), {x: a, **({y: b} if not y[0].isdigit() else {})}, a, result
                break

    for m in re.finditer(rf'if (({NAME}) \+ ({NAME}) ([<>]=?) ({NAME})) \{{', old):
        expr, x, y, op, z = m.groups()
        rhs = f'{y} {op} {z}'
        if f'if {rhs} {{' not in new or len({x, y, z}) != 3:
            continue
        import operator
        cmp = {'<': operator.lt, '>': operator.gt, '<=': operator.le, '>=': operator.ge}[op]
        for a, b, c in itertools.product(range(3), repeat=3):
            if cmp(a+b, c) != cmp(b, c):
                yield expr, rhs, {x:a, y:b, z:c}, cmp(a+b, c), cmp(b, c)
                break

    for m in re.finditer(r'\b(\w+) as i(8|16|32|64)\b', old):
        x, bits = m.groups()
        target = f'i{bits}'
        rhs = f'{target}::try_from({x}).unwrap_or({target}::MAX)'
        if rhs in new:
            edge = 1 << (int(bits)-1)
            yield m.group(), rhs, {x:edge}, -edge, edge-1


def mine(files):
    for file in files:
        path = file['filename']
        if not path.endswith('.rs') or 'tests' in path.split('/') or path.endswith('/tests.rs'):
            continue
        for hunk in re.split(r'(?m)(?=^@@ )', file.get('patch', '')):
            if not hunk or 'mod tests' in hunk or '#[test]' in hunk:
                continue
            lines = hunk.splitlines()
            old, new = ['\n'.join(s[1:] for s in lines if s.startswith(sign)
                                  and not s[1:].strip().startswith('//')) for sign in '-+']
            for before, after, values, left, right in search(old, new):
                yield dict(path=path, hunk=hunk, before=before, after=after,
                           values=values, left=left, right=right)


if __name__ == '__main__':
    for filename in sys.argv[1:]:
        print(json.dumps(next(mine(json.loads(Path(filename).read_text())), None)))
