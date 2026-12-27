"""Restore the pinned PR trees and verify their changed blobs before building."""

import json
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "workflow"))
from pairs import blob_oid, make_git

root = Path(".tools/compiler-sources")


def restore(item, side, key, field):
    dest = root / str(item["number"]) / side
    dest.parent.mkdir(parents=True, exist_ok=True)
    if not dest.exists():
        endpoint = f"repos/{item['repo']}/tarball/{item['source'][key]}"
        with TemporaryDirectory(dir=dest.parent) as tmp:
            archive = Path(tmp) / "source.tar.gz"
            with archive.open("wb") as out:
                subprocess.run(["gh", "api", endpoint], stdout=out, check=True)
            tree = Path(tmp) / "tree"
            with tarfile.open(archive) as tar:
                tar.extractall(tree, filter="data")
            (source,) = tree.iterdir()
            source.rename(dest)
    contents = {}
    for file in item["files"]:
        if not (entry := file.get(field)):
            continue
        path = entry.get("path", file["path"])
        if reason := entry.get("omitted"):
            contents[path] = (
                "100644",
                f"[omitted {reason}; source object {entry['oid']}]\n".encode(),
            )
            continue
        raw = (dest / path).read_bytes()
        if blob_oid(raw) != entry["oid"]:
            raise ValueError(f"Source mismatch: {dest / path}")
        contents[path] = (entry["mode"], raw)
    return contents


def main():
    workflow = Path(__file__).resolve().parents[1] / "workflow"
    for item in json.loads((workflow / "pairs.json").read_text()):
        print(item["repo"], item["number"], flush=True)
        local = item["local"]
        folder = Path(local["folder"])
        if item["number"] == 2808 and folder.exists():
            continue
        base = restore(item, "base", "merge_base", "before")
        head = restore(item, "head", "head", "after")
        if not folder.exists():
            folder.parent.mkdir(parents=True, exist_ok=True)
            with TemporaryDirectory(dir=folder.parent) as tmp:
                repo = Path(tmp) / "repo"
                repo.mkdir()
                revisions = make_git(repo, base, head)
                if any(revisions[s] != local[s] for s in revisions):
                    raise ValueError(f"Wrong Git fixture: {folder}")
                repo.rename(folder)


if __name__ == "__main__":
    main()
