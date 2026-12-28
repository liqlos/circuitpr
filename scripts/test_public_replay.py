"""Opt in to Docker to check the search across a real Rust API boundary."""

import json
import os
from pathlib import Path
import tempfile
import unittest

from public_replay import run_replay


@unittest.skipUnless(
    os.environ.get("CIRCUIT_REPLAY_TEST"), "requires Docker and a Rust image"
)
class PublicReachability(unittest.TestCase):
    def test_private_change_requires_a_public_difference(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            sections = []
            for side, op in (("base", "+"), ("head", "-")):
                src = root / side / "src"
                src.mkdir(parents=True)
                (src.parent / "Cargo.toml").write_text(
                    '[package]\nname="boundary"\nversion="0.1.0"\nedition="2021"\n'
                )
                code = f"""pub fn inspect(x: u8) -> u8 {{
    if x == 0 {{ return 0; }}
    if x == 0 {{ return 7 {op} 1; }}
    x
}}
"""
                (src / "lib.rs").write_text(code)
                sections.append(
                    [
                        dict(
                            path="src/lib.rs",
                            source=code,
                            changed=[3],
                            flow=dict(name="inspect", start=1, end=5),
                        )
                    ]
                )
            review = root / "review.json"
            review.write_text(
                json.dumps(
                    dict(
                        base="a" * 40,
                        head="b" * 40,
                        before=sections[0],
                        after=sections[1],
                    )
                )
            )
            out = root / "result.json"
            run_replay(root / "base", root / "head", review, None, out)
            report = json.loads(out.read_text())
            self.assertGreater(report["tried"], 0)
            self.assertNotIn("witness", report)
            self.assertTrue(report["reason"])
