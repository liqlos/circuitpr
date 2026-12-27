"""Build balanced, blind code/flow × observation review packets. No network access."""
import argparse
import csv
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / "research/reviews"
CACHE = ROOT / ".tools/pr-lab/holdout"
BIN = Path(os.environ.get("CIRCUIT_BIN", ROOT / "target/debug/circuit")).resolve()
VERSIONS = ("review", "fixed")
CASES = {
    "Q": {
        "repo": "apache/datafusion", "pr": 28780,
        "sha": ["9ebc2891e8028b2ec99147628027cefe7c73abbe", "e8a83fa47e19757525c58cc33c02bd9b6f77ab2c"],
        "title": "SQL aggregate statistics",
        "contract": "A SQL aggregate may be replaced by a literal when the column statistics justify it. An empty set of non-null inputs has a null SUM. If the available information cannot justify substitution, the method declines it. The adapters cover Int64 and Float64, exact/inexact/absent statistics, and column or cast expressions. In observations, f+0 and f-0 are the two floating zero values; f+2 and f-2 are floating values. Floating outputs show IEEE-754 bits in hexadecimal. A decline means no substitution.",
        "upstream": "datafusion/functions-aggregate/src/sum.rs",
        "limitation": "The upstream method is shown with the minimal type adapters from query/harness.rs. Selected adapter methods are also shown. This is not a full DataFusion build.",
        "signature": "A zero-valued sum and unknown non-null count cannot justify a literal, including negative floating zero. Reviewed returns a literal for Exact(Float64(-0.0)) with unknown counts. Fixed declines. Require the reason to connect signed zero and unknown counts to an unjustified literal.",
    },
    "B": {
        "repo": "iced-rs/iced", "pr": 2793,
        "sha": ["7979125ed793918dd4a0e5a1ddec8d17bffbd5bf", "f62529747570144eb3e4822dde514d46a65b86ee"],
        "title": "Text input redraw",
        "contract": "A text input handles redraw according to focus and cursor state. When its window is focused, it reports the input-method position for the cursor or selection. Cursor blinking is scheduled for an insertion cursor. The supplied adapter maps a selection to its start in document order.",
        "upstream": "widget/src/text_input.rs",
        "limitation": "The redraw branch is extracted from the upstream event handler and wrapped in a method. Cursor, focus and shell are small adapters from browser/main.rs. Native window behavior is outside the experiment.",
        "signature": "With a focused window and a selection, reviewed does not request the input-method position; fixed requests it, using the lower selection endpoint. Require the missing request, not a blink-only complaint.",
    },
    "E": {
        "repo": "astral-sh/ruff", "pr": 32041,
        "sha": ["46bff5f945dcf38512c5f75f9a01b37de29d40ed", "e54f9c6844d16d3f2edbbede53f4c3d7c44553eb"],
        "title": "Notebook cell classification",
        "contract": "Classify notebook cells that need IPython magic handling instead of ordinary Python syntax. A cell may contain whitespace, Python statements, line automagics or cell magics. The classifier receives an iterator of source lines and returns a boolean.",
        "upstream": "crates/ruff_notebook/src/cell.rs",
        "limitation": "The upstream method is shown in its original file. The native probe uses a minimal Line adapter and LF input. It does not parse notebook JSON.",
        "signature": "A leading empty/whitespace line before an automagic such as newline then pip install requests must still classify as magic. Reviewed returns false; fixed returns true. Require leading whitespace and a supported magic, not arbitrary Python.",
    },
    "P": {
        "repo": "dimforge/rapier", "pr": 114,
        "sha": ["f79dcf981e69c70910708839e448d86b003d1d11", "5e7eedc3fdf74b49ecd999b003570bf352ee3f11"],
        "title": "Contact constraint",
        "contract": "Compute the normal constraint right-hand side from relative velocity, contact normal, restitution, distance and inverse timestep. Restitution applies to bouncing contacts. Add nonnegative separation times inverse timestep to the normal term. The adapters use two-component f32 vectors.",
        "upstream": "src/dynamics/solver/velocity_constraint.rs",
        "limitation": "The contact right-hand side and is_bouncy method are extracted into review.rs/fixed.rs. Vector and contact types are adapters. The full solver, SIMD and physical reachability are not checked.",
        "signature": "A bouncing contact with positive separation must include separation * inverse timestep. Reviewed omits it on the bouncing branch; fixed includes it. Require both the bounce condition and missing separation term.",
    },
    "D": {
        "repo": "embassy-rs/embassy", "pr": 7287,
        "sha": ["2d2e026e2fb8f51498b19e7f06ae4f566a4e244e", "c88895b6bb1bedf7294f71fbbc8a7c0238a843f7"],
        "title": "LCD frequency selection",
        "contract": "Select a prescaler and divider giving the smallest attainable integer frame rate at or above the target. Candidate rates use clock / ((1 << prescaler) * (divider + 16)) / duty. The experiment considers prescaler 0 through 15 and divider 0 through 14, with positive ordinary inputs. A result is None or (prescaler, divider, rate).",
        "upstream": "embassy-stm32/src/lcd.rs",
        "limitation": "The frequency-selection portion of Lcd::new is wrapped in a pure function, using the original statements. The reviewed version also contains its upstream helper. No hardware or register access occurs.",
        "signature": "The reviewed previous_power_of_two computes next_power_of_two - 1 for nonpowers, e.g. 5 -> 7, which breaks the divider selection. Fixed selects via checked_ilog2. Require a concrete frequency case violating the minimal achievable rate or an explicit helper counterexample tied to selection.",
    },
}


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def strip_comments(text):
    """Replace Rust comments with spaces, preserving line numbers and strings."""
    out = list(text)
    i = 0
    while i < len(text):
        if text.startswith("//", i):
            end = text.find("\n", i)
            end = len(text) if end < 0 else end
            out[i:end] = " " * (end - i)
            i = end
        elif text.startswith("/*", i):
            start = i
            i += 2
            depth = 1
            while i < len(text) and depth:
                if text.startswith("/*", i):
                    depth += 1
                    i += 2
                elif text.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
            if depth:
                raise ValueError("Unclosed Rust comment")
            for j in range(start, i):
                if text[j] != "\n":
                    out[j] = " "
        else:
            raw = re.match(r'(?:br|cr|r)(#*)"', text[i:])
            char = re.match(r"'(?:\\.|[^'\\\n])'", text[i:])
            if raw:
                ending = '"' + raw.group(1)
                end = text.find(ending, i + raw.end())
                if end < 0:
                    raise ValueError("Unclosed raw Rust string")
                i = end + len(ending)
            elif char:
                i += char.end()
            elif text[i] == '"':
                i += 1
                while i < len(text):
                    if text[i] == "\\":
                        i += 2
                    elif text[i] == '"':
                        i += 1
                        break
                    else:
                        i += 1
            else:
                i += 1
    return "".join(out)


