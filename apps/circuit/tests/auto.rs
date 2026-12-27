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

fn review(root: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_circuit"))
        .arg("-C")
        .arg(root)
        .args(["review", "--json"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn renamed_functions_and_unmapped_changes_are_visible_after_a_review() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    fs::write(root.join("old.rs"), "const LIMIT: i32 = 1;\nfn value() -> i32 {\n    1\n}\nfn helper() -> i32 {\n    let first = 10;\n    let second = 20;\n    first + second\n}\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    let base = git(root, &["rev-parse", "HEAD"]);
    git(root, &["mv", "old.rs", "new.rs"]);
    fs::write(root.join("new.rs"), "const LIMIT: i32 = 2;\nfn value() -> i32 {\n    1\n}\nfn helper() -> i32 {\n    let first = 10;\n    let second = 20;\n    first + second\n}\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "rename"]);
    let seen = git(root, &["rev-parse", "HEAD"]);
    fs::write(root.join("new.rs"), "const LIMIT: i32 = 2;\nfn value() -> i32 {\n    3\n}\nfn helper() -> i32 {\n    let first = 10;\n    let second = 20;\n    first + second\n}\n").unwrap();
    fs::write(root.join("extra.rs"), "fn extra() -> bool { true }\n").unwrap();
    fs::write(root.join("notes.txt"), "new notes\n").unwrap();
    let r = review(root, &["--base", &base, "--since", &seen]);
    assert_eq!(r["base"], base);
    assert_eq!(r["since"], seen);
    assert_eq!(r["full_changes"].as_array().unwrap().len(), 4);
    let files = r["files"].as_array().unwrap();
    assert!(
        files
            .iter()
            .any(|f| f["path"] == "notes.txt" && !f["note"].is_null())
    );
    assert!(
        files
            .iter()
            .any(|f| f["path"] == "extra.rs" && f["status"] == "?")
    );
    assert!(
        files
            .iter()
            .any(|f| f["path"] == "new.rs" && f["sections"][0] == "value")
    );
    let full = review(root, &["--base", &base]);
    let renamed = full["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "new.rs")
        .unwrap();
    assert_eq!(renamed["before_path"], "old.rs");
    assert_eq!(renamed["uncovered_before"][0]["start"], 1);
    assert_eq!(renamed["uncovered_after"][0]["start"], 1);
    assert_eq!(full["before"][0]["flow"]["name"], "value");
    assert_eq!(full["after"].as_array().unwrap().len(), 2);
}

#[test]
fn rewritten_review_history_is_disclosed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    fs::write(root.join("a.rs"), "fn f() -> u8 { 1 }\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    let base = git(root, &["rev-parse", "HEAD"]);
    fs::write(root.join("a.rs"), "fn f() -> u8 { 2 }\n").unwrap();
    git(root, &["commit", "-qam", "reviewed"]);
    let seen = git(root, &["rev-parse", "HEAD"]);
    git(root, &["checkout", "--detach", "-q", &base]);
    let r = review(root, &["--base", &base, "--since", &seen]);
    assert!(r["scope"].as_str().unwrap().contains("расходится"));
    assert_eq!(r["files"][0]["sections"][0], "f");
}

#[test]
fn scalar_check_reports_unsupported_and_budget_without_claiming_proof() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    fs::write(
        root.join("a.rs"),
        "fn f(x: u8) -> u8 { x }\nfn unknown(x: u8) -> u8 { opaque!(x) }\n",
    )
    .unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(
        root.join("a.rs"),
        "fn f(x: u8) -> u8 { 1 }\nfn unknown(x: u8) -> u8 { opaque!(x + 1) }\n",
    )
    .unwrap();
    let no_budget = review(root, &["--budget", "0s"]);
    assert!(
        no_budget["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["status"] == "open")
    );
    let r = review(root, &[]);
    let checks = r["checks"].as_array().unwrap();
    let changed = checks.iter().find(|c| c["function"] == "f").unwrap();
    assert_ne!(changed["status"], "proved");
    if changed["status"] == "refuted" {
        assert_eq!(changed["example"]["differs"], true);
        assert!(changed["example"].get("inputs").is_some());
    }
    let unsupported = checks.iter().find(|c| c["function"] == "unknown").unwrap();
    assert_eq!(unsupported["status"], "open");
    assert!(unsupported.get("example").is_none());
}

#[cfg(unix)]
#[test]
fn working_tree_symlinks_are_reported_without_reading_the_target() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    fs::write(root.join("base.rs"), "fn base() {}\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(
        outside.path().join("secret.rs"),
        "fn secret() -> u8 { 42 }\n",
    )
    .unwrap();
    symlink(outside.path().join("secret.rs"), root.join("link.rs")).unwrap();
    let r = review(root, &[]);
    let link = r["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "link.rs")
        .unwrap();
    assert!(!link["note"].is_null());
    assert!(r["after"].as_array().unwrap().is_empty());
}

#[test]
fn staged_deletion_recreated_in_worktree_is_one_change() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    fs::write(root.join("a.rs"), "fn f() -> u8 { 1 }\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    git(root, &["rm", "-q", "a.rs"]);
    fs::write(root.join("a.rs"), "fn f() -> u8 { 2 }\n").unwrap();
    let r = review(root, &[]);
    assert_eq!(r["files"].as_array().unwrap().len(), 1);
    assert_eq!(r["files"][0]["status"], "M");
    assert_eq!(r["files"][0]["sections"][0], "f");
}

#[cfg(unix)]
#[test]
fn review_does_not_execute_configured_git_filters() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    fs::write(root.join(".gitattributes"), "*.rs filter=trap\n").unwrap();
    fs::write(root.join("a.rs"), "fn f() -> u8 { 1 }\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    let marker = root.join("filter-executed");
    let filter = format!("touch '{}'; cat", marker.display());
    git(root, &["config", "filter.trap.clean", &filter]);
    git(root, &["config", "filter.trap.required", "true"]);
    fs::write(root.join("a.rs"), "fn f() -> u8 { 200 }\n").unwrap();
    let r = review(root, &[]);
    assert!(!marker.exists());
    assert!(
        r["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == "a.rs")
    );
}

#[test]
fn batch_reads_only_requested_regular_utf8_blobs_across_chunks() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    for i in 0..140 {
        fs::write(
            root.join(format!("f{i:03}.rs")),
            format!("fn f() -> u16 {{ {i} }}\n"),
        )
        .unwrap();
    }
    fs::write(root.join("[literal].rs"), "fn literal() {}\n").unwrap();
    fs::write(root.join("binary.rs"), [0xff, 0x00, 0xfe]).unwrap();
    fs::write(root.join("not-requested.rs"), "fn hidden() {}\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    let names: Vec<_> = (0..140).map(|i| format!("f{i:03}.rs")).collect();
    let mut paths: Vec<_> = names.iter().map(String::as_str).collect();
    paths.extend([
        "[literal].rs",
        "binary.rs",
        "missing.rs",
        "../outside.rs",
        "f001.rs",
    ]);
    let files = circuit_patch::review_blobs(root, "HEAD", &paths).unwrap();
    assert_eq!(files.len(), 141);
    for i in 0..140 {
        assert_eq!(files[&names[i]], format!("fn f() -> u16 {{ {i} }}\n"));
    }
    assert_eq!(files["[literal].rs"], "fn literal() {}\n");
    assert!(!files.contains_key("not-requested.rs"));
}

#[test]
fn predicate_scope_excludes_shadowed_parameters_and_unwraps_once() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    let src = r#"
struct Widget;
impl Widget {
    fn lines(&self,width:u16) -> usize {
        if width < 1 { return 0; }
        self.words()
    }
    fn shadowed(&self,width:u16) -> usize {
        let width = self.to_signed(width);
        if width < 1 { return 0; }
        self.words()
    }
    fn cost(&self,width:i16)->usize{
        if width < 1 { return 0; }
        self.words()
    }
    fn load(&self)->Option<u32>{
        let amount=self.old()?;
        Some(amount)
    }
}
"#;
    fs::write(root.join("a.rs"), src).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(
        root.join("a.rs"),
        src.replace("width < 1", "width == 0")
            .replace("self.old()", "self.new()"),
    )
    .unwrap();
    let data = review(root, &[]);
    let items = data["shifts"].as_array().unwrap();
    let at = |name: &str| {
        items
            .iter()
            .find(|item| {
                let ix = item["after"]["section"].as_u64().unwrap() as usize;
                data["after"][ix]["flow"]["name"] == name
            })
            .unwrap()
    };
    assert!(at("Widget::shadowed").get("decision").is_none());
    assert_eq!(
        items
            .iter()
            .filter(|s| s["after"]["text"].as_str().unwrap().contains("self.new()"))
            .count(),
        1
    );
    if Command::new(circuit::verify::solver())
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        assert_eq!(at("Widget::lines")["decision"]["status"], "proved");
        assert_eq!(at("Widget::cost")["decision"]["status"], "refuted");
        let witness = &at("Widget::cost")["decision"]["witness"];
        assert!(witness["inputs"]["width"]["i16"].as_i64().unwrap() < 0);
        assert_eq!(witness["before"], true);
        assert_eq!(witness["after"], false);
    }
    let disabled = review(root, &["--budget", "0"]);
    assert!(
        disabled["shifts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x.get("decision").is_none())
    );
}

#[test]
fn rejects_stale_observations_after_another_commit() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    let commit = |number: u8| {
        fs::write(root.join("a.rs"), format!("fn f()->u8{{{number}}}")).unwrap();
        git(root, &["add", "a.rs"]);
        git(root, &["commit", "-qm", "number"]);
        git(root, &["rev-parse", "HEAD"])
    };
    let base = commit(1);
    let old = commit(2);
    let head = commit(3);
    let evidence = root.join("samples.json");
    fs::write(
        &evidence,
        serde_json::to_string(&serde_json::json!({
            "base":old, "head":head,"scope":"f", "columns":["x"],"rows":[["3"]]
        }))
        .unwrap(),
    )
    .unwrap();
    let at = evidence.to_str().unwrap();
    let r = review(
        root,
        &[
            "--base",
            &base,
            "--since",
            &old,
            "--head",
            "HEAD",
            "--observations",
            at,
        ],
    );
    assert_eq!(r["observations"]["base"], old);
    for args in [
        vec!["--base", &base, "--head", "HEAD"],
        vec!["--base", &old],
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_circuit"))
            .arg("-C")
            .arg(root)
            .arg("review")
            .args(args)
            .args(["--observations", at])
            .output()
            .unwrap();
        assert!(!o.status.success());
        assert!(
            String::from_utf8_lossy(&o.stderr)
                .contains("Наблюдения относятся к другой паре версий")
        );
    }
}

fn history_dir() -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q"]);
    git(repo.path(), &["config", "user.name", "Reader"]);
    git(
        repo.path(),
        &["config", "user.email", "reader@example.invalid"],
    );
    repo
}

fn save(root: &Path) -> String {
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "revision"]);
    git(root, &["rev-parse", "HEAD"])
}

#[test]
fn localizes_an_exit_and_a_receiver_change_without_assuming_equivalence() {
    let tmp = history_dir();
    let file = tmp.path().join("lib.rs");
    let source = r#"
fn configure(d: &Device) {
    d.regs().data().modify(|w| w.enable());
}
fn take(a: Option<i32>) -> Option<()> {
    if a.is_none() { return None; }
    Some(())
}
fn unrelated(a: Option<i32>, b: Option<i32>) -> Option<()> {
    if a.is_none() { return None; }
    Some(())
}"#;
    fs::write(&file, source).unwrap();
    save(tmp.path());
    let after = source
        .replace(".modify(", ".write(")
        .replacen("if a.is_none() { return None; }", "a?;", 1)
        .replace("if a.is_none() { return None; }", "b?;");
    fs::write(&file, after).unwrap();
    let report = review(tmp.path(), &[]);
    let changes = report["shifts"].as_array().unwrap();
    assert!(changes.iter().any(|s| {
        s["before"]["text"]
            .as_str()
            .is_some_and(|t| t.contains(".modify("))
            && s["after"]["text"]
                .as_str()
                .is_some_and(|t| t.contains(".write("))
    }));
    let exits = changes
        .iter()
        .filter(|s| s["kind"] == "propagation")
        .collect::<Vec<_>>();
    assert_eq!(exits.len(), 1);
    assert!(
        exits[0]["before"]["text"]
            .as_str()
            .unwrap()
            .contains("None")
    );
    assert_eq!(exits[0]["after"]["text"], "a?");
    assert!(exits[0].get("decision").is_none());
}

#[test]
fn docs_syntax_data_and_assertions_remain_distinct() {
    let tmp = history_dir();
    let root = tmp.path();
    let write = |word: &str, condition: &str| {
        fs::write(
            root.join("docs.rs"),
            format!("/// {word}\npub fn x() {{}}\n"),
        )
        .unwrap();
        fs::write(
            root.join("space.rs"),
            format!("// {word}\npub fn x() {{}}\n"),
        )
        .unwrap();
        fs::write(
            root.join("data.rs"),
            format!("const HELP: &str = r#\"\n/// {word}\n\"#;\n"),
        )
        .unwrap();
        fs::write(
            root.join("test.rs"),
            format!("#[test]\nfn value() {{\n    {condition}\n    assert!(ok());\n}}\n"),
        )
        .unwrap();
    };
    write("old", "assert!(list.len() >= 3);");
    save(root);
    write("new", "assert_eq!(list.len(), 3);");
    let data = review(root, &[]);
    let file = |name: &str| {
        data["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == name)
            .unwrap()
    };
    assert_eq!(file("docs.rs")["text_change"], "documentation");
    assert_eq!(file("space.rs")["text_change"], "same_syntax");
    assert!(file("data.rs")["text_change"].is_null());
    for side in ["before", "after"] {
        assert_eq!(data["assertions"][side].as_array().unwrap().len(), 1);
        assert!(
            data["assertions"][side][0]["text"]
                .as_str()
                .unwrap()
                .contains("list.len()")
        );
    }
}

#[test]
fn return_to_a_review_preserves_reverts_and_the_discussed_file() {
    let temp = history_dir();
    let p = temp.path();
    let change = |name: &str, n: u8| {
        fs::write(
            p.join(name),
            format!("fn answer() {{\n    assert_eq!(answer_of(), {n});\n}}\n"),
        )
        .unwrap()
    };
    change("cancelled.rs", 0);
    change("kept.rs", 1);
    let base = save(p);
    change("cancelled.rs", 2);
    change("kept.rs", 3);
    let seen = save(p);
    change("cancelled.rs", 0);
    change("kept.rs", 4);
    let head = save(p);
    let args = ["--base", &base, "--head", &head, "--since", &seen];
    let mut discussed = args.to_vec();
    discussed.extend(["--review-path", "cancelled.rs"]);
    let data = review(p, &discussed);
    assert_eq!(data["files"][0]["path"], "cancelled.rs");
    assert_eq!(data["files"][0]["in_full_diff"], false);
    assert_eq!(data["files"][0]["discussed"], true);
    assert_eq!(data["files"][1]["in_full_diff"], true);
    assert_eq!(data["assertions"]["before"].as_array().unwrap().len(), 2);
    let message = |a: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_circuit"))
            .arg("-C")
            .arg(p)
            .args(["review", "--brief"])
            .args(a)
            .output()
            .unwrap();
        assert!(o.status.success());
        String::from_utf8(o.stdout).unwrap()
    };
    let brief = message(&args);
    assert!(
        brief.contains("kept.rs") && !brief.contains("cancelled.rs"),
        "{brief}"
    );
    assert!(message(&discussed).contains("cancelled.rs"));
    let latest = review(p, &["--base", &base, "--head", &head, "--since", &head]);
    assert!(latest["files"].as_array().unwrap().is_empty());
    assert_eq!(latest["full_changes"].as_array().unwrap().len(), 1);
}

#[test]
fn compares_unique_targets_across_argument_changes_but_skips_repeated_calls() {
    let tmp = history_dir();
    let path = tmp.path().join("lib.rs");
    let body = |flag: &str, item: &str, a: u8, b: u8| {
        format!(
            r#"
fn sizes(device: &Device) {{
    device.port().modify(|w| {{
        w.enable({flag});
    }});
    device.set({a});
    device.set({b});
    Builder::new("{}")
        .option("format", "{item}")
        .finish();
}}
"#,
            "x".repeat(260)
        )
    };
    fs::write(&path, body("false", "old", 4, 5)).unwrap();
    save(tmp.path());
    fs::write(&path, body("true", "new", 6, 7)).unwrap();
    let report = review(tmp.path(), &[]);
    let all = report["shifts"].as_array().unwrap();
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(all.iter().any(
        |s| s["before"]["text"] == "w.enable(false)" && s["after"]["text"] == "w.enable(true)"
    ));
    let line = all.iter().find(|s| s["kind"] == "call_line").unwrap();
    assert_eq!(line["before"]["text"], ".option(\"format\", \"old\")");
    assert_eq!(line["after"]["text"], ".option(\"format\", \"new\")");
    assert_eq!(line["after"]["line"], 9);
}

#[test]
fn local_overflow_change_is_conditional_on_a_common_typed_value() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    let before = r#"
fn timer(t:u32)->u16 { (external(t) / 12) as u16 - 1 }
fn signed(t:i8)->i8 { t + 3 }
fn wrapped(t:u8)->u8 { let y=t - 9; y }
fn changed(t:u32)->u16 { (other(t) / 12) as u16 - 1 }
fn custom(t:Value)->Value { t - 1 }
fn shadow(t:u8)->u16 { let t=convert(t); t - 1 }
fn different(t:u32)->u32 { t - 1 }
"#;
    let after = r#"
fn timer(t:u32)->u16 { ((external(t) / 12) as u16).saturating_sub(1) }
fn signed(t:i8)->i8 { t.saturating_add(3) }
fn wrapped(t:u8)->u8 { let y=t.wrapping_sub(9); y }
fn changed(t:u32)->u16 { ((other(t) / 13) as u16).saturating_sub(1) }
fn custom(t:Value)->Value { t.saturating_sub(1) }
fn shadow(t:u8)->u16 { let t=convert(t); t.saturating_sub(1) }
fn different(t:u32)->u32 { t.saturating_sub(2) }
"#;
    fs::write(root.join("a.rs"), before).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(root.join("a.rs"), after).unwrap();
    let data = review(root, &[]);
    let results = data["shifts"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| {
            let i = s["after"]["section"].as_u64()? as usize;
            Some((
                data["after"][i]["flow"]["name"].as_str()?,
                s.get("arithmetic")?,
            ))
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(results.len(), 3);
    let timer = results["timer"];
    assert_eq!(timer["from"], "0");
    assert_eq!(timer["to"], "0");
    assert_eq!(timer["profiles"][0]["before"], "Паника");
    assert_eq!(timer["profiles"][1]["before"], "65535");
    assert_eq!(timer["profiles"][1]["after"], "0");
    assert_eq!(results["signed"]["from"], "125");
    assert_eq!(results["signed"]["to"], "127");
    assert_eq!(results["signed"]["profiles"][1]["before"], "-128");
    assert_eq!(
        results["wrapped"]["profiles"][1]["before"],
        results["wrapped"]["profiles"][1]["after"]
    );
    let off = review(root, &["--budget", "0"]);
    assert!(
        off["shifts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s.get("arithmetic").is_none())
    );
}

#[test]
fn automatic_review_compares_nested_helpers_only_when_their_bodies_are_known() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Circuit test"]);
    git(root, &["config", "user.email", "circuit@example.invalid"]);
    let source = "fn inner(x: bool) -> bool { !x }\nfn helper(x: bool) -> bool { inner(x) }\nfn f(x: bool) -> bool { helper(x) }\n";
    fs::write(root.join("a.rs"), source).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    let status = |body: &str| {
        fs::write(root.join("a.rs"), source.replace("{ helper(x) }", body)).unwrap();
        let r = review(root, &[]);
        r["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["function"] == "f")
            .unwrap()["status"]
            .clone()
    };
    assert_eq!(status("{ !x }"), "proved");
    assert_eq!(status("{ external(x) }"), "open");
}

#[test]
fn methods_order_and_isolated_loops_are_distinct_claims() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Local"]);
    git(root, &["config", "user.email", "local@example.invalid"]);
    let before = r#"mod m {
    pub struct Counters { a:u8,b:u8 }
    impl Counters {
        pub fn total(&self)->u8 { self.a + self.b }
        pub fn tick(x:u8)->u8 {x+1}
    }
}
async fn publish(){ for msg in items { if ready { wake(); *slot = Done(msg); } else { hidden!() } } }
fn disjoint(v:bool){ if v { a(); } else { b(); } }
fn duplicate(){a();b();a();}
"#;
    let arithmetic = r#"use other::*;
pub fn split(mut value:u8)->(u8,u8) {
    let mut count:u8=0;
    while value>=10 {count+=1;value-=10;}
    (count,(count<<4)|value)
}
mod std { pub mod cmp { pub fn min(a:u8,b:u8)->u8 { if a>b {a} else {b} } } }
pub fn cap(x:u8)->u8 {std::cmp::min(x,5)}
"#;
    fs::write(root.join("logic.rs"), before).unwrap();
    fs::write(root.join("math.rs"), arithmetic).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    fs::write(
        root.join("logic.rs"),
        before
            .replace("self.a + self.b", "self.b + self.a")
            .replace("x+1", "x+2")
            .replace(
                "wake(); *slot = Done(msg);",
                "let Old(w)=replace(slot,Done(msg)) else { return; }; wake();",
            )
            .replace("if v { a(); } else { b(); }", "if v { b(); } else { a(); }")
            .replace("a();b();a();", "b();a();a();"),
    )
    .unwrap();
    fs::write(
        root.join("math.rs"),
        arithmetic
            .replace("(count,(count<<4)|value)", "(count,value)")
            .replace("std::cmp::min(x,5)", "if x < 5 {x} else {5}"),
    )
    .unwrap();
    let r = review(root, &[]);
    let fetch = |id: &str| {
        r["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["function"] == id)
            .unwrap()
    };
    assert_eq!(fetch("m::Counters::total")["method"], "source-fields");
    assert_eq!(fetch("m::Counters::total")["status"], "proved");
    assert_eq!(fetch("m::Counters::tick")["status"], "refuted");
    let result = fetch("publish");
    assert_eq!(result["status"], "open");
    assert_eq!(
        result["trace"]["reordered"][0]["before"][0]["text"],
        "wake()"
    );
    assert_eq!(
        result["trace"]["reordered"][0]["after"][0]["text"],
        "Done(msg)"
    );
    for id in ["disjoint", "duplicate"] {
        assert!(fetch(id)["trace"].get("reordered").is_none())
    }
    assert!(fetch("cap").get("fragment").is_none());
    let math = fetch("split");
    assert_eq!(math["status"], "open");
    assert_eq!(math["fragment"]["status"], "refuted");
    assert_eq!(
        math["fragment"]["ranges"],
        serde_json::json!([{"start":10,"end":159},{"start":170,"end":255}])
    );
    let off = review(root, &["--budget", "0"]);
    assert!(
        off["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["status"] == "open"
                && c.get("trace").is_none()
                && c.get("fragment").is_none())
    );
}
