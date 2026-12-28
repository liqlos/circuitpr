use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn source_diff_preserves_pr_scope_and_distinguishing_example() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname=\"diff-test\"\nversion=\"0.1.0\"\nedition=\"2024\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("src/lib.rs"),
        "pub fn f(x: u32) -> u32 { x + 1 }\n",
    )
    .unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    let base = git(root, &["rev-parse", "HEAD"]);
    fs::write(
        root.join("src/lib.rs"),
        "pub fn f(x: u32) -> u32 { x + 2 }\n",
    )
    .unwrap();
    git(root, &["commit", "-qam", "since"]);
    let since = git(root, &["rev-parse", "HEAD"]);
    fs::write(
        root.join("src/lib.rs"),
        "pub fn f(x: u32) -> u32 { x + 3 }\n",
    )
    .unwrap();
    git(root, &["commit", "-qam", "head"]);
    let head = git(root, &["rev-parse", "HEAD"]);
    let observations = root.join("observations.json");
    fs::write(
        &observations,
        format!(
            "{{\"base\":\"{since}\",\"head\":\"{head}\",\"scope\":\"test\",\"columns\":[\"case\",\"before\",\"after\"],\"rows\":[[\"change\",\"1\",\"3\"]]}}"
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_circuit"))
        .arg("-C")
        .arg(root)
        .args(["diff", "--base", &base, "--head", &head, "--since", &since])
        .args([
            "--entry",
            "f",
            "--pr",
            "https://github.com/example/lib/pull/7",
        ])
        .args(["--title", "Smoke", "--observations"])
        .arg(&observations)
        .args(["--budget", "2s", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["base"], base);
    assert_eq!(report["since"], since);
    assert_eq!(report["head"], head);
    assert_eq!(report["pr"], "https://github.com/example/lib/pull/7");
    assert_eq!(report["title"], "Smoke");
    assert_eq!(report["full_changes"].as_array().unwrap().len(), 1);
    assert_eq!(report["changes"].as_array().unwrap().len(), 1);
    assert_eq!(report["observations"]["rows"][0][2], "3");
    assert!(
        report["view"]["schema"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["id"] == "f")
    );
    assert!(
        report["implementation"]["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|check| check["status"] == "refuted" && check["example"]["differs"] == true)
    );
    assert_eq!(report["after"]["engine"], "source");
}
