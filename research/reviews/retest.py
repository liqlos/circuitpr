"""Repeat the first study using its frozen text and input-only observation samples."""
import argparse
import hashlib
import itertools
import json
import os
from pathlib import Path
import random
import re
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / "research/reviews"
CACHE = ROOT / ".tools/pr-lab/retest"
OLD = ROOT / ".tools/pr-lab/packets"
HOLDOUT = ROOT / ".tools/pr-lab/holdout"
VIEW_SHAS = (
    "cfe06d47bf49ee8af1d84a7294d7c974c18feb86",
    "b599254609911b51b5a187f0600968c229c613bb",
)
CASES = ("V", "N", "I")
RESIZE = "ratatui-core/src/terminal/resize.rs"
MARKER = "    use crate::terminal::{Terminal, TerminalOptions, Viewport};"


def read_json(path):
    return json.loads(path.read_text())


def sample_indices(n):
    # Selection depends only on input order and count, never observed outputs.
    count = min(8, n)
    return [(2 * i + 1) * n // (2 * count) for i in range(count)]


def viewport_inputs():
    # One input per width, viewport height, and initial cursor row.
    rng = random.Random(614)
    result = []
    for width, height, initial in itertools.product((8, 12), (2, 4), (2, 4)):
        known, live, increment = rng.choice(list(itertools.product(range(height), range(height), (1, 2))))
        result.append((width, height, initial, known, live, increment))
    return result


def run_viewport():
    """Build only the upstream test revisions, with a TestBackend probe added to their tests."""
    CACHE.mkdir(parents=True, exist_ok=True)
    repo = CACHE / "ratatui"
    if not repo.exists():
        subprocess.run(["gh", "repo", "clone", "ratatui/ratatui", str(repo), "--",
                        "--filter=blob:none", "--no-checkout", "--depth=1"], check=True)
    for sha in VIEW_SHAS:
        present = subprocess.run(["git", "-C", str(repo), "cat-file", "-e", sha + "^{commit}"],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if present.returncode:
            subprocess.run(["git", "-C", str(repo), "fetch", "--depth=1", "origin", sha], check=True)
    cases = viewport_inputs()
    tuples = ",\n".join("(%d,%d,%d,%d,%d,%d)" % v for v in cases)
    probe = """
    #[test]
    fn retest_observations() {
        extern crate std;
        for (width, height, initial, known, live, increment) in [
            INPUTS
        ] {
            let mut backend = TestBackend::new(width, 12);
            backend.set_cursor_position(Position { x: 0, y: initial }).unwrap();
            let mut terminal = Terminal::with_options(
                backend, TerminalOptions { viewport: Viewport::Inline(height) }
            ).unwrap();
            terminal.last_known_cursor_pos = Position { x: 0, y: initial + known };
            terminal.backend_mut().set_cursor_position(
                Position { x: 0, y: initial + live }
            ).unwrap();
            terminal.resize(Rect::new(0, 0, width, 12 + increment)).unwrap();
            let first = (terminal.viewport_area.y, terminal.backend().cursor_position().y);
            terminal.resize(Rect::new(0, 0, width, 12 + 2 * increment)).unwrap();
            let second = (terminal.viewport_area.y, terminal.backend().cursor_position().y);
            std::println!("RETEST_V|{width},{height},{initial},{known},{live},{increment}|{},{},{},{}",
                first.0, first.1, second.0, second.1);
        }
    }
""" .replace("INPUTS", tuples)
    outputs = []
    for sha in VIEW_SHAS:
        folder = CACHE / ("viewport-" + sha)
        if not folder.exists():
            folder.mkdir()
            archive = subprocess.Popen(["git", "-C", str(repo), "archive", sha], stdout=subprocess.PIPE)
            try:
                subprocess.run(["tar", "-xf", "-", "-C", str(folder)], stdin=archive.stdout, check=True)
            finally:
                archive.stdout.close()
            if archive.wait():
                raise RuntimeError("git archive failed")
        file = folder / RESIZE
        original = subprocess.check_output(["git", "-C", str(repo), "show", sha + ":" + RESIZE], text=True)
        if original.count(MARKER) != 1:
            raise ValueError("Could not locate the upstream test module")
        file.write_text(original.replace(MARKER, MARKER + "\n" + probe, 1))
        home = CACHE / "home"
        home.mkdir(exist_ok=True)
        env = {
            "PATH": os.environ["PATH"], "HOME": str(home), "LC_ALL": "C",
            "CARGO_HOME": os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")),
            "RUSTUP_HOME": os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup")),
            "CARGO_TARGET_DIR": str(CACHE / "cargo-target"), "CARGO_BUILD_JOBS": "4",
        }
        result = subprocess.run(["cargo", "test", "--locked", "--offline", "-p", "ratatui-core",
                                 "--lib", "retest_observations", "--", "--nocapture"],
                                cwd=folder, env=env, text=True, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT)
        (CACHE / ("viewport-" + sha + ".log")).write_text(result.stdout)
        if result.returncode:
            raise RuntimeError(f"TestBackend failed, inspect {CACHE / ('viewport-' + sha + '.log')}")
        rows = []
        for line in result.stdout.splitlines():
            if "RETEST_V|" in line:
                _, inputs, actual = line.split("|", 2)
                rows.append([list(map(int, inputs.split(","))), list(map(int, actual.split(",")))])
        if [r[0] for r in rows] != [list(x) for x in cases]:
            raise ValueError("Unexpected TestBackend probe output")
        outputs.append(rows)
    result = [[a[0], a[1], b[1]] for a, b in zip(*outputs)]
    (CACHE / "viewport.json").write_text(json.dumps(result, indent=2) + "\n")
    return result


def frozen_bytes(series, name):
    root = {"packets": OLD, "holdout": HOLDOUT}[series]
    if name == "question.txt":
        local = LAB / ("brief.txt" if series == "packets" else "holdout-brief.txt")
    else:
        local = root / ("blind" if name.endswith(".txt") else "") / name
    archive = LAB / "review-inputs.zip"
    if archive.exists():
        with zipfile.ZipFile(archive) as saved:
            return saved.read(f"{series}/{name}")
    return local.read_bytes()


def old_texts():
    key = json.loads(frozen_bytes("packets", "key.json"))
    found = {}
    for packet, tasks in key.items():
        text = frozen_bytes("packets", packet + ".txt").decode()
        matches = list(re.finditer(r"(?m)^## Задача ([1-5])\n\n", text))
        if len(matches) != len(tasks):
            raise ValueError(f"Invalid frozen packet {packet}")
        for index, (case, version, view) in enumerate(tasks):
            if case not in CASES:
                continue
            start = matches[index].end()
            end = matches[index + 1].start() if index + 1 < len(matches) else len(text)
            body = text[start:end].rstrip("\n")
            k = (case, version, ("code", "flow")[view])
            if k in found and found[k] != body:
                raise ValueError(f"Different frozen text for {k}")
            found[k] = body
    if len(found) != len(CASES) * 4:
        raise ValueError("Incomplete frozen texts")
    return found


def observation_panels(viewport):
    if [row[0] for row in viewport] != [list(row) for row in viewport_inputs()]:
        raise ValueError("Viewport observations do not match the selected inputs")
    rows = read_json(LAB / "sequences/results.json")
    args = [r for r in rows if r["case"] == "pr"]
    windows = [r for r in rows if r["case"] == "windows"]
    panels = {case: [[], []] for case in CASES}
    for inputs, before, after in viewport:
        width, height, initial, known, live, inc = inputs
        name = (f"Ширина {width}, высота области {height}, исходный курсор y={initial}, "
                f"сохранённый y={initial + known}, курсор терминала y={initial + live}, "
                f"запрошенные высоты {12 + inc} и {12 + 2 * inc}")
        for version, observed in enumerate((before, after)):
            a, b, c, d = observed
            panels["V"][version].append(f"{name} => область/курсор y после шагов {a}/{b}, {c}/{d}")
    for index in sample_indices(len(args)):
        row = args[index]
        for version, name in enumerate(("before", "after")):
            output = row[name]
            result = "паника" if output.get("panic") else json.dumps(output["args"], ensure_ascii=False)
            panels["N"][version].append(f'{json.dumps(row["input"], ensure_ascii=False)} => {result}')
    for index in sample_indices(len(windows)):
        row = windows[index]
        length, width = row["length"], row["width"]
        for version, name in enumerate(("before", "after")):
            out = row[name]
            hint = (f'len={out["after_first_len"]}' if version == 0
                    else f'size_hint={tuple(out["after_first_hint"])}')
            panels["I"][version].append(
                f"Длина входа {length}, ширина {width}, после одного next: "
                f'{hint}, осталось окон {out["actual_remaining"]}')
    return panels


def build_packets():
    texts = old_texts()
    viewport = read_json(CACHE / "viewport.json")
    panels = observation_panels(viewport)
    brief = (LAB / "retest-brief.txt").read_text().strip()
    offsets = dict(zip(CASES, (0, 3, 5)))
    legends = {
        "V": "y — номер строки от верха терминала. После каждого resize указаны верх области и курсор.",
        "N": "Слева от стрелки входной список аргументов, справа преобразованный список.",
        "I": "len — заявленное точное число. size_hint содержит нижнюю и верхнюю границы, None означает отсутствие верхней границы.",
    }
    key = {}
    (CACHE / "blind").mkdir(parents=True, exist_ok=True)
    for session in range(8):
        order = list(CASES)
        random.Random(1600 + session).shuffle(order)
        name = f"set-{session + 1:02}"
        blocks, entries = [brief], []
        for task, case in enumerate(order, 1):
            condition = (session + offsets[case]) % 8
            version, view, observed = condition // 4, ("code", "flow")[(condition // 2) % 2], bool(condition % 2)
            entries.append([case, version, view, observed])
            text = f"## Задача {task}\n\n{texts[case, version, view]}"
            if observed:
                text += "\n\nНаблюдения на заданных входах\n" + legends[case] + "\n" + "\n".join(panels[case][version])
            blocks.append(text)
        key[name] = entries
        (CACHE / "blind" / (name + ".txt")).write_text("\n\n".join(blocks) + "\n")
    for case in CASES:
        conditions = {(v, view, obs) for rows in key.values() for c, v, view, obs in rows if c == case}
        if len(conditions) != 8:
            raise ValueError(f"Unbalanced case {case}")
    (CACHE / "key.json").write_text(json.dumps(key, indent=2) + "\n")
    (CACHE / "panels.json").write_text(json.dumps(panels, ensure_ascii=False, indent=2) + "\n")
    return key


def archive_inputs():
    destination = LAB / "review-inputs.zip"
    contents = {
        "packets/question.txt": frozen_bytes("packets", "question.txt"),
        "packets/key.json": frozen_bytes("packets", "key.json"),
        "holdout/question.txt": frozen_bytes("holdout", "question.txt"),
        "holdout/key.json": frozen_bytes("holdout", "key.json"),
        "retest/question.txt": (LAB / "retest-brief.txt").read_bytes(),
        "retest/key.json": (CACHE / "key.json").read_bytes(),
    }
    for label in ("packets", "holdout", "retest"):
        for i in range(1, 9):
            filename = f"set-{i:02}.txt"
            contents[f"{label}/{filename}"] = ((CACHE / "blind" / filename).read_bytes()
                                               if label == "retest" else frozen_bytes(label, filename))
    with zipfile.ZipFile(destination, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for name, data in sorted(contents.items()):
            info = zipfile.ZipInfo(name, date_time=(2026, 12, 27, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o100644 << 16
            archive.writestr(info, data, compresslevel=9)
    with zipfile.ZipFile(destination) as archive:
        if archive.testzip() or any(archive.read(name) != data for name, data in contents.items()):
            raise ValueError("Archive verification failed")
    return destination


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rebuild-viewport", action="store_true",
                        help="run the native TestBackend probe on both pinned revisions")
    args = parser.parse_args()
    if args.rebuild_viewport or not (CACHE / "viewport.json").exists():
        run_viewport()
    key = build_packets()
    archive = archive_inputs()
    print(f"{len(key)} packets, {sum(map(len, key.values()))} judgments")
    print(f"Blind packets: {CACHE / 'blind'}")
    print(f"Key: {CACHE / 'key.json'}")
    print(f"Archive: {archive} ({archive.stat().st_size} bytes, sha256 {hashlib.sha256(archive.read_bytes()).hexdigest()})")


if __name__ == "__main__":
    main()
