"""Fetch public pinned revisions and verify that the PR files refer to the same head."""

from pathlib import Path
import subprocess
import sys
from ingest import revisions

work = Path(sys.argv[1]).resolve()
work.mkdir(parents=True, exist_ok=False)
for key, (link, sha) in revisions().items():
    repo, num = link.rsplit("/", 1)
    api = "repos/" + repo + "/pulls/" + num
    path = work / key
    subprocess.run(["git", "init", "-q", path], check=True)
    subprocess.run(
        [
            "git",
            "-C",
            path,
            "fetch",
            "--depth=1",
            "https://github.com/" + repo + ".git",
            sha,
        ],
        check=True,
    )
    subprocess.run(["git", "-C", path, "checkout", "--detach", sha], check=True)
    actual = subprocess.check_output(
        ["gh", "api", api, "--jq", ".head.sha"], text=True
    ).strip()
    if actual != sha:
        sys.exit("PR head changed " + link)
    with (work / (key + ".diff")).open("w") as out:
        subprocess.run(
            [
                "gh",
                "api",
                api + "/files",
                "--paginate",
                "--jq",
                '.[]|select(.filename|endswith(".rs"))|.filename+"\\n"+(.patch//"")',
            ],
            stdout=out,
            check=True,
        )