def module(path):
    spec = importlib.util.spec_from_file_location("probe", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    return path


def setup(case, version):
    """Return ordered (file, selector, provenance) for both presentations."""
    root = CACHE / "source" / case / VERSIONS[version]
    root.mkdir(parents=True, exist_ok=True)
    targets = []

    def add(name, text, selectors, origin):
        path = root / name
        clean = strip_comments(text)
        if clean.count("\n") != text.count("\n"):
            raise ValueError("Line numbers changed")
        write(path, clean)
        for selector in selectors:
            targets.append((name, selector, origin[selector] if isinstance(origin, dict) else origin))

    label = VERSIONS[version]
    if case == "Q":
        q = module(LAB / "query/run.py")
        add("upstream.rs", q.source(label), ["Sum::value_from_stats"], CASES[case]["upstream"])
        add("adapters.rs", (LAB / "query/harness.rs").read_text().split("struct Sum;")[0],
            ["ScalarValue::eq", "ScalarValue::normalize", "normalize_float",
             "ScalarValue::is_null", "ScalarValue::data_type", "ScalarValue::new_zero",
             "ScalarValue::cast_to", "Precision::cast_to_sum_type",
             "Column::index", "CastExpr::expr", "CastExpr::cast_type", "Expr::downcast_ref"],
            "query/harness.rs (experiment adapters)")
    elif case == "B":
        b = module(LAB / "browser/run.py")
        sha, _ = b.REVISIONS[label]
        if not (b.CACHE / (sha + ".rs")).exists():
            raise FileNotFoundError(f"{b.CACHE}; first run python3 research/reviews/browser/run.py --verify-source")
        b.verify_source(label, False)
        add("branch.rs", (LAB / "browser" / (label + ".rs")).read_text(),
            ["TextInput::redraw"], CASES[case]["upstream"] + " (wrapped upstream branch)")
        adapters = (LAB / "browser/main.rs").read_text().split("mod review {")[0]
        add("adapters.rs", adapters, ["Cursor::state", "TextInput::input_method",
            "Shell::request_redraw_at", "Shell::request_input_method"],
            "browser/main.rs (experiment adapters)")
    elif case == "E":
        e = module(LAB / "editor/run.py")
        add("upstream.rs", e.source(label, True), ["Cell::is_magic_cell"], CASES[case]["upstream"])
    elif case == "P":
        p = module(LAB / "engine/run.py")
        sha, expected = p.REVS[label]
        for file, _ in [(p.VELOCITY, expected), (p.CONTACT, p.CONTACT_HASH)]:
            cached = p.CACHE / (sha + "-" + file.replace("/", "_"))
            if not cached.exists():
                raise FileNotFoundError(f"{cached}; first run python3 research/reviews/engine/run.py")
        velocity = p.source(sha, p.VELOCITY, expected, False)
        contact = p.source(sha, p.CONTACT, p.CONTACT_HASH, False)
        if p.render(velocity, contact) != (LAB / "engine" / (label + ".rs")).read_text():
            raise ValueError("Contact wrapper differs from pinned upstream statements")
        add("contact.rs", (LAB / "engine" / (label + ".rs")).read_text(),
            ["contact_rhs", "SolverContact::is_bouncy", "Vector::dot", "Vector::sub"],
            {"contact_rhs": CASES[case]["upstream"] + "#VelocityConstraint::generate (wrapped statements)",
             "SolverContact::is_bouncy": "src/geometry/contact_pair.rs#SolverContact::is_bouncy",
             "Vector::dot": "engine/" + label + ".rs (experiment adapter)",
             "Vector::sub": "engine/" + label + ".rs (experiment adapter)"})
    elif case == "D":
        d = module(LAB / "device/run.py")
        sha, expected = d.VERSIONS["reviewed" if version == 0 else "fixed"]
        source = d.source(sha, expected)
        # This branch is only entered after verifying the local cache exists.
        helper = d.block(source, "fn previous_power_of_two(") if version == 0 else ""
        fragment = "fn choose(lcd_clk: Hertz, config: Config, duty_divider: u32) -> Option<(u32, u32, u32)> {\n"
        fragment += d.selection(source)
        fragment += "\nif best_fps_match == u32::MAX || ps > 0xF { None } else { Some((ps, div, best_fps_match)) }\n}\n"
        add("selection.rs", helper + "\n" + fragment,
            ["choose"] + (["previous_power_of_two"] if helper else []),
            CASES[case]["upstream"] + " (wrapped selection and return adapter)")
    return root, targets


def signature(source, start):
    """Source lines through the opening brace of a selected function."""
    lines = source.splitlines()
    result = []
    for line in lines[start - 1:]:
        result.append(line)
        if "{" in line:
            break
    return "\n".join(result)


LABELS = {
    "if": "If", "else": "Else", "match": "Match", "arm": "Arm", "loop": "Loop",
    "return": "Return", "break": "Break", "continue": "Continue", "value": "Result",
    "let": "Let", "call": "Call", "assign": "Assign", "opaque": "Operation",
    "closure": "Closure", "try": "Propagate ?", "block": "Block",
}


def flow_lines(steps, depth=0):
    lines = []
    for step in steps:
        label = LABELS.get(step["kind"], step["kind"])
        lines.append("  " * depth + f'{step["start"]}  {label} {step["text"]}'.rstrip())
        lines.extend(flow_lines(step["children"], depth + 1))
    return lines


def presentations(case, version):
    root, targets = setup(case, version)
    cmd = [str(BIN), "-C", str(root), "flow", "--json"]
    for file, selector, _ in targets:
        cmd += ["--entry", file + "#" + selector]
    reading = json.loads(subprocess.check_output(cmd))
    sections = reading["after"]
    if len(sections) != len(targets):
        raise ValueError("Missing extracted function")
    code, flow, manifest = [], [], []
    for i, (section, (file, selector, origin)) in enumerate(zip(sections, targets), 1):
        f = section["flow"]
        source = (root / file).read_text()
        src_lines = section["source"].splitlines()
        lines = [f'{f["start"] + n}  {line.rstrip()}' for n, line in enumerate(src_lines)]
        header = signature(source, f["start"])
        header_lines = [f'{f["start"] + n}  {line.rstrip()}' for n, line in enumerate(header.splitlines())]
        code.append(f"Part {i}\n" + "\n".join(lines))
        flow.append(f"Part {i}\n" + "\n".join(header_lines + flow_lines(f["steps"])))
        manifest.append({"file": str((root / file).relative_to(ROOT)), "selector": selector,
                         "origin": origin, "start": f["start"], "end": f["end"],
                         "source_sha256": digest(source), "section_sha256": digest(section["source"])})
    return ["\n\n".join(code), "\n\n".join(flow)], manifest


def evenly_sample(rows, size=8):
    """Sample only by input order and length, never by observed result."""
    if len(rows) <= size:
        return rows
    # Fixed pseudorandom indices, sorted to preserve original input order.
    return [rows[i] for i in sorted(random.Random(721).sample(range(len(rows)), size))]


def read_tsv(path):
    with path.open(newline="") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def rustc():
    root = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    return str(Path(root) / "bin/rustc")


def compile_probe(program):
    path = CACHE / "probe"
    path.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path) as tmp:
        folder = Path(tmp)
        src, exe = folder / "main.rs", folder / "probe"
        src.write_text(program)
        env = {"PATH": os.defpath, "HOME": tmp, "TMPDIR": tmp, "LC_ALL": "C"}
        subprocess.run([rustc(), "--edition=2024", "-C", "overflow-checks=yes", str(src), "-o", str(exe)],
                       check=True, env=env, cwd=tmp, capture_output=True, timeout=60)
        return subprocess.check_output([str(exe)], env=env, cwd=tmp, text=True, timeout=20)


