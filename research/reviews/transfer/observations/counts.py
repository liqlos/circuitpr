"""Create a separate overlay that counts children without emitting statement traces."""

import json
from pathlib import Path
import re
import sys


def overlay(live, heads, out, key):
    dest = out / key / "files"
    events = json.loads((live / key / "events.json").read_text())
    roots = {e["id"] for e in events if e["kind"] == "entry"}
    found = set()

    def replace(match):
        exit_tag, number = match.groups()
        if int(number) not in roots:
            return ""
        found.add(int(number))
        op = "leave" if exit_tag else "enter"
        return f"crate::__circuit_counts::{op}({number});"

    for file in {e["file"] for e in events}:
        src = (live / key / "files" / file).read_text()
        text = re.sub(
            r'extern crate std as __cpr; __cpr::eprintln!\("CPR(_EXIT)?:\{\}",(\d+)\);',
            replace,
            src,
        )
        if 'eprintln!("CPR' in text:
            raise ValueError(file)
        path = dest / file
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    if found != roots:
        raise ValueError(key)
    libraries = [a for a in dest.rglob("lib.rs")]
    if not libraries:
        path = Path(events[0]["file"])
        lib = Path(*path.parts[: path.parts.index("src") + 1]) / "lib.rs"
        libraries = [dest / lib]
        libraries[0].write_bytes((heads / key / lib).read_bytes())
    (lib,) = libraries
    code = Path(__file__).with_name("counts.rs").read_text()
    with lib.open("a") as f:
        f.write("\n#[allow(dead_code)] mod __circuit_counts {\n" + code + "}\n")


if __name__ == "__main__":
    live, heads, out = map(Path, sys.argv[1:4])
    for key in sys.argv[4:]:
        overlay(live, heads, out, key)
