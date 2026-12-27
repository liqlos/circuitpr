"""Prepare selected public PRs as isolated Git trees without checkout or code execution."""
import argparse
import base64
import collections
import hashlib
import json
import math
import os
from pathlib import Path, PurePosixPath
import statistics
import subprocess
import tempfile

from sample import OUT, CACHE, ROOT

PAIRS = CACHE / "pairs"
LIMIT = 64 * 1024 * 1024
CALL_LIMIT = 900
MEDIA = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".pdf", ".woff", ".woff2",
         ".ttf", ".otf", ".zip", ".gz", ".xz", ".bz2", ".tar", ".wasm", ".mp3", ".mp4",
         ".ogg", ".wav", ".mov", ".exe", ".dll", ".so", ".a", ".bin", ".db", ".sqlite"}
ENV = dict(os.environ, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull, GIT_OPTIONAL_LOCKS="0",
           GIT_AUTHOR_NAME="Local fixture", GIT_AUTHOR_EMAIL="fixture@example.invalid",
           GIT_COMMITTER_NAME="Local fixture", GIT_COMMITTER_EMAIL="fixture@example.invalid")


class GitHub:
    def __init__(self):
        self.calls = 0
        self.cost = 0
        self.bytes = 0
        self.blobs = {}

    def call(self, args, data=None):
        if self.calls >= CALL_LIMIT:
            raise RuntimeError("API budget exhausted")
        self.calls += 1
        p = subprocess.run(["gh", "api", *args], input=data, capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(f"gh API request failed (exit {p.returncode})")
        return json.loads(p.stdout)

    def graph(self, query):
        d = self.call(["graphql", "--input", "-"], json.dumps({"query": query}))
        if d.get("errors"):
            raise RuntimeError("GraphQL query failed")
        self.cost += d["data"]["rateLimit"]["cost"]
        if self.cost > CALL_LIMIT:
            raise RuntimeError("GraphQL cost budget exhausted")
        return d["data"]

    def files(self, repo, number, expected):
        if expected > 3000:
            raise RuntimeError("GitHub file list exceeds 3000")
        files = []
        for page in range(1, max(1, math.ceil(expected / 100)) + 1):
            files.extend(self.call([f"repos/{repo}/pulls/{number}/files?per_page=100&page={page}"]))
        if len(files) != expected or len({f["filename"] for f in files}) != expected:
            raise RuntimeError("GitHub file count mismatch")
        return files


def choose():
    groups = collections.defaultdict(list)
    for line in (OUT / "sample-prs.jsonl").read_text().splitlines():
        row = json.loads(line)
        if row["year"] == 2026:
            groups[row["repo"]].append(row)
    size = lambda r: r["additions"] + r["deletions"]
    order = lambda r: (r["created_at"], r["number"])
    for repo, rows in groups.items():
        reviewed = [r for r in rows if r["human_reviews"]]
        pool = reviewed or rows
        sizes = sorted(map(size, pool))
        med, p90 = statistics.median(sizes), sizes[math.ceil(.9 * len(sizes)) - 1]
        first = min(pool, key=lambda r: (abs(size(r) - med), order(r)))
        remaining = [r for r in pool if r["number"] != first["number"]]
        fallback = not reviewed
        if not remaining:
            remaining = [r for r in rows if r["number"] != first["number"]]
        second = min(remaining, key=lambda r: (abs(size(r) - p90), order(r))) if remaining else None
        for row, label in ((first, "median"), (second, "p90")):
            if row:
                yield row, {"target": label, "target_lines": med if label == "median" else p90,
                            "fallback": not row["human_reviews"], "reviewed_pool": len(reviewed),
                            "pool": len(pool), "size_lines": size(row)}


def safe_path(s):
    p = PurePosixPath(s)
    if not s or s.startswith("/") or "\x00" in s or any(x in ("", ".", "..") or x.lower() == ".git" for x in s.split("/")):
        raise RuntimeError("unsafe Git path")
    return str(p)


def tree_entries(api, repo, wanted):
    owner, name = repo.split("/")
    dirs = sorted({(rev, str(PurePosixPath(path).parent)) for rev, path in wanted})
    out = {}
    for i in range(0, len(dirs), 8):
        batch = dirs[i:i+8]
        fields = []
        for j, (rev, directory) in enumerate(batch):
            expression = rev + ":" + ("" if directory == "." else directory)
            fields.append(f"t{j}:object(expression:{json.dumps(expression)}) {{ __typename ... on Tree {{ entries {{ name mode type oid }} }} }}")
        q = f"query {{ repository(owner:{json.dumps(owner)},name:{json.dumps(name)}) {{ {' '.join(fields)} }} rateLimit {{ cost }} }}"
        data = api.graph(q)["repository"]
        for j, (rev, directory) in enumerate(batch):
            tree = data[f"t{j}"]
            if not tree or tree["__typename"] != "Tree":
                raise RuntimeError("missing Git directory")
            for e in tree["entries"]:
                path = e["name"] if directory == "." else directory + "/" + e["name"]
                if (rev, path) in wanted:
                    out[rev, path] = e
    if len(out) != len(wanted):
        raise RuntimeError("missing Git tree entry")
    return out


def blob_metadata(api, repo, oids):
    owner, name = repo.split("/")
    out = {}
    ids = sorted(oids)
    for i in range(0, len(ids), 60):
        batch = ids[i:i+60]
        fields = [f"b{j}:object(oid:{json.dumps(oid)}) {{ __typename ... on Blob {{ oid byteSize isBinary }} }}" for j, oid in enumerate(batch)]
        q = f"query {{ repository(owner:{json.dumps(owner)},name:{json.dumps(name)}) {{ {' '.join(fields)} }} rateLimit {{ cost }} }}"
        data = api.graph(q)["repository"]
        for j, oid in enumerate(batch):
            b = data[f"b{j}"]
            if not b or b["__typename"] != "Blob" or b["oid"] != oid:
                raise RuntimeError("missing Git blob metadata")
            out[oid] = b
    return out


def blob_oid(data):
    return hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()


def fetch_blobs(api, repo, metadata):
    owner, name = repo.split("/")
    ids = [oid for oid, b in metadata.items() if oid not in api.blobs]
    required = sum(metadata[oid]["byteSize"] for oid in ids)
    if api.bytes + required > LIMIT:
        raise RuntimeError("64 MiB text cache budget exceeded")
    for i in range(0, len(ids), 12):
        batch = ids[i:i+12]
        fields = [f"b{j}:object(oid:{json.dumps(oid)}) {{ ... on Blob {{ oid text }} }}" for j, oid in enumerate(batch)]
        q = f"query {{ repository(owner:{json.dumps(owner)},name:{json.dumps(name)}) {{ {' '.join(fields)} }} rateLimit {{ cost }} }}"
        data = api.graph(q)["repository"]
        for j, oid in enumerate(batch):
            text = (data[f"b{j}"] or {}).get("text")
            raw = text.encode("utf-8") if text is not None else None
            if raw is None or blob_oid(raw) != oid:
                # GraphQL text can be truncated or decoded lossily. The REST
                # blob is requested only for a size- and type-checked text file.
                blob = api.call([f"repos/{repo}/git/blobs/{oid}"])
                if blob.get("encoding") != "base64":
                    raise RuntimeError("unexpected Git blob encoding")
                raw = base64.b64decode(blob["content"])
                if blob_oid(raw) != oid:
                    raise RuntimeError("REST blob hash mismatch")
            if len(raw) != metadata[oid]["byteSize"]:
                raise RuntimeError("blob size mismatch")
            api.blobs[oid] = raw
            api.bytes += len(raw)


def git_quote(path):
    b = path.encode("utf-8")
    return b'"' + b"".join(bytes([c]) if 32 <= c < 127 and c not in (34, 92)
                           else (b"\\" + bytes([c]) if c in (34, 92) else f"\\{c:03o}".encode())
                           for c in b) + b'"'


def git(root, args, data=None):
    p = subprocess.run(["git", "-c", "core.hooksPath=" + os.devnull, "-C", str(root), *args],
                       input=data, capture_output=True, env=ENV)
    if p.returncode:
        raise RuntimeError("local git " + args[0] + " failed")
    return p.stdout


def make_git(root, before, after):
    git(root, ["init", "-q"])
    stream = bytearray()
    for branch, mark, files in (("base", 1, before), ("head", 2, after)):
        msg = ("Fixture " + branch).encode()
        stream.extend(f"commit refs/heads/{branch}\nmark :{mark}\ncommitter Local fixture <fixture@example.invalid> 1700000000 +0000\ndata {len(msg)}\n".encode())
        stream.extend(msg + b"\n")
        if mark == 2:
            stream.extend(b"from :1\ndeleteall\n")
        for path, (mode, raw) in sorted(files.items()):
            stream.extend(f"M {mode} inline ".encode() + git_quote(path) + b"\n")
            stream.extend(f"data {len(raw)}\n".encode() + raw + b"\n")
        stream.extend(b"\n")
    git(root, ["fast-import", "--quiet"], bytes(stream))
    git(root, ["symbolic-ref", "HEAD", "refs/heads/head"])
    commits = {side: git(root, ["rev-parse", side]).decode().strip() for side in ("base", "head")}
    for side, expected in (("base", before), ("head", after)):
        listing = git(root, ["ls-tree", "-rz", side])
        actual = {}
        for entry in listing.split(b"\0"):
            if not entry:
                continue
            meta, path = entry.split(b"\t", 1)
            mode, kind, oid = meta.decode().split()
            if kind != "blob":
                raise RuntimeError("unexpected local object")
            actual[path.decode()] = (mode, oid)
        if actual != {p: (m, blob_oid(b)) for p, (m, b) in expected.items()}:
            raise RuntimeError("local tree verification failed")
    return commits


def prepare(api, row, selection, destination):
    repo, n = row["repo"], row["number"]
    pr = api.call([f"repos/{repo}/pulls/{n}"])
    base, head = pr["base"]["sha"], pr["head"]["sha"]
    comp = api.call([f"repos/{repo}/compare/{base}...{head}?per_page=1"])
    merge_base = comp["merge_base_commit"]["sha"]
    files = api.files(repo, n, pr["changed_files"])
    refs = {}
    wanted = set()
    for f in files:
        path = safe_path(f["filename"])
        status = f["status"]
        if status not in ("added", "removed", "modified", "renamed", "copied", "changed"):
            raise RuntimeError("unsupported file status")
        old_path = safe_path(f.get("previous_filename", path)) if status != "added" else None
        new_path = path if status != "removed" else None
        refs[path] = (status, (merge_base, old_path) if old_path else None, (head, new_path) if new_path else None, f["sha"])
        wanted.update(x for x in refs[path][1:3] if x)
    entries = tree_entries(api, repo, wanted)
    for _, old, new, file_oid in refs.values():
        which = new or old
        if entries[which]["oid"] != file_oid:
            raise RuntimeError("PR file SHA disagrees with tree")
    candidates = {e["oid"] for (_, path), e in entries.items()
                  if e["type"] == "blob" and e["mode"] in (33188, 33261)
                  and PurePosixPath(path).suffix.lower() not in MEDIA}
    metadata = blob_metadata(api, repo, candidates)
    allowed = {oid: b for oid, b in metadata.items() if not b["isBinary"]}
    fetch_blobs(api, repo, allowed)
    before, after, mapping = {}, {}, []
    for path, (status, old, new, _) in sorted(refs.items()):
        item = {"path": path, "status": status}
        for side, ref, output in (("before", old, before), ("after", new, after)):
            if not ref:
                continue
            e = entries[ref]
            oid, mode = e["oid"], e["mode"]
            if mode not in (33188, 33261):
                reason = "symlink" if mode == 40960 else "submodule_or_special"
            elif PurePosixPath(ref[1]).suffix.lower() in MEDIA:
                reason = "media_or_binary_extension"
            elif metadata[oid]["isBinary"]:
                reason = "binary"
            else:
                reason = None
            if reason:
                raw = f"[omitted {reason}; source object {oid}]\n".encode()
                local_mode = "100644"
            else:
                raw = api.blobs[oid]
                local_mode = "100755" if mode == 33261 else "100644"
            if ref[1] in output:
                raise RuntimeError("duplicate path in tree")
            output[ref[1]] = (local_mode, raw)
            record = {"oid": oid, "mode": format(mode, "o")}
            if ref[1] != path:
                record["path"] = ref[1]
            if reason:
                record.update(omitted=reason, local_oid=blob_oid(raw))
            item[side] = record
        mapping.append(item)
    folder = destination / f"{repo.replace('/', '__')}__{n}"
    if folder.exists():
        raise RuntimeError("destination already exists; use a new output directory")
    with tempfile.TemporaryDirectory(prefix=".pair-", dir=destination) as tmp:
        temp = Path(tmp) / "repo"
        temp.mkdir()
        local = make_git(temp, before, after)
        temp.rename(folder)
    return {"repo": repo, "number": n, "url": row["url"], "selection": selection,
            "source": {"base_ref": base, "merge_base": merge_base, "head": head},
            "local": {"folder": os.path.relpath(folder, ROOT), **local}, "changed_files": len(files),
            "files": mapping}



def read_local_blobs(root, oids):
    if not oids:
        return {}
    ids = sorted(oids)
    raw = git(root, ["cat-file", "--batch"], ("\n".join(ids) + "\n").encode())
    offset, result = 0, {}
    for oid in ids:
        end = raw.index(b"\n", offset)
        header = raw[offset:end].decode().split()
        if len(header) != 3 or header[0] != oid or header[1] != "blob":
            raise RuntimeError("missing local source blob")
        size = int(header[2])
        blob = raw[end+1:end+1+size]
        offset = end + 2 + size
        if raw[offset-1:offset] != b"\n" or blob_oid(blob) != oid:
            raise RuntimeError("local source blob mismatch")
        result[oid] = blob
    return result


def complete_manifest(api, manifest, destination):
    records = json.loads(manifest.read_text())
    destination.mkdir(parents=True, exist_ok=True)
    for record in records:
        missing = [(f, side, f[side]) for f in record["files"] for side in ("before", "after")
                   if side in f and "omitted" in f[side]]
        if not missing:
            continue
        repo = record["repo"]
        for f, _, obj in missing:
            if obj["omitted"] != "over_128_KiB" or PurePosixPath(f["path"]).suffix.lower() not in (".rs", ".slt"):
                raise RuntimeError("unexpected placeholder; inspect before fetching")
        ids = {obj["oid"] for _, _, obj in missing}
        meta = blob_metadata(api, repo, ids)
        if any(b["isBinary"] for b in meta.values()):
            raise RuntimeError("refusing binary blob")
        if api.bytes + sum(b["byteSize"] for oid, b in meta.items() if oid not in api.blobs) > LIMIT:
            raise RuntimeError("64 MiB text cache budget exceeded")
        for oid, b in meta.items():
            if oid in api.blobs:
                continue
            data = api.call([f"repos/{repo}/git/blobs/{oid}"])
            if data.get("encoding") != "base64":
                raise RuntimeError("unexpected Git blob encoding")
            raw = base64.b64decode(data["content"], validate=False)
            if len(raw) != b["byteSize"] or blob_oid(raw) != oid or b"\0" in raw:
                raise RuntimeError("downloaded text blob verification failed")
            raw.decode("utf-8")
            api.blobs[oid] = raw
            api.bytes += len(raw)
        old = ROOT / record["local"]["folder"]
        existing = {obj["oid"] for f in record["files"] for side in ("before", "after")
                    if (obj := f.get(side)) and "omitted" not in obj}
        blobs = read_local_blobs(old, existing)
        blobs.update({oid: api.blobs[oid] for oid in ids})
        trees = {"before": {}, "after": {}}
        for f in record["files"]:
            for side in ("before", "after"):
                if side not in f:
                    continue
                obj = f[side]
                if "omitted" in obj:
                    del obj["omitted"], obj["local_oid"]
                path = obj.get("path", f["path"])
                trees[side][path] = (obj["mode"], blobs[obj["oid"]])
        folder = destination / f"{repo.replace('/', '__')}__{record['number']}"
        if folder.exists():
            raise RuntimeError("full destination already exists")
        with tempfile.TemporaryDirectory(prefix=".pair-", dir=destination) as tmp:
            temp = Path(tmp) / "repo"
            temp.mkdir()
            local = make_git(temp, trees["before"], trees["after"])
            temp.rename(folder)
        record["local"] = {"folder": os.path.relpath(folder, ROOT), **local}
        print(f"{repo}#{record['number']}: full ({len(ids)} missing blobs)", flush=True)
    return records


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=PAIRS)
    parser.add_argument("--only", help="Prepare one repo, for debugging")
    parser.add_argument("--reuse", type=Path, help="Reuse verified results from a previous manifest")
    parser.add_argument("--manifest", type=Path, help="Output manifest path")
    parser.add_argument("--complete-from", type=Path, help="Fill size placeholders from a previous manifest")
    args = parser.parse_args()
    dest = args.output.resolve()
    filename = args.manifest or args.complete_from or (OUT / "pairs.json" if not args.only else dest / "pairs-debug.json")
    source = args.complete_from or args.reuse
    if filename.exists() and not (source and filename.resolve() == source.resolve()):
        parser.error("manifest already exists; choose a new --manifest")
    dest.mkdir(parents=True, exist_ok=True)
    api = GitHub()
    if args.complete_from:
        if args.only or args.reuse:
            parser.error("--complete-from cannot be combined with --only or --reuse")
        results = complete_manifest(api, args.complete_from, dest)
        filename.write_text(json.dumps(results, ensure_ascii=False, separators=(",", ":")) + "\n")
        print(f"API calls {api.calls}, GraphQL cost {api.cost}, text bytes {api.bytes}", flush=True)
        return
    results = []
    previous = {}
    if args.reuse:
        previous = {(r["repo"], r["number"]): r for r in json.loads(args.reuse.read_text()) if "local" in r}
    for row, selection in choose():
        if args.only and row["repo"] != args.only:
            continue
        key = (row["repo"], row["number"])
        folder = dest / f"{row['repo'].replace('/', '__')}__{row['number']}"
        if key in previous and folder.is_dir():
            result = previous[key]
            for side in ("base", "head"):
                if git(folder, ["rev-parse", side]).decode().strip() != result["local"][side]:
                    raise RuntimeError("reused local ref mismatch")
            result["local"]["folder"] = os.path.relpath(folder, ROOT)
            results.append(result)
            print(f"{row['repo']}#{row['number']}: reused", flush=True)
            continue
        try:
            result = prepare(api, row, selection, dest)
            print(f"{row['repo']}#{row['number']}: ready ({result['changed_files']} files)", flush=True)
        except (RuntimeError, KeyError, ValueError, OSError) as e:
            result = {"repo": row["repo"], "number": row["number"], "url": row["url"],
                      "selection": selection, "skipped": str(e)}
            print(f"{row['repo']}#{row['number']}: skipped ({e})", flush=True)
        results.append(result)
    filename.write_text(json.dumps(results, ensure_ascii=False, separators=(",", ":")) + "\n")
    print(f"API calls {api.calls}, GraphQL cost {api.cost}, text bytes {api.bytes}", flush=True)


if __name__ == "__main__":
    main()