def observations():
    result = {}
    rows = read_tsv(LAB / "query/results.tsv")
    result["Q"] = [(f"value={r['value']}, rows={r['rows']}, nulls={r['nulls']}, distinct={r['distinct']}",
                    r["review"], r["fixed"]) for r in rows]
    rows = read_tsv(LAB / "browser/results.tsv")
    inputs = ["focus absent, cursor index 2", "window unfocused, selection 1..4",
              "window focused, index 2", "window focused, selection 1..4",
              "window focused, selection 4..1"]
    if len(rows) != len(inputs):
        raise ValueError("Browser input count changed")
    result["B"] = [(inp, f"IME={r['review_ime']}, redraw={r['review_redraw']}",
                    f"IME={r['fixed_ime']}, redraw={r['fixed_redraw']}")
                   for inp, r in zip(inputs, rows)]
    rows = read_tsv(LAB / "editor/results.tsv")
    inputs = ["\npip install requests", "  \n\n  pip install requests", "\n%%bash\necho hello",
              "%%time\nx = 1", "x = 1\n%%bash", "\ncolors = 6", "pip install requests", "\n  \n"]
    if len(rows) != len(inputs):
        raise ValueError("Editor input count changed")
    result["E"] = [(json.dumps(inp), r["review"], r["fixed"]) for inp, r in zip(inputs, rows)]

    # Generate actual outputs using the exact local experiment wrappers.
    a = json.dumps(str(LAB / "engine/review.rs"))
    b = json.dumps(str(LAB / "engine/fixed.rs"))
    program = f"""
#[path={a}] mod a;
#[path={b}] mod b;
fn main() {{
    for velocity in [-8.0_f32, -4.0, -1.0, 0.0, 1.0] {{
        for dist in [-0.25_f32, 0.0, 0.125, 0.25] {{
            for restitution in [0.0_f32, 0.5, 1.0] {{
                for impulse in [0.0_f32, 1.0] {{
                    let x = a::SolverContact {{dist, restitution, data:a::ContactData {{impulse}}}};
                    let y = b::SolverContact {{dist, restitution, data:b::ContactData {{impulse}}}};
                    let p = a::contact_rhs(&x,a::Vector(velocity,0.0),a::Vector(0.0,0.0),a::Vector(1.0,0.0),8.0);
                    let q = b::contact_rhs(&y,b::Vector(velocity,0.0),b::Vector(0.0,0.0),b::Vector(1.0,0.0),8.0);
                    println!("velocity={{velocity}}, distance={{dist}}, restitution={{restitution}}, impulse={{impulse}}, normal=(1,0), other=(0,0), inv_dt=8\\t{{p}}\\t{{q}}");
                }}
            }}
        }}
    }}
}}
"""
    result["P"] = [tuple(line.split("\t")) for line in compile_probe(program).splitlines()]

    d = module(LAB / "device/run.py")
    chunks = []
    for label in ("reviewed", "fixed"):
        sha, expected = d.VERSIONS[label]
        cache = d.CACHE / f"lcd-{sha}.rs"
        if not cache.exists():
            raise FileNotFoundError(f"{cache}; first run python3 research/reviews/device/run.py")
        source = d.source(sha, expected)
        if label == "reviewed":
            chunks.append(d.block(source, "fn previous_power_of_two("))
        chunks.append(f"fn {label}(lcd_clk: Hertz, config: Config, duty_divider: u32) -> Option<(u32,u32,u32)> {{\n"
                      + d.selection(source)
                      + "\nif best_fps_match == u32::MAX || ps > 0xF { None } else { Some((ps,div,best_fps_match)) }\n}\n")
    program = "struct Hertz(u32); struct Config {target_fps:Hertz}\n" + "\n".join(chunks) + """
fn main() {
    for target in 20..=64 {
        for duty in [1,2,3,4,8] {
            let a=reviewed(Hertz(32768),Config{target_fps:Hertz(target)},duty);
            let b=fixed(Hertz(32768),Config{target_fps:Hertz(target)},duty);
            println!("clock=32768, target={target}, duty={duty}\\t{a:?}\\t{b:?}");
        }
    }
}
"""
    result["D"] = [tuple(line.split("\t")) for line in compile_probe(program).splitlines()]
    return {k: evenly_sample(v) for k, v in result.items()}


