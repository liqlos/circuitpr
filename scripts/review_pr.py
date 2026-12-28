#!/usr/bin/env python3
"""Review a public GitHub PR in a temporary, read-only bare repository."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
from urllib.parse import quote, urlsplit


SHA = re.compile(r"[0-9a-f]{40}")
PART = re.compile(r"[A-Za-z0-9_.-]+")
SOURCE_SUFFIXES = (
    ".rs", ".toml", ".lock", ".json", ".md", ".yaml", ".yml", ".gitignore",
    "rust-toolchain",
)


def pr_address(url):
    u = urlsplit(url)
    parts = u.path.strip("/").split("/")
    if (u.scheme != "https" or u.netloc != "github.com" or u.query or u.fragment
            or len(parts) != 4 or parts[2] != "pull" or not parts[3].isdigit()
            or int(parts[3]) < 1 or not all(PART.fullmatch(p) for p in parts[:2])
            or any(p in (".", "..") for p in parts[:2])):
        raise ValueError("Expected https://github.com/OWNER/REPO/pull/NUMBER")
    return f"{parts[0]}/{parts[1]}", int(parts[3])


def api(endpoint):
    p = subprocess.run(["gh", "api", "--hostname", "github.com", endpoint],
                       capture_output=True, timeout=90)
    if p.returncode:
        raise RuntimeError("GitHub API: " + p.stderr.decode(errors="replace").strip()[-800:])
    return json.loads(p.stdout)


def sha(value):
    if not isinstance(value, str) or not SHA.fullmatch(value):
        raise ValueError("GitHub returned an invalid commit SHA")
    return value


def merge_base(repo, a, b):
    comparison = api(f"repos/{repo}/compare/{a}...{b}?per_page=1")
    if comparison["base_commit"]["sha"] != a:
        raise RuntimeError("GitHub returned a different comparison base")
    return sha(comparison["merge_base_commit"]["sha"])


def reviewed_commit(repo, number, fragment):
    if match := re.fullmatch(r"discussion_r([0-9]+)", fragment):
        event = api(f"repos/{repo}/pulls/comments/{match[1]}")
        url = f"https://api.github.com/repos/{repo}/pulls/{number}"
        if event["pull_request_url"].casefold() != url.casefold():
            raise ValueError("Comment is from a different pull request")
        return sha(event["original_commit_id"]), event["created_at"], event["path"]
    if match := re.fullmatch(r"pullrequestreview-([0-9]+)", fragment):
        event = api(f"repos/{repo}/pulls/{number}/reviews/{match[1]}")
        return sha(event["commit_id"]), event["submitted_at"], None
    raise ValueError("Use #discussion_r… or #pullrequestreview-… to select a reviewed revision")


def last_review(repo, number, pr):
    # A newer review on the same SHA is meaningful too. Do not skip past it to find a diff.
    candidates = []
    author = (pr.get("user") or {}).get("id")
    if author is None:
        raise ValueError("PR author unavailable. Select a review link or commit SHA explicitly.")
    page = 1
    while True:
        batch = api(f"repos/{repo}/pulls/{number}/reviews?per_page=100&page={page}")
        for review in batch:
            person = review.get("user") or {}
            time = review.get("submitted_at")
            if (not time or review["state"] == "PENDING" or not person.get("id")
                    or person["id"] == author or person.get("type") != "User"
                    or person.get("login","").lower().endswith("[bot]")
                    or (pr.get("merged_at") and time >= pr["merged_at"])):
                continue
            candidates.append(review)
        if len(batch) < 100:
            break
        page += 1
    if not candidates:
        raise ValueError("No submitted review by another visible User account. Omit --since to compare the full PR.")
    event = max(candidates, key=lambda x: (x["submitted_at"], x["id"]))
    return sha(event["commit_id"]), event["submitted_at"], f"pullrequestreview-{int(event['id'])}"


def git_env(root, offline=False):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(HOME=str(root), XDG_CONFIG_HOME=str(root), GIT_CONFIG_NOSYSTEM="1",
               GIT_CONFIG_GLOBAL=os.devnull, GIT_TERMINAL_PROMPT="0",
               GIT_ASKPASS=os.devnull, GIT_NO_LAZY_FETCH="1" if offline else "0",
               GIT_ALLOW_PROTOCOL="" if offline else "https")
    return env


def git(root, args, data=None, offline=False, check=True, limit=None):
    cmd = ["git", "-c", f"core.hooksPath={os.devnull}", "-c", "credential.helper=",
           "-c", "maintenance.auto=false", "-c", "gc.auto=0", "-c", "fetch.unpackLimit=1", *args]
    restrict = None
    if limit is not None and os.name == "posix":
        import resource
        remaining = limit - disk_bytes(root)
        if remaining < 1:
            raise RuntimeError(f"Temporary Git data reached its disk budget ({limit // (1024 * 1024)} MiB)")

        def restrict():
            _, hard = resource.getrlimit(resource.RLIMIT_FSIZE)
            soft = remaining if hard == resource.RLIM_INFINITY else min(remaining, hard)
            resource.setrlimit(resource.RLIMIT_FSIZE, (soft, hard))

    p = subprocess.run(cmd, cwd=root, input=data, capture_output=True,
                       env=git_env(root, offline), timeout=180, preexec_fn=restrict)
    if check and p.returncode:
        raise RuntimeError("git " + args[0] + ": " + p.stderr.decode(errors="replace").strip()[-1000:])
    return p


def disk_bytes(root):
    return sum(p.stat().st_size for p in root.rglob("*") if p.is_file())


def check_disk(root, limit):
    size = disk_bytes(root)
    if size > limit:
        raise RuntimeError(f"Temporary Git data exceeds {limit // (1024 * 1024)} MiB; increase --max-mb if needed")
    return size


def local_sha(root, ref):
    return git(root, ["rev-parse", "--verify", ref + "^{commit}"], offline=True).stdout.decode().strip()


def ancestor(root, a, b):
    p = git(root, ["merge-base", "--is-ancestor", a, b], offline=True, check=False)
    if p.returncode not in (0, 1):
        raise RuntimeError("Cannot check local commit ancestry")
    return p.returncode == 0


def deepen(root, a, b, limit):
    # A force-pushed review commit can be absent from every advertised ref.
    # Relative --deepen can extend unrelated refs while leaving this tip shallow.
    depth = 32
    previous = None
    while not ancestor(root, a, b):
        reachable = git(root, ["rev-list", "--count", b], offline=True).stdout.strip()
        if reachable == previous:
            raise RuntimeError("Git cannot extend the history of this revision. Check that the selected commits share a history.")
        previous = reachable
        git(root, ["fetch", "--no-tags", "--no-recurse-submodules", "--filter=tree:0",
                   f"--depth={depth + 1}", "origin", b], limit=limit)
        check_disk(root, limit)
        depth *= 2


def changed_blobs(root, base, head, *, paths_only=False):
    raw = git(root, ["diff-tree", "-r", "--raw", "--no-abbrev", "-z", "--no-renames",
                     "--no-ext-diff", "--no-textconv", "--no-commit-id", base, head, "--"],
              offline=True).stdout.split(b"\0")
    if raw[-1] or len(raw) % 2 != 1:
        raise RuntimeError("Unexpected Git raw diff")
    records = [(row.split(), path) for row, path in zip(raw[::2], raw[1::2])]
    if any(len(fields) != 5 or not fields[0].startswith(b":") for fields, path in records):
        raise RuntimeError("Unexpected Git raw diff")
    # Git needs contents for inexact rename matching across added and deleted paths.
    statuses = {fields[4] for fields, path in records}
    renames = {b"A", b"D"} <= statuses
    hashes = set()
    for fields, path in records:
        if not (renames and fields[4] in (b"A", b"D")) and (paths_only or not path.endswith(b".rs")):
            continue
        for mode, oid in ((fields[0][1:], fields[2]), (fields[1], fields[3])):
            if mode in (b"100644", b"100755") and oid != b"0" * 40:
                if not SHA.fullmatch(oid.decode("ascii")):
                    raise RuntimeError("Invalid blob SHA")
                hashes.add(oid)
    return hashes


def snapshot_blobs(root, rev, limit):
    raw = git(root, ["ls-tree", "-rz", "--full-tree", rev], offline=True).stdout
    hashes = set()
    for row in raw.split(b"\0"):
        if not row:
            continue
        try:
            meta, path = row.split(b"\t", 1)
        except ValueError as e:
            raise RuntimeError("Unexpected Git ls-tree row") from e
        fields = meta.split()
        if (len(fields) != 3 or fields[0] not in (b"100644", b"100755")
                or fields[1] != b"blob"):
            continue
        try:
            name = path.decode("utf-8")
        except UnicodeDecodeError:
            continue
        if not any(name.endswith(suffix) for suffix in SOURCE_SUFFIXES):
            continue
        oid = fields[2]
        if not SHA.fullmatch(oid.decode("ascii")):
            raise RuntimeError("GitHub returned an invalid blob SHA")
        hashes.add(oid)
    check_disk(root, limit)
    return hashes


def materialize(repo, sha, destination, limit):
    result = subprocess.run(
        ["gh", "api", "--hostname", "github.com", f"repos/{repo}/tarball/{sha}"],
        capture_output=True,
        timeout=180,
    )
    if result.returncode:
        raise RuntimeError("GitHub archive: " + result.stderr.decode(errors="replace").strip()[-800:])
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        with tarfile.open(fileobj=io.BytesIO(result.stdout), mode="r:gz") as archive:
            archive.extractall(tmp, filter="data")
        children = list(Path(tmp).iterdir())
        if len(children) != 1 or not children[0].is_dir():
            raise RuntimeError("Unexpected GitHub archive root")
        children[0].rename(destination)
    check_disk(destination.parent, limit)


def check_snapshot(root, rev, project):
    """Check every archived path against the pinned Git tree, including build inputs."""
    raw = git(root, ["ls-tree", "-rz", "--full-tree", rev], offline=True).stdout
    expected = {}
    for entry in raw.split(b"\0"):
        if not entry:
            continue
        meta, name = entry.split(b"\t", 1)
        mode, kind, oid = meta.split()
        if kind != b"blob" or mode not in (b"100644", b"100755", b"120000"):
            raise RuntimeError("Replay cannot materialize a Git submodule or special file")
        path = os.fsdecode(name)
        expected[path] = (mode, oid)
    actual = set()
    for directory, dirs, files in os.walk(project, followlinks=False):
        for name in list(dirs):
            if (Path(directory) / name).is_symlink():
                dirs.remove(name)
                files.append(name)
        for name in files:
            path = Path(directory) / name
            relative = str(path.relative_to(project))
            actual.add(relative)
            if relative not in expected:
                raise RuntimeError("Archive contains an untracked path")
            mode, oid = expected[relative]
            if mode == b"120000":
                if not path.is_symlink():
                    raise RuntimeError("Archive changed a symlink")
                data = os.fsencode(os.readlink(path))
            else:
                if path.is_symlink() or not path.is_file():
                    raise RuntimeError("Archive changed a regular file")
                data = path.read_bytes()
            digest = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest().encode()
            if digest != oid:
                raise RuntimeError("Archive differs from the pinned Git tree")
    if actual != expected.keys():
        raise RuntimeError("Archive omitted tracked paths")


def ensure_cargo_lockfile(project, env):
    lock = project / "Cargo.lock"
    if lock.is_file():
        result = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--locked"],
            cwd=project,
            env=env,
            capture_output=True,
            timeout=180,
        )
        if result.returncode == 0:
            return None
        message = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError("Cargo metadata failed with the supplied Cargo.lock; it will not be regenerated: "
                           + message.strip()[-800:])
    result = subprocess.run(
        ["cargo", "generate-lockfile"],
        cwd=project,
        env=env,
        capture_output=True,
        timeout=180,
    )
    if result.returncode or not lock.is_file():
        raise RuntimeError("Cargo lockfile: " + result.stderr.decode(errors="replace").strip()[-800:])
    return "Cargo.lock was absent; dependencies were resolved at review time and may differ from the original build"


def check_archived_lock(root, rev, project):
    row = git(root, ["ls-tree", rev, "--", "Cargo.lock"], offline=True).stdout
    lock = project / "Cargo.lock"
    if not row:
        if lock.exists() or lock.is_symlink():
            raise RuntimeError("Archive contains an untracked Cargo.lock")
        return
    fields = row.split()
    if len(fields) != 4 or fields[:2] not in ([b"100644", b"blob"], [b"100755", b"blob"]):
        raise RuntimeError("Tracked Cargo.lock is not a regular file")
    if lock.is_symlink() or not lock.is_file():
        raise RuntimeError("Archive is missing the tracked Cargo.lock")
    data = lock.read_bytes()
    digest = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest().encode()
    if digest != fields[2]:
        raise RuntimeError("Archived Cargo.lock differs from the tracked file")


def cargo_env(root):
    env = git_env(root, offline=True)
    env["CARGO_HOME"] = os.environ.get("CARGO_HOME", str(Path.home() / ".cargo"))
    env["RUSTUP_HOME"] = os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup"))
    env["RUSTUP_SKIP_UPDATE_CHECK"] = "1"
    return env


def hydrate(root, hashes, limit):
    hashes = sorted(hashes)
    for i in range(0, len(hashes), 512):
        batch = b"\n".join(hashes[i:i + 512]) + b"\n"
        # This is the same batched object request used by Git's partial-clone lazy fetch.
        git(root, ["-c", "fetch.negotiationAlgorithm=noop", "fetch", "origin", "--no-tags",
                   "--no-write-fetch-head", "--recurse-submodules=no", "--filter=blob:none", "--stdin"], batch, limit=limit)
        check_disk(root, limit)
        found = git(root, ["cat-file", "--batch-check=%(objectname) %(objecttype)"],
                    batch, offline=True).stdout.splitlines()
        if len(found) != len(hashes[i:i + 512]) or any(
                line != oid + b" blob" for line, oid in zip(found, hashes[i:i + 512])):
            raise RuntimeError("GitHub did not provide all requested blobs")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("url")
    parser.add_argument("--html", type=Path)
    parser.add_argument("--report", type=Path, help="Write the schema diff JSON report")
    parser.add_argument("--entry", help="Explicit Rust symbol for the schema diff")
    parser.add_argument("--mir", action="store_true", help="Compare materialized projects using MIR builds")
    parser.add_argument("--replay", action="store_true", help="Search for public behavior differences in isolated builds")
    parser.add_argument("--trust-builds", action="store_true", help="Authorize Cargo to run code from both PR revisions and dependencies")
    parser.add_argument("--package", help="Cargo package for MIR builds or public replay")
    parser.add_argument("--since", help="Commit SHA, review/comment URL or last-review (latest other User account)")
    parser.add_argument("--against-current", action="store_true", help="Use the current target branch for an unmerged PR")
    parser.add_argument("--observations", type=Path, help="Separately supplied observation table (JSON)")
    parser.add_argument("--json", action="store_true")
    root = Path(__file__).resolve().parents[1]
    default = root / "target/release/circuit"
    parser.add_argument("--bin", type=Path, default=default if default.is_file() else root / "target/debug/circuit")
    parser.add_argument("--budget", help="Circuit scalar-check budget, e.g. 5s")
    parser.add_argument("--max-mb", type=int, help="Temporary Git data in MiB (default: half the free space for pack and index construction)")
    args = parser.parse_args()
    address, _, fragment = args.url.partition("#")
    repo, number = pr_address(address)
    pr_url = f"https://github.com/{repo}/pull/{number}"
    if args.max_mb is not None and args.max_mb < 1:
        raise ValueError("--max-mb must be positive")
    if args.html and (args.html.exists() or not args.html.parent.is_dir()):
        raise ValueError("--html requires a new file in an existing directory")
    if args.report and (args.report.exists() or not args.report.parent.is_dir()):
        raise ValueError("--report requires a new file in an existing directory")
    if args.report and not args.entry:
        raise ValueError("--report requires --entry")
    if args.entry is not None and not args.entry.strip():
        raise ValueError("--entry must not be empty")
    if args.replay and (args.entry or args.mir or args.observations):
        raise ValueError("--replay cannot be combined with --entry, --mir or --observations")
    if args.replay and not args.trust_builds:
        raise ValueError("--replay requires --trust-builds to authorize building and running both revisions")
    if args.mir and not args.entry:
        raise ValueError("--mir requires --entry")
    if args.mir and not args.trust_builds:
        raise ValueError("--mir requires --trust-builds because Cargo may execute PR code and dependencies")
    if args.trust_builds and not (args.mir or args.replay):
        raise ValueError("--trust-builds requires --mir or --replay")
    if args.package and not (args.mir or args.replay):
        raise ValueError("--package requires --mir or --replay")
    binary = args.bin.expanduser().resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise ValueError(f"Circuit executable not found: {binary}. Build it first or use --bin.")
    start = time.monotonic()
    pr = api(f"repos/{repo}/pulls/{number}")
    if pr["base"]["repo"]["private"] or (pr["head"]["repo"] and pr["head"]["repo"]["private"]):
        raise ValueError("Only public pull requests are supported")
    if pr["base"]["repo"]["full_name"].casefold() != repo.casefold():
        raise ValueError("Repository was renamed; use its current GitHub URL")
    base_tip, head = sha(pr["base"]["sha"]), sha(pr["head"]["sha"])
    notes = []
    focus_path = None
    reference = fragment
    if args.against_current:
        if pr.get("merged"):
            raise ValueError("A merged change may already be present on the current branch. Use the saved PR base.")
        branch = quote(pr["base"]["ref"], safe="")
        base_tip = sha(api(f"repos/{repo}/commits/{branch}")["sha"])
        notes.append(f"Общая база с текущей ветвью {pr['base']['ref']} ({base_tip[:10]})")
    if fragment:
        head, date, path = reviewed_commit(repo, number, fragment)
        focus_path = path
        notes.append(f"Ревизия из ревью {date[:10]} · {head[:10]}" + (f" · {path}" if path else ""))
        notes.append("База вычислена по общей истории. Заголовок взят из текущей карточки PR")
    if fragment or args.against_current:
        notes.append(f"У полного PR в GitHub файлов · {pr['changed_files']}")
    elif pr.get("closed_at") and not pr.get("merged"):
        notes.append("PR закрыт без слияния. Сохранённая база может включать чужие изменения. Для точного среза откройте ссылку на комментарий или ревью")
    base = merge_base(repo, base_tip, head)
    since = None
    if args.since == "last-review":
        if fragment:
            raise ValueError("Use a PR URL without a fragment with --since last-review")
        since, date, reference = last_review(repo, number, pr)
        notes.append(f"От последнего ревью другого аккаунта User · {date[:10]} · {since[:10]}")
    elif args.since and "#" in args.since:
        previous, anchor = args.since.split("#", 1)
        previous_repo, previous_number = pr_address(previous)
        if previous_repo.casefold() != repo.casefold() or previous_number != number:
            raise ValueError("--since must refer to the same PR")
        since, date, source_path = reviewed_commit(repo, number, anchor)
        focus_path = source_path or focus_path
        reference = anchor
        notes.append(f"От ревью {date[:10]} · {since[:10]}")
    elif args.since:
        if not re.fullmatch(r"[0-9a-fA-F]{7,40}", args.since):
            raise ValueError("--since must be a commit SHA")
        since = sha(api(f"repos/{repo}/commits/{args.since}")["sha"])
        if not since.startswith(args.since.lower()):
            raise RuntimeError("GitHub resolved a different --since commit")
    with tempfile.TemporaryDirectory(prefix="circuit-pr-") as tmp:
        project_root = Path(tmp)
        root = project_root / "repository.git"
        root.mkdir()
        free = shutil.disk_usage(root).free
        limit = free // 2 if args.max_mb is None else min(free, args.max_mb * 1024 * 1024)
        git(root, ["init", "--bare", "--template=", "-q"])
        git(root, ["remote", "add", "origin", f"https://github.com/{repo}.git"])
        remote_head = head if fragment else f"refs/pull/{number}/head"
        refs = [f"+{remote_head}:refs/circuit/head", f"+{base}:refs/circuit/base"]
        if since and since not in (base, head):
            refs.append(f"+{since}:refs/circuit/since")
        git(root, ["fetch", "--no-tags", "--no-recurse-submodules", "--filter=blob:none",
                   "--depth=1", "origin", *refs], limit=limit)
        if local_sha(root, "refs/circuit/head") != head or local_sha(root, "refs/circuit/base") != base:
            raise RuntimeError("PR changed during fetch; rerun the command")
        if since and since not in (base, head) and local_sha(root, "refs/circuit/since") != since:
            raise RuntimeError("Fetched a different --since commit")
        if base_tip not in (base, head, since):
            git(root, ["fetch", "--no-tags", "--no-recurse-submodules", "--filter=tree:0",
                       "--depth=1", "origin", f"+{base_tip}:refs/circuit/target"], limit=limit)
            if local_sha(root, "refs/circuit/target") != base_tip:
                raise RuntimeError("Fetched a different target-branch commit")
        check_disk(project_root, limit)
        deepen(root, base, head, limit)
        deepen(root, base, base_tip, limit)
        actual = git(root, ["merge-base", base_tip, head], offline=True).stdout.decode().strip()
        if actual != base:
            raise RuntimeError("Local Git merge base differs from GitHub")
        if since:
            if not ancestor(root, since, head) and merge_base(repo, since, head) == since:
                deepen(root, since, head, limit)
            if not ancestor(root, base, since) and merge_base(repo, base, since) == base:
                deepen(root, base, since, limit)
        hashes = changed_blobs(root, since or base, head)
        if since and since != base:
            hashes.update(changed_blobs(root, base, head, paths_only=True))
        base_project = head_project = None
        if args.mir or args.replay:
            base_project = project_root / "base-project"
            head_project = project_root / "head-project"
            materialize(repo, since or base, base_project, limit)
            materialize(repo, head, head_project, limit)
            env = cargo_env(root)
            for label, rev, project in (("Base", since or base, base_project), ("Head", head, head_project)):
                if args.replay:
                    check_snapshot(root, rev, project)
                    continue
                check_archived_lock(root, rev, project)
                assumption = ensure_cargo_lockfile(project, env)
                if assumption:
                    notes.append(f"{label}: {assumption}")
        else:
            if args.entry:
                hashes.update(snapshot_blobs(root, since or base, limit))
                hashes.update(snapshot_blobs(root, head, limit))
            hydrate(root, hashes, limit)
        size = check_disk(project_root, limit)
        if args.entry:
            cmd = [str(binary), "-C", str(root), "diff", "--base", base, "--head", head,
                   "--entry", args.entry, "--pr", pr_url, "--title=" + pr["title"]]
            if args.mir:
                cmd.extend(["--mir", "--base-dir", str(base_project), "--head-dir", str(head_project)])
                if args.package:
                    cmd.extend(["--package", args.package])
            if args.json:
                cmd.append("--json")
            if args.report:
                cmd.extend(["--report", str(args.report.resolve())])
            if focus_path:
                notes.append(f"Файл обсуждения · {focus_path}.")
            if reference:
                cmd.append("--review-event=" + reference)
            if notes:
                cmd.append("--scope-note=" + ". ".join(notes) + ".")
            if args.observations:
                cmd.extend(["--observations", str(args.observations.resolve())])
            if since:
                cmd.append("--since=" + since)
        else:
            cmd = [str(binary), "-C", str(root), "review", "--base", base, "--head", head,
                   "--pr", pr_url, "--title=" + pr["title"], "--json" if args.json else "--brief"]
            if focus_path:
                cmd.append("--review-path=" + focus_path)
            if reference:
                cmd.append("--review-event=" + reference)
            if notes:
                cmd.append("--scope-note=" + ". ".join(notes) + ".")
            if args.observations:
                cmd.extend(["--observations", str(args.observations.resolve())])
            if since:
                cmd.extend(["--since", since])
        if args.html:
            cmd.extend(["--html", str(args.html.resolve())])
        if args.budget:
            cmd.append("--budget=" + args.budget)
        if args.replay:
            hydrate(root, hashes, limit)
            from public_replay import run_replay
            review_path = project_root / "review.json"
            report_path = project_root / "replay.json"
            review_cmd = [str(binary), "-C", str(root), "review", "--base", base,
                          "--head", head, "--json", "--budget", "0"]
            if since:
                review_cmd.extend(["--since", since])
            env = git_env(root, offline=True)
            with review_path.open("wb") as f:
                subprocess.run(review_cmd, stdout=f, env=env, check=True)
            run_replay(base_project, head_project, review_path, args.package, report_path)
            cmd.extend(["--replay-report", str(report_path)])
        env = git_env(root, offline=True) if not args.mir else env
        result = subprocess.run(cmd, env=env)
        requested = 0 if args.mir or args.replay else len(hashes)
        print(f"Git data {size / 1024 / 1024:.1f} MiB, {requested} requested blobs, "
              f"{time.monotonic() - start:.1f}s", file=sys.stderr)
        return result.returncode


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, RuntimeError, KeyError, OSError, subprocess.SubprocessError) as e:
        print(f"review_pr: {e}", file=sys.stderr)
        sys.exit(1)
