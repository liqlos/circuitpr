"""Run in a scratch directory containing numbered .files and .meta GitHub responses."""
import json
import random
from pathlib import Path
from probe import mine

cases = {}
rng = random.Random(45)
for path in sorted(Path('.').glob('*.files')):
    result = next(mine(json.loads(path.read_text())), None)
    if result:
        cases[path.stem] = result

for j in range(6):
    order = list(cases)
    rng.shuffle(order)
    packet = []
    for key in order:
        r = cases[key]
        arm = (list(cases).index(key) + j) % 3
        body = key + ' ' + r['path'] + '\n' + r['hunk']
        if arm:
            values = ', '.join(f'{k}={v}' for k, v in r['values'].items())
            body += '\nLocal integer model only. Caller reachability unknown.\n'
            if arm == 1:
                body += f"{values}. Before {r['before']} gives {r['left']}. After {r['after']} gives {r['right']}."
            else:
                body += (f"{values}\n ├─ before → {r['before']} → {r['left']}"
                         f"\n └─ after  → {r['after']} → {r['right']}")
        packet.append(body)
    Path(f'packet{j}').write_text('\n\n'.join(packet))
Path('cases.json').write_text(json.dumps(cases, indent=2))