def build():
    traces = observations()
    content, catalog = {}, {}
    for case, meta in CASES.items():
        catalog[case] = {**meta, "url": f'https://github.com/{meta["repo"]}/pull/{meta["pr"]}',
                         "versions": {}}
        for version in range(2):
            views, files = presentations(case, version)
            content[case, version] = views
            catalog[case]["versions"][VERSIONS[version]] = {
                "sha": meta["sha"][version], "sections": files}
    # Eight sessions cover all 2 × 2 × 2 conditions once per case.
    # Different rotations and shuffled task orders avoid fixed case/arm positions.
    key = {}
    prompt = (LAB / "holdout-brief.txt").read_text().strip()
    offsets = dict(zip(CASES, [0, 3, 5, 6, 1]))
    for session in range(8):
        order = list(CASES)
        random.Random(90210 + session).shuffle(order)
        name = f"set-{session + 1:02}"
        entries, packet = [], [prompt]
        for task, case in enumerate(order, 1):
            condition = (session + offsets[case]) % 8
            version, view, observed = condition // 4, (condition // 2) % 2, condition % 2
            entries.append({"task": task, "case": case, "version": VERSIONS[version],
                            "view": ("code", "flow")[view], "observations": bool(observed)})
            item = f'## Task {task}\n\nContract\n{CASES[case]["contract"]}\n\nImplementation\n{content[case, version][view]}'
            if observed:
                col = ("review", "fixed")[version]
                table = [f"{row[0]} => {row[version + 1]}" for row in traces[case]]
                item += "\n\nObserved executions\n" + "\n".join(table)
            packet.append(item)
        key[name] = entries
        write(CACHE / "blind" / (name + ".txt"), "\n\n".join(packet) + "\n")
    for case in CASES:
        actual = {(e["version"], e["view"], e["observations"])
                  for entries in key.values() for e in entries if e["case"] == case}
        if len(actual) != 8:
            raise ValueError(f"Unbalanced conditions for {case}")
    write(CACHE / "key.json", json.dumps(key, indent=2) + "\n")
    write(CACHE / "catalog.json", json.dumps(catalog, indent=2) + "\n")
    write(CACHE / "sampled-observations.json", json.dumps(traces, indent=2) + "\n")
    print(f"{len(key)} packets, {sum(map(len,key.values()))} judgments")
    print(f"Blind packets: {CACHE / 'blind'}")
    print(f"Private key and gallery metadata: {CACHE / 'key.json'}, {CACHE / 'catalog.json'}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.parse_args()
    build()
