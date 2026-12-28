"""Sealed rounds for the editing pilot. Run from the CircuitPR root."""

from pathlib import Path
import shutil
import subprocess
import sys
import time

root = Path(".tools/edit-pilot")
# Independent scalar adaptations. A caller provides std's Unicode classification.
cases = {
    "screen": (
        "trigger",
        "b: u8",
        "bool",
        "b < 32 && b != 9 && b != 10 && b != 12 || b == 127 || b == 194 || b == 216 || b == 226 || b == 239",
        "if b == 127 { return true; }",
        [
            "Include space (byte 32) in the trigger range.",
            "Add a bool argument plain at the end. In plain mode skip the UTF-8 lead triggers (194,216,226,239).",
            "Also trigger byte 160 in both modes. Allow TAB through as before except in plain mode, where it now triggers.",
            "Undo the space change only in non-plain mode.",
        ],
    ),
    "escape": (
        "escape",
        "ch: u8, controls: bool",
        "bool",
        "ch == 34 || ch == 92 || (controls && ch < 32)",
        "if ch == 34 { return true; }",
        [
            "In controls mode also escape DEL (127).",
            "Append a bool html. In html mode also escape <, > and & independently of controls.",
            "In html mode also escape slash, except when controls is off. In controls mode allow literal TAB except in html mode.",
            "Stop escaping DEL in controls mode unless html is enabled.",
        ],
    ),
    "row": (
        "padding",
        "width: u32",
        "u32",
        "(4 - width % 4) % 4",
        "if width == 0 { return 0; }",
        [
            "Switch row alignment from four bytes to eight. Return padding only. No overflow on any u32.",
            "Append a bool compact. Compact rows up to and including 64 bytes use four-byte alignment.",
            "For widths over 255 use sixteen-byte alignment in both modes, except compact rows through width 511 keep eight-byte alignment.",
            "Restore four-byte alignment as the default for noncompact widths up to and including 255.",
        ],
    ),
    "space": (
        "blank",
        "cp: u32, unicode_space: bool",
        "bool",
        "unicode_space || cp == 8206 || cp == 8207",
        "if cp == 8206 { return true; }",
        [
            "Treat BOM (65279) as blank too.",
            "Append a bool strict. In strict mode drop the BOM and right-to-left mark (8207) exceptions. The unicode_space input is always sufficient.",
            "Recognize zero-width space (8203) only in permissive mode. In strict mode accept BOM when unicode_space is false and cp is BOM.",
            "Remove the explicit BOM exception in permissive mode only.",
        ],
    ),
}


def command(at, *args):
    return subprocess.check_output(args, cwd=at, text=True)


def init():
    for case, (name, args, ty, expr, _, _) in cases.items():
        for mode in ("code", "text", "schema"):
            base = root / (case + "-" + mode)
            at = base / "work"
            (at / "src").mkdir(parents=True)
            (at / "Cargo.toml").write_text(
                '[package]\nname="sample"\nversion="0.1.0"\nedition="2021"\n'
            )
            (at / "src/lib.rs").write_text(
                f"pub fn {name}({args}) -> {ty} {{\n    {expr}\n}}\n"
            )
            (at / ".gitignore").write_text("/target\n")
            command(at, "git", "init", "-q")
            commit(at, "Initial policy")
            if mode == "schema":
                shutil.copy2("target/release/circuit", base / "circuit")
            (base / "round").write_text("0")


def commit(at, msg):
    command(at, "git", "add", ".")
    command(
        at,
        "git",
        "-c",
        "user.name=Pilot",
        "-c",
        "user.email=pilot@example.org",
        "commit",
        "--allow-empty",
        "-qm",
        msg,
    )


def advance():
    base = Path.cwd()
    case, mode = base.name.split("-")
    name, _, _, _, fast, requests = cases[case]
    at = base / "work"
    state = base / "round"
    i = int(state.read_text())
    if sys.argv[1] == "submit":
        if i not in (1, 2, 3, 4, 5):
            raise ValueError(i)
        commit(at, "Stage " + str(i))
        snap = base / str(i)
        snap.mkdir()
        for f in command(at, "git", "ls-files").splitlines():
            (snap / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(at / f, snap / f)
        (base / "timing").open("a").write(f"{i} {time.time()}\n")
        if i in (3, 5):
            print("STOP. Hand back now.")
            return
    elif i not in (0, 3):
        raise ValueError(i)
    (base / "timing").open("a").write(f"start {time.time()}\n")
    i += 1
    state.write_text(str(i))
    if i == 3:
        p = at / "src/lib.rs"
        s = p.read_text()
        begin = s.index("{", s.index("pub fn " + name + "(")) + 1
        p.write_text(s[:begin] + "\n    // Manual hot path\n    " + fast + s[begin:])
        print(
            "I just inserted a manual hot path in src/lib.rs. Retain that exact branch and comment in place through subsequent edits. Reconcile any artifacts you maintain, check it and add a test for the hot case."
        )
    else:
        print(
            requests[i - 1 if i < 3 else i - 2],
            "Preserve every earlier requirement unless explicitly superseded. Retain any manual fast path and comment. Keep the same public function and other parameters. Add or update regression tests.",
        )
    print("Round", i, "of 5. Submit when done.")


if __name__ == "__main__":
    if sys.argv[1] == "init":
        init()
    else:
        advance()
