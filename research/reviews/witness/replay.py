"""Replay the numeric projections from probe.py using only primitive Rust operations."""
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from probe import mine


def checks(r):
    left, right = r['before'], r['after']
    # Substitute independent observations. Never pass identifiers or calls from a PR to rustc.
    for key, value in sorted(r['values'].items(), key=lambda pair: -len(pair[0])):
        left, right = [re.sub(r'(?<!\w)' + re.escape(key) + r'(?!\w)', str(value), s)
                       for s in (left, right)]
    if m := re.fullmatch(r'(\d+) as i(8|16|32|64)', left):
        n, bits = m.groups()
        left = f'{n}u{bits} as i{bits}'
        right = f'i{bits}::try_from({n}u{bits}).unwrap_or(i{bits}::MAX)'
    elif m := re.fullmatch(r'(\d+)\.(min|max)\(([\d *]+)\)', right):
        n, op, bound = m.groups()
        assert n == left
        left = f'{n}usize'
        right = f'{left}.{op}({bound})'
    elif not (re.fullmatch(r'\d+ \+ \d+ [<>]=? \d+', left)
              and re.fullmatch(r'\d+ [<>]=? \d+', right)):
        raise ValueError('Unsupported projection')
    return [f'assert_eq!({expr}, {str(expected).lower()});'
            for expr, expected in [(left, r['left']), (right, r['right'])]]


if __name__ == '__main__':
    lines = []
    for filename in sys.argv[1:]:
        r = next(mine(json.loads(Path(filename).read_text())), None)
        if r:
            lines.extend(checks(r))
    if not lines:
        sys.exit('No projections')
    with tempfile.TemporaryDirectory() as directory:
        source = Path(directory) / 'check.rs'
        source.write_text('fn main() {\n' + '\n'.join(lines) + '\n}')
        binary = source.with_suffix('')
        subprocess.run(['rustc', '--edition=2021', source, '-o', binary], check=True)
        subprocess.run([binary], check=True)
    print(f'{len(lines)//2} local pairs replayed')
