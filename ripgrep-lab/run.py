"""Rebuild both ripgrep revisions, then compare their observable behavior. Unix only."""

import itertools
import os
import platform
import re
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent
os.chdir(ROOT)
W = ROOT / "work"
W.mkdir(exist_ok=True)
REVS = {
    "base": "5cc1d69c51d154b135e2581fbee8908ae306c9e3",
    "head": "41d3959a80570725e8c7ac887099721718ee4bc4",
}
FILES = {
    "rust": "rust-lang/rust/contents/.gitignore?ref=087137af9877bea8fb2762d1d50d3930e220acb5",
    "vs": "github/gitignore/contents/VisualStudio.gitignore?ref=2dd7806f98e9d52e8568c52afe126c0721f38dcf",
}
ISSUE = r"*[\<\>\:\"\/\\\|\?\*]*"
os.environ.update(CARGO_PROFILE_RELEASE_DEBUG="0", CARGO_BUILD_JOBS="5")
os.environ.pop("RIPGREP_CONFIG_PATH", None)


def get(url, dest):
    if not dest.is_file():
        data = subprocess.check_output(
            [
                "gh",
                "api",
                "repos/" + url,
                "-H",
                "Accept: application/vnd.github.raw+json",
            ]
        )
        dest.write_bytes(data)


def prepare(side):
    """Keep the unmodified source for upstream tests, rg and the native matcher."""
    root = W / side
    if not (root / "Cargo.toml").exists():
        archive = W / (side + ".tar.gz")
        if not archive.exists():
            with archive.open("wb") as out:
                subprocess.run(
                    ["gh", "api", "repos/BurntSushi/ripgrep/tarball/" + REVS[side]],
                    stdout=out,
                    check=True,
                )
        root.mkdir(exist_ok=True)
        subprocess.run(
            ["tar", "-xzf", archive, "-C", root, "--strip-components=1"], check=True
        )
    with (W / (side + "-build.log")).open("w") as log:
        for args in [["build", "-p", "ripgrep"], ["test", "--lib"]]:
            subprocess.run(
                [
                    "cargo",
                    args[0],
                    "--release",
                    "--locked",
                    "-p",
                    "globset",
                    "-p",
                    "ignore",
                    *args[1:],
                ],
                cwd=root,
                stdout=log,
                stderr=subprocess.STDOUT,
                check=True,
            )
    # Observation point after gitignore normalization, before GlobSet selects its strategy.
    # The trace is collected in a separate source copy. No edits to the tested binaries.
    aux = W / ("probe-" + side)
    aux.mkdir(exist_ok=True)
    src = (root / "crates/ignore/src/gitignore.rs").read_text()
    needle = "        self.builder.add(parsed);"
    assert src.count(needle) == 1
    tap = r"""        if std::env::var_os("CIRCUIT_TRACE").is_some() {
            eprintln!("{}\t{}\t{}", glob.is_only_dir, glob.is_whitelist, parsed.regex());
        }
"""
    shutil.copytree(root / "crates/ignore/src", aux / "ignore/src", dirs_exist_ok=True)
    (aux / "ignore/src/gitignore.rs").write_text(src.replace(needle, tap + needle))
    f = (
        (root / "crates/ignore/Cargo.toml")
        .read_text()
        .replace("edition.workspace = true", 'edition = "2024"')
    )
    f = f.replace('path = "../globset"', f'path = "../../{side}/crates/globset"')
    (aux / "ignore/Cargo.toml").write_text(f)
    (aux / "Cargo.toml").write_text(f"""[package]
name = "lab-{side}"
version = "0.1.0"
edition = "2024"

[workspace]
members = ["ignore"]

[[bin]]
name = "lab-{side}"
path = "../../lab.rs"

[dependencies]
ignore = {{path = "ignore"}}
globset = {{path = "../{side}/crates/globset"}}
regex-automata = "=0.4.18"
""")
    shutil.copyfile(root / "Cargo.lock", aux / "Cargo.lock")
    subprocess.run(
        ["cargo", "build", "--offline", "--release", "--quiet"], cwd=aux, check=True
    )
    return aux / "target" / "release" / ("lab-" + side)


def cli():
    root = W / "fixture"
    root.mkdir(exist_ok=True)
    raw = (W / "head/crates/ignore/src/gitignore.rs").read_text()
    assert ISSUE in raw
    (root / ".gitignore").write_text(ISSUE + "\n")
    for name in [
        "folder/bar.txt",
        "foo.txt",
        "folder/sub/deep.txt",
        "folder/a?.txt",
        "oops?.txt",
        "a/a",
    ]:
        p = root / name
        p.parent.mkdir(exist_ok=True, parents=True)
        p.touch()
    for side in REVS:
        out = subprocess.check_output(
            [
                W / side / "target/release/rg",
                "--no-config",
                "--files",
                "--no-ignore-parent",
                "--no-ignore-global",
                "--no-ignore-exclude",
                "--no-require-git",
                "--sort",
                "path",
            ],
            cwd=root,
            text=True,
        )
        names = out.splitlines()
        print("cli", side, names)
        expected = (
            ["foo.txt"]
            if side == "base"
            else [
                "a/a",
                "folder/a?.txt",
                "folder/bar.txt",
                "folder/sub/deep.txt",
                "foo.txt",
            ]
        )
        assert names == expected


def main():
    print(
        platform.system(),
        platform.machine(),
        subprocess.check_output(["rustc", "--version"], text=True).strip(),
    )
    (W / "issue.ignore").write_text(ISSUE + "\n")
    for name, url in FILES.items():
        get(url, W / (name + ".ignore"))
    bins = {side: prepare(side) for side in REVS}
    shutil.copyfile(W / "head/.gitignore", W / "rg.ignore")
    for side in REVS:
        results = re.findall(
            r"test result: ok\. (\d+) passed", (W / (side + "-build.log")).read_text()
        )
        print(side, REVS[side], "globset + ignore tests", results)
    for name in ["issue", "rg", "rust", "vs"]:
        for side, cmd in bins.items():
            with (W / f"{name}-{side}.tsv").open("w") as out:
                subprocess.run(
                    [cmd, "trace", W / (name + ".ignore")],
                    env={**os.environ, "CIRCUIT_TRACE": "1"},
                    stderr=out,
                    check=True,
                )
    subprocess.run([bins["head"], "proof"], check=True)
    cli()
    paths = {
        p.relative_to(W / "head").as_posix()
        for p in (W / "head").rglob("*")
        if "target" not in p.relative_to(W / "head").parts and not p.is_symlink()
    }
    extras = [
        "Directory.Build.rsp",
        "other.rsp",
        "a.pyc",
        "foo.swp",
        ".idea",
        "bin",
        "foo",
        "foo.tmp",
        "build",
        "settings.json",
        "extensions.json",
        "foo.cs",
        "foo.vs",
        "foo.log",
        "other",
        "main.rs",
        "lib.rs",
        "target",
        ".cargo",
        "file.cache",
        "bar.txt",
    ]
    for prefix, name in itertools.product(
        [
            "",
            "src/",
            "a/b/",
            "packages/",
            "x/Packages/",
            "bin/",
            ".vscode/",
            "tests/run-make/thumb-none-qemu/example/",
            "library/",
        ],
        extras,
    ):
        paths.add(prefix + name)
    (W / "paths.txt").write_text("\n".join(sorted(paths)) + "\n")
    for side, cmd in bins.items():
        subprocess.run([cmd, "native", side], check=True)
    for op in ["measure", "boundaries", "widths"]:
        subprocess.run([bins["head"], op], check=True)


if __name__ == "__main__":
    main()
