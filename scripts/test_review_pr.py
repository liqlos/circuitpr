import io
import hashlib
import tarfile
import tempfile
import unittest
from pathlib import Path

from unittest.mock import Mock, call, patch

from review_pr import pr_address, sha, reviewed_commit, last_review, snapshot_blobs, materialize, ensure_cargo_lockfile, cargo_env, check_archived_lock


class PublicPrInputTests(unittest.TestCase):
    def test_replay_requires_trust_before_network(self):
        import subprocess
        result = subprocess.run(
            ["python3", "-B", str(Path(__file__).with_name("review_pr.py")),
             "https://github.com/foo/bar/pull/1", "--replay"],
            capture_output=True, text=True)
        self.assertIn("--replay requires --trust-builds", result.stderr)

    def test_replay_rejects_mixed_modes_before_network(self):
        import subprocess
        result = subprocess.run(
            ["python3", "-B", str(Path(__file__).with_name("review_pr.py")),
             "https://github.com/foo/bar/pull/1", "--replay", "--trust-builds", "--entry", "f"],
            capture_output=True, text=True)
        self.assertIn("--replay cannot be combined", result.stderr)

    def test_replay_snapshot_checks_all_paths(self):
        import subprocess
        from review_pr import check_snapshot
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo = root / "repo"
            repo.mkdir()
            subprocess.run(["git", "init", "-q", repo], check=True)
            (repo / "build.rs").write_text("original")
            subprocess.run(["git", "-C", repo, "add", "."], check=True)
            subprocess.run(["git", "-C", repo, "-c", "user.name=Test", "-c",
                            "user.email=test@example.org", "commit", "-qm", "snapshot"], check=True)
            snapshot = root / "snapshot"
            snapshot.mkdir()
            (snapshot / "build.rs").write_text("original")
            check_snapshot(repo, "HEAD", snapshot)
            (snapshot / "build.rs").write_text("changed")
            with self.assertRaises(RuntimeError):
                check_snapshot(repo, "HEAD", snapshot)

    def test_accepts_only_github_pull_urls(self):
        self.assertEqual(pr_address("https://github.com/cberner/redb/pull/1449"), ("cberner/redb", 1449))
        for url in ("https://github.com.evil.invalid/a/b/pull/1",
                    "https://user@github.com/a/b/pull/1",
                    "https://github.com/a/../pull/1",
                    "https://github.com/a/b/pull/1?token=x",
                    "http://github.com/a/b/pull/1"):
            with self.subTest(url=url), self.assertRaises(ValueError):
                pr_address(url)

    @patch("review_pr.api")
    def test_relocated_comment_keeps_its_original_revision(self, api):
        api.return_value = dict(original_commit_id="a"*40, commit_id="b"*40,
            pull_request_url="https://api.github.com/repos/foo/bar/pulls/7",
            created_at="2026-01-01", path="src/lib.rs")
        self.assertEqual(reviewed_commit("foo/bar",7,"discussion_r9")[0],"a"*40)
        with self.assertRaises(ValueError):
            reviewed_commit("foo/bar",8,"discussion_r9")

    @patch("review_pr.api")
    def test_latest_formal_review_before_merge_can_have_zero_delta(self, api):
        pr = {"user":{"id":5}, "merged_at":"2026-07-05", "head":{"sha":"b"*40}}
        def review(id, day, commit, user=2, kind="User"):
            return {"user":{"id":user,"type":kind}, "submitted_at":f"2026-07-0{day}",
                    "id":id,"state":"COMMENTED","commit_id":commit*40}
        api.side_effect = [[review(i,1,"a") for i in range(100)],
                           [review(101,2,"b"),review(102,3,"c",user=5),review(103,4,"d",kind="Bot"),review(104,6,"f")]]
        self.assertEqual(last_review("foo/bar", 7, pr),("b"*40,"2026-07-02","pullrequestreview-101"))

    def test_requires_full_git_sha_from_api(self):
        with self.assertRaises(ValueError):
            sha("main")
        self.assertEqual(sha("a" * 40), "a" * 40)

    @patch("review_pr.git")
    def test_snapshot_blobs_preserves_blob_bytes(self, git):
        first, second = b"a" * 40, b"b" * 40
        git.return_value.stdout = (
            b"100644 blob " + first + b"\tCargo.toml\0"
            b"100644 blob " + second + b"\tsrc/lib.rs\0"
            b"100644 blob " + b"c" * 40 + b"\timage.png\0"
            b"120000 blob " + b"d" * 40 + b"\tlink.rs\0"
        )
        self.assertEqual(
            snapshot_blobs(Path("/not-a-repository"), "a" * 40, 1024),
            {first, second},
        )

    @patch("review_pr.subprocess.run")
    def test_materialize_extracts_archive_root(self, run):
        payload = io.BytesIO()
        data = b"pub fn f() {}\n"
        with tarfile.open(fileobj=payload, mode="w:gz") as archive:
            info = tarfile.TarInfo("repo-main/src/lib.rs")
            info.size = len(data)
            archive.addfile(info, io.BytesIO(data))
        run.return_value = Mock(returncode=0, stdout=payload.getvalue(), stderr=b"")
        with tempfile.TemporaryDirectory() as tmp:
            destination = Path(tmp) / "project"
            materialize("owner/repo", "a" * 40, destination, 1024 * 1024)
            self.assertEqual((destination / "src/lib.rs").read_bytes(), data)

    @patch("review_pr.subprocess.run")
    def test_missing_cargo_lockfile_is_resolved_explicitly(self, run):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            def generate(*args, **kwargs):
                (project / "Cargo.lock").write_text("version = 4\n")
                return Mock(returncode=0, stdout=b"", stderr=b"")
            run.side_effect = generate
            note = ensure_cargo_lockfile(project, {})
            self.assertIn("resolved at review time", note)
            run.assert_called_once_with(
                ["cargo", "generate-lockfile"], cwd=project, env={}, capture_output=True, timeout=180
            )

    @patch("review_pr.subprocess.run")
    def test_valid_cargo_lockfile_is_preserved(self, run):
        run.return_value = Mock(returncode=0, stdout=b"", stderr=b"")
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            (project / "Cargo.lock").write_text("version = 4\n")
            self.assertIsNone(ensure_cargo_lockfile(project, {}))
            run.assert_called_once_with(
                ["cargo", "metadata", "--format-version", "1", "--locked"],
                cwd=project, env={}, capture_output=True, timeout=180
            )

    @patch("review_pr.subprocess.run")
    def test_stale_cargo_lockfile_is_never_regenerated(self, run):
        run.return_value = Mock(returncode=1, stdout=b"", stderr=b"cannot update the lock file")
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            (project / "Cargo.lock").write_text("version = 3\n")
            with self.assertRaisesRegex(RuntimeError, "will not be regenerated"):
                ensure_cargo_lockfile(project, {})
            run.assert_called_once()
            self.assertEqual((project / "Cargo.lock").read_text(), "version = 3\n")

    @patch("review_pr.subprocess.run")
    def test_other_cargo_metadata_errors_remain_fail_closed(self, run):
        run.return_value = Mock(returncode=1, stdout=b"", stderr=b"network unavailable")
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            (project / "Cargo.lock").write_text("version = 4\n")
            with self.assertRaises(RuntimeError):
                ensure_cargo_lockfile(project, {})
            run.assert_called_once()

    @patch.dict("review_pr.os.environ", {"RUSTUP_HOME": "/custom/rustup", "RUSTUP_TOOLCHAIN": "nightly"})
    def test_cargo_environment_preserves_toolchain_selection(self):
        env = cargo_env(Path("/tmp/review"))
        self.assertEqual(env["RUSTUP_HOME"], "/custom/rustup")
        self.assertEqual(env["RUSTUP_TOOLCHAIN"], "nightly")
        self.assertEqual(env["HOME"], "/tmp/review")

    def test_mir_requires_explicit_trust_before_network(self):
        import subprocess
        script = Path(__file__).with_name("review_pr.py")
        result = subprocess.run(
            ["python3", "-B", str(script), "https://github.com/a/b/pull/1", "--entry", "f", "--mir"],
            capture_output=True, text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("--mir requires --trust-builds", result.stderr)

    @patch("review_pr.git")
    def test_archive_must_preserve_tracked_lock(self, git):
        data = b"version = 4\n"
        digest = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()
        git.return_value.stdout = f"100644 blob {digest}\tCargo.lock\n".encode()
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp)
            with self.assertRaisesRegex(RuntimeError, "missing the tracked"):
                check_archived_lock(project, "a" * 40, project)
            (project / "Cargo.lock").write_bytes(data)
            check_archived_lock(project, "a" * 40, project)
            (project / "Cargo.lock").write_bytes(b"version = 3\n")
            with self.assertRaisesRegex(RuntimeError, "differs from the tracked"):
                check_archived_lock(project, "a" * 40, project)


if __name__ == "__main__":
    unittest.main()
