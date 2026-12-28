"""Differential execution with per-input coverage at public API boundaries."""

import json
import os
from pathlib import Path
import subprocess

from build import run


def client(calls):
    arms = []
    for i, call in enumerate(calls):
        arms.append(f"{i} => observe(|| {call}),")
    return (
        """use std::fmt::Debug;
unsafe extern "C" { fn __llvm_profile_dump() -> i32; }

fn observe<T: Debug>(f: impl FnOnce() -> T) {
    std::panic::set_hook(Box::new(|_| {}));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    assert_eq!(unsafe { __llvm_profile_dump() }, 0);
    match result {
        Ok(v) => std::fs::write("outcome", format!("returned {v:?}")).unwrap(),
        Err(_) => std::fs::write("outcome", "panic panic").unwrap(),
    }
}
fn main() {
    match std::env::args().nth(1).unwrap().parse::<usize>().unwrap() {
"""
        + "\n".join("        " + a for a in arms)
        + """
        _ => unreachable!(),
    }
}
"""
    )


def execute(lib, i):
    profile = lib.out / "one.profraw"
    profile.unlink(missing_ok=True)
    outcome = lib.out / "outcome"
    outcome.unlink(missing_ok=True)
    p = subprocess.run(
        [lib.out / "client", str(i)],
        cwd=lib.out,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        env=dict(os.environ, LLVM_PROFILE_FILE=str(profile)),
    )
    if p.returncode or not profile.is_file() or not outcome.is_file():
        return None
    kind, _, value = outcome.read_text().partition(" ")
    if kind in ("returned", "panic") and value.strip():
        return kind, value


def reached(lib, sections, tools):
    merged = lib.out / "one.profdata"
    run([tools / "llvm-profdata", "merge", "-sparse", lib.out / "one.profraw", "-o", merged])
    data = json.loads(
        run(
            [
                tools / "llvm-cov",
                "export",
                "-instr-profile=" + str(merged),
                lib.out / "client",
                "-skip-expansions",
            ]
        )
    )
    for s in sections:
        flow = s["flow"]
        for func in data["data"][0]["functions"]:
            if not func["count"] or not func["regions"]:
                continue
            line, _, _, _, hits, file_id, *_ = func["regions"][0]
            path = Path(func["filenames"][file_id])
            if hits and path.resolve() == (lib.root / s["path"]).resolve() and line == flow["start"]:
                return dict(path=s["path"], line=line, symbol=flow["name"])


def compare(libs, proposals, pairs, report):
    tools = (
        Path(run(["rustc", "--print", "sysroot"]).strip()) / "lib/rustlib" / report["target"] / "bin"
    )
    for calls in proposals:
        if not calls:
            continue
        source = Path("client.rs")
        source.write_text(client(calls))
        if any(
            subprocess.run(
                [*lib.link, source, "-o", lib.out / "client"], capture_output=True
            ).returncode
            for lib in libs
        ):
            continue
        control = None
        witness = None
        for i, call in enumerate(calls):
            report["tried"] += 1
            first = [execute(lib, i) for lib in libs]
            if not all(first):
                continue
            if first[0] == first[1] and (control or first[0][0] != "returned"):
                continue
            hits = [reached(lib, sections, tools) for lib, sections in zip(libs, zip(*pairs))]
            if not all(hits) or not any(
                all(
                    h["path"] == s["path"]
                    and h["line"] == s["flow"]["start"]
                    and h["symbol"] == s["flow"]["name"]
                    for h, s in zip(hits, pair)
                )
                for pair in pairs
            ):
                continue
            if first != [execute(lib, i) for lib in libs]:
                continue
            if hits != [reached(lib, sections, tools) for lib, sections in zip(libs, zip(*pairs))]:
                continue
            if first[0] == first[1]:
                control = dict(call=call, value=first[0][1])
            elif not witness:
                before, after = [dict(anchor, kind=k, value=v) for anchor, (k, v) in zip(hits, first)]
                witness = dict(
                    call=call,
                    before=before,
                    after=after,
                    program='fn main() {\n    println!("{:?}", ' + call + ");\n}",
                )
            if witness and control:
                if all(o["kind"] == "returned" for o in (witness["before"], witness["after"])):
                    witness["control"] = control
                return witness
        if witness:
            return witness
