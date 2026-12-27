//! Reviewed text patches and read-only Git snapshots. No operation commits or checks out files.
use anyhow::{Context, Result, bail, ensure};
use cap_std::{ambient_authority, fs::Dir};
use serde::{Deserialize, Serialize};
use similar::TextDiff;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufRead, BufReader, Read, Write},
    path::{Component, Path},
    process::{Command, Stdio},
};

const JOURNAL: &str = ".circuit-transaction";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub changes: Vec<Change>,
    /// All inputs used to produce the proposal, including unchanged files.
    pub inputs: BTreeMap<String, String>,
}

fn valid(path: &str) -> Result<()> {
    ensure!(
        !path.is_empty() && !path.contains('\\') && !path.contains('\0'),
        "invalid path {path:?}"
    );
    let p = Path::new(path);
    ensure!(
        p.components().all(|c| matches!(c, Component::Normal(_))),
        "invalid path {path:?}"
    );
    ensure!(
        path.split('/')
            .all(|p| !p.is_empty() && p != "." && p != ".."),
        "invalid path {path:?}"
    );
    ensure!(
        !matches!(path.split('/').next(), Some(".git" | JOURNAL)),
        "reserved path {path:?}"
    );
    Ok(())
}

impl Plan {
    /// Both maps describe the same selected scope. Missing entries in `after` are deletions.
    pub fn between(
        before: &BTreeMap<String, String>,
        after: &BTreeMap<String, String>,
    ) -> Result<Self> {
        let paths: BTreeSet<_> = before.keys().chain(after.keys()).collect();
        let mut changes = Vec::new();
        for path in paths {
            valid(path)?;
            let old = before.get(path).cloned();
            let new = after.get(path).cloned();
            if old != new {
                changes.push(Change {
                    path: path.clone(),
                    before: old,
                    after: new,
                });
            }
        }
        Ok(Self {
            changes,
            inputs: before.clone(),
        })
    }

    pub fn diff(&self) -> String {
        let mut out = String::new();
        for c in &self.changes {
            let old = if c.before.is_some() {
                format!("a/{}", c.path)
            } else {
                "/dev/null".into()
            };
            let new = if c.after.is_some() {
                format!("b/{}", c.path)
            } else {
                "/dev/null".into()
            };
            let diff = TextDiff::from_lines(
                c.before.as_deref().unwrap_or(""),
                c.after.as_deref().unwrap_or(""),
            );
            out.push_str(&diff.unified_diff().header(&old, &new).to_string());
        }
        out
    }

    pub fn check(&self, root: &Path) -> Result<()> {
        self.check_dir(&open(root)?)
    }

    fn check_dir(&self, dir: &Dir) -> Result<()> {
        let mut seen = BTreeSet::new();
        for (path, expected) in &self.inputs {
            valid(path)?;
            ensure!(
                read(dir, path)?.as_ref() == Some(expected),
                "input changed: {path}"
            );
        }
        for c in &self.changes {
            valid(&c.path)?;
            ensure!(seen.insert(&c.path), "duplicate change: {}", c.path);
            ensure!(c.before != c.after, "empty change: {}", c.path);
            ensure!(
                self.inputs.get(&c.path) == c.before.as_ref(),
                "inconsistent input: {}",
                c.path
            );
            ensure!(
                read(dir, &c.path)? == c.before,
                "target changed: {}",
                c.path
            );
        }
        Ok(())
    }

    /// Undo using the same reviewed changes, provided no intervening edits conflict.
    pub fn inverse(&self) -> Self {
        let mut inputs = self.inputs.clone();
        for c in &self.changes {
            match &c.after {
                Some(text) => {
                    inputs.insert(c.path.clone(), text.clone());
                }
                None => {
                    inputs.remove(&c.path);
                }
            }
        }
        Self {
            inputs,
            changes: self
                .changes
                .iter()
                .map(|c| Change {
                    path: c.path.clone(),
                    before: c.after.clone(),
                    after: c.before.clone(),
                })
                .collect(),
        }
    }
}

fn open(root: &Path) -> Result<Dir> {
    Dir::open_ambient_dir(root, ambient_authority())
        .with_context(|| format!("open {}", root.display()))
}

#[cfg(unix)]
fn open_child(dir: &Dir, name: &str) -> Result<Dir> {
    use rustix::fs::{Mode, OFlags, openat};
    let fd = openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    Ok(Dir::from_std_file(fd.into()))
}

#[cfg(not(unix))]
fn open_child(dir: &Dir, name: &str) -> Result<Dir> {
    let meta = dir.symlink_metadata(name)?;
    ensure!(
        meta.is_dir() && !meta.file_type().is_symlink(),
        "unsafe directory"
    );
    Ok(dir.open_dir(name)?)
}

#[cfg(unix)]
fn read_file(dir: &Dir, name: &str) -> Result<String> {
    use rustix::fs::{Mode, OFlags, openat};
    let fd = openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )?;
    let mut file = std::fs::File::from(fd);
    ensure!(file.metadata()?.is_file(), "not a regular file: {name}");
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    Ok(text)
}

#[cfg(not(unix))]
fn read_file(dir: &Dir, name: &str) -> Result<String> {
    Ok(dir.read_to_string(name)?)
}

/// Resolve each directory separately and reject symlinks, including dangling ones.
/// Capability-relative access confines resolution to the opened directory.
fn parent(dir: &Dir, path: &str, create: bool) -> Result<Option<(Dir, String)>> {
    valid(path)?;
    let mut here = dir.try_clone()?;
    let mut parts: Vec<_> = path.split('/').collect();
    let name = parts.pop().unwrap().to_string();
    for part in parts {
        match here.symlink_metadata(part) {
            Ok(m) => ensure!(
                !m.file_type().is_symlink() && m.is_dir(),
                "unsafe directory: {path}"
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if !create {
                    return Ok(None);
                }
                here.create_dir(part)?;
            }
            Err(e) => return Err(e.into()),
        }
        here = open_child(&here, part)?;
    }
    Ok(Some((here, name)))
}

fn read(dir: &Dir, path: &str) -> Result<Option<String>> {
    let Some((parent, name)) = parent(dir, path, false)? else {
        return Ok(None);
    };
    match parent.symlink_metadata(&name) {
        Ok(m) => {
            ensure!(
                m.is_file() && !m.file_type().is_symlink(),
                "unsafe file: {path}"
            );
            Ok(Some(read_file(&parent, &name)?))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn write_target(dir: &Dir, path: &str, value: Option<&str>) -> Result<()> {
    let Some((parent, name)) = parent(dir, path, value.is_some())? else {
        return Ok(());
    };
    // Reject symlinks even when the operation would replace or delete them.
    let permissions = match parent.symlink_metadata(&name) {
        Ok(m) => {
            ensure!(
                m.is_file() && !m.file_type().is_symlink(),
                "unsafe file: {path}"
            );
            Some(m.permissions())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    if let Some(value) = value {
        let temp = format!(".circuit-write-{}", unique());
        let mut file = create_new(&parent, &temp)?;
        file.write_all(value.as_bytes())?;
        if let Some(p) = permissions {
            file.set_permissions(p)?;
        }
        file.sync_all()?;
        drop(file);
        if let Err(e) = parent.rename(&temp, &parent, &name) {
            let _ = parent.remove_file(&temp);
            return Err(e.into());
        }
    } else if permissions.is_some() {
        parent.remove_file(name)?;
    }
    Ok(())
}

fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

fn create_new(dir: &Dir, path: &str) -> Result<cap_std::fs::File> {
    let mut options = cap_std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    Ok(dir.open_with(path, &options)?)
}

/// Apply only the exact reviewed plan. A journal permits rollback after interruption.
/// Concurrent external edits are detected before each write and retained during recovery.
pub fn apply(root: &Path, plan: &Plan) -> Result<()> {
    // Lock the repository directory itself, so a crashed process releases the lock.
    let _lock = lock(root)?;
    let dir = open(root)?;
    plan.check_dir(&dir)?;
    if plan.changes.is_empty() {
        return Ok(());
    }
    dir.create_dir(JOURNAL)
        .context("another transaction exists; run recover first")?;
    let journal = open_child(&dir, JOURNAL)?;
    let result = (|| -> Result<()> {
        let bytes = serde_json::to_vec(plan)?;
        let mut file = create_new(&journal, "plan.tmp")?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        journal.rename("plan.tmp", &journal, "plan.json")?;
        // The journal is complete before the first project file is changed.
        for (index, c) in plan.changes.iter().enumerate() {
            ensure!(
                read(&dir, &c.path)? == c.before,
                "target changed during apply: {}",
                c.path
            );
            let marker = create_new(&journal, &format!("started-{index}"))?;
            marker.sync_all()?;
            write_target(&dir, &c.path, c.after.as_deref())?;
        }
        let mut done = create_new(&journal, "done")?;
        done.write_all(b"committed")?;
        done.sync_all()?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            dir.remove_dir_all(JOURNAL)?;
            Ok(())
        }
        Err(e) => match recover_locked(root) {
            Ok(()) => Err(e),
            Err(re) => Err(e.context(format!("rollback requires attention: {re:#}"))),
        },
    }
}

/// Roll back an interrupted operation. Never overwrite a file differing from both versions.
pub fn recover(root: &Path) -> Result<()> {
    let _lock = lock(root)?;
    recover_locked(root)
}

fn lock(root: &Path) -> Result<std::fs::File> {
    let file = open(root)?.into_std_file();
    file.lock()
        .map_err(|e| anyhow::anyhow!("cannot lock repository transaction: {e}"))?;
    Ok(file)
}

fn recover_locked(root: &Path) -> Result<()> {
    let dir = open(root)?;
    let journal = match dir.symlink_metadata(JOURNAL) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Ok(m) => {
            ensure!(
                m.is_dir() && !m.file_type().is_symlink(),
                "unsafe transaction directory"
            );
            open_child(&dir, JOURNAL)?
        }
        Err(e) => return Err(e.into()),
    };
    if journal.try_exists("done")? {
        dir.remove_dir_all(JOURNAL)?;
        return Ok(());
    }
    let bytes = match journal.read("plan.json") {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            dir.remove_dir_all(JOURNAL)?;
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    let plan: Plan = serde_json::from_slice(&bytes).context("incomplete transaction journal")?;
    let mut conflicts = Vec::new();
    for (index, c) in plan.changes.iter().enumerate().rev() {
        if !journal.try_exists(format!("started-{index}"))? {
            continue;
        }
        valid(&c.path)?;
        let current = read(&dir, &c.path)?;
        if current == c.before {
            continue;
        }
        if current != c.after {
            conflicts.push(c.path.clone());
            continue;
        }
        write_target(&dir, &c.path, c.before.as_deref())?;
    }
    if !conflicts.is_empty() {
        bail!(
            "recovery preserved conflicting files: {}",
            conflicts.join(", ")
        );
    }
    dir.remove_dir_all(JOURNAL)?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitChange {
    /// Git's name-status code, or "?" for an untracked working-tree file.
    pub status: String,
    pub path: String,
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .context("run git")?;
    ensure!(
        out.status.success(),
        "git {}: {}",
        args.first().unwrap_or(&""),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out.stdout)
}

fn revision(root: &Path, rev: &str) -> Result<String> {
    ensure!(!rev.is_empty() && !rev.starts_with('-'), "invalid revision");
    let spec = format!("{rev}^{{commit}}");
    Ok(String::from_utf8(git(
        root,
        &["rev-parse", "--verify", "--end-of-options", &spec],
    )?)?
    .trim()
    .to_owned())
}

/// Resolve a revision once before reading any of its files.
pub fn resolve_revision(root: &Path, rev: &str) -> Result<String> {
    revision(root, rev)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewChange {
    pub status: String,
    pub path: String,
    pub before_path: Option<String>,
    pub after_path: Option<String>,
}

// Git may run configured clean filters or an fsmonitor hook while examining
// the working tree. Review reads raw files and must not execute those programs.
fn review_git(root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let config = Command::new("git")
        .current_dir(root)
        .args([
            "config",
            "--name-only",
            "--get-regexp",
            r"^filter\..*\.(clean|process|required)$",
        ])
        .output()
        .context("read Git filter configuration")?;
    ensure!(
        config.status.success() || config.status.code() == Some(1),
        "git config failed"
    );
    let names: BTreeSet<_> = std::str::from_utf8(&config.stdout)?
        .lines()
        .filter_map(|name| name.rsplit_once('.').map(|(base, _)| base))
        .collect();
    let mut cmd = Command::new("git");
    cmd.current_dir(root).args(["-c", "core.fsmonitor=false"]);
    for name in names {
        for value in [
            format!("{name}.clean="),
            format!("{name}.process="),
            format!("{name}.required=false"),
        ] {
            cmd.args(["-c", &value]);
        }
    }
    let out = cmd.args(args).output().context("run Git review")?;
    ensure!(
        out.status.success(),
        "git {}: {}",
        args[0],
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out.stdout)
}

/// Changed paths with rename information. A missing head denotes the working tree.
pub fn review_changes(root: &Path, base: &str, head: Option<&str>) -> Result<Vec<ReviewChange>> {
    let base = revision(root, base)?;
    let head = head.map(|h| revision(root, h)).transpose()?;
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=dirty",
        "--find-renames",
        "--name-status",
        "-z",
        &base,
    ];
    if let Some(h) = &head {
        args.push(h);
    }
    args.push("--");
    let bytes = review_git(root, &args)?;
    let mut parts = bytes.split(|&b| b == 0).filter(|p| !p.is_empty());
    let mut changes = Vec::new();
    while let Some(status) = parts.next() {
        let status = std::str::from_utf8(status)?.to_owned();
        let first = std::str::from_utf8(parts.next().context("missing Git path")?)?.to_owned();
        let (before_path, after_path, path) = match status.as_bytes().first() {
            Some(b'R' | b'C') => {
                let next = std::str::from_utf8(parts.next().context("missing Git destination")?)?
                    .to_owned();
                (Some(first), Some(next.clone()), next)
            }
            Some(b'A') => (None, Some(first.clone()), first),
            Some(b'D') => (Some(first.clone()), None, first),
            _ => (Some(first.clone()), Some(first.clone()), first),
        };
        changes.push(ReviewChange {
            status,
            path,
            before_path,
            after_path,
        });
    }
    if head.is_none() {
        let untracked = review_git(root, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        for path in untracked.split(|&b| b == 0).filter(|p| !p.is_empty()) {
            let path = std::str::from_utf8(path)?.to_owned();
            if let Some(change) = changes
                .iter_mut()
                .find(|c| c.path == path && c.status == "D")
            {
                change.status = "M".into();
                change.after_path = Some(path);
            } else {
                changes.push(ReviewChange {
                    status: "?".into(),
                    path: path.clone(),
                    before_path: None,
                    after_path: Some(path),
                });
            }
        }
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(changes)
}

/// Read selected regular UTF-8 Git blobs without checking out or executing code.
pub fn review_blobs(root: &Path, rev: &str, paths: &[&str]) -> Result<BTreeMap<String, String>> {
    let paths: BTreeSet<_> = paths.iter().copied().filter(|p| valid(p).is_ok()).collect();
    if paths.is_empty() {
        return Ok(BTreeMap::new());
    }
    let rev = revision(root, rev)?;
    let mut hashes = BTreeMap::new();
    let mut chunk = Vec::new();
    let mut size = 0usize;
    let mut collect = |chunk: &[&str]| -> Result<()> {
        let mut args = vec!["--literal-pathspecs", "ls-tree", "-z", &rev, "--"];
        args.extend_from_slice(chunk);
        let tree = git(root, &args)?;
        for row in tree.split(|&b| b == 0).filter(|r| !r.is_empty()) {
            let tab = row
                .iter()
                .position(|&b| b == b'\t')
                .context("invalid ls-tree output")?;
            let meta = std::str::from_utf8(&row[..tab])?;
            let path = std::str::from_utf8(&row[tab + 1..]).context("non-UTF-8 Git path")?;
            if (meta.starts_with("100644 blob ") || meta.starts_with("100755 blob "))
                && chunk.contains(&path)
            {
                let hash = meta.split_whitespace().nth(2).context("missing blob ID")?;
                hashes.insert(path.to_owned(), hash.to_owned());
            }
        }
        Ok(())
    };
    for path in paths {
        if !chunk.is_empty() && (chunk.len() >= 128 || size + path.len() > 16_384) {
            collect(&chunk)?;
            chunk.clear();
            size = 0;
        }
        size += path.len() + 1;
        chunk.push(path);
    }
    if !chunk.is_empty() {
        collect(&chunk)?;
    }
    if hashes.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut batch = Command::new("git")
        .current_dir(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("start git cat-file")?;
    let mut stdin = batch.stdin.take().context("git stdin")?;
    let mut stdout = BufReader::new(batch.stdout.take().context("git stdout")?);
    let result = (|| -> Result<BTreeMap<String, String>> {
        let mut files = BTreeMap::new();
        for (path, hash) in hashes {
            writeln!(stdin, "{hash}")?;
            stdin.flush()?;
            let mut header = String::new();
            stdout.read_line(&mut header)?;
            let fields: Vec<_> = header.split_whitespace().collect();
            ensure!(
                fields.len() == 3 && fields[0] == hash && fields[1] == "blob",
                "invalid git blob header"
            );
            let mut bytes = vec![0; fields[2].parse()?];
            stdout.read_exact(&mut bytes)?;
            let mut newline = [0];
            stdout.read_exact(&mut newline)?;
            ensure!(newline == *b"\n", "invalid blob terminator");
            if !bytes.contains(&0)
                && let Ok(text) = String::from_utf8(bytes)
            {
                files.insert(path, text);
            }
        }
        Ok(files)
    })();
    drop(stdin);
    if result.is_err() {
        let _ = batch.kill();
    }
    let status = batch.wait()?;
    let files = result?;
    ensure!(status.success(), "git cat-file failed");
    Ok(files)
}

/// Read one regular Git blob.
pub fn review_blob(root: &Path, rev: &str, path: &str) -> Result<Option<String>> {
    Ok(review_blobs(root, rev, &[path])?.remove(path))
}

/// Read a regular working-tree file without following symlinks.
pub fn review_worktree(root: &Path, path: &str) -> Result<Option<String>> {
    if valid(path).is_err() {
        return Ok(None);
    }
    let dir = open(root)?;
    let Some((parent, name)) = (match parent(&dir, path, false) {
        Ok(p) => p,
        Err(_) => return Ok(None),
    }) else {
        return Ok(None);
    };
    match parent.symlink_metadata(&name) {
        Ok(m) if m.is_file() && !m.file_type().is_symlink() => {}
        _ => return Ok(None),
    }
    match read_file(&parent, &name) {
        Ok(text) if !text.contains('\0') => Ok(Some(text)),
        Ok(_) => Ok(None),
        Err(_) => Ok(None),
    }
}

pub fn is_ancestor(root: &Path, ancestor: &str, descendant: &str) -> Result<bool> {
    let ancestor = revision(root, ancestor)?;
    let descendant = revision(root, descendant)?;
    let status = Command::new("git")
        .current_dir(root)
        .args(["merge-base", "--is-ancestor", &ancestor, &descendant])
        .status()?;
    match status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => bail!("git merge-base failed"),
    }
}

/// Read tracked UTF-8 source and project metadata from a commit without checkout.
/// Symlinks, submodules, and binary files are excluded.
pub fn snapshot(root: &Path, rev: &str) -> Result<BTreeMap<String, String>> {
    let rev = revision(root, rev)?;
    let tree = git(root, &["ls-tree", "-rz", "--full-tree", &rev])?;
    let mut files = BTreeMap::new();
    let mut batch = Command::new("git")
        .current_dir(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("start git cat-file")?;
    let mut stdin = batch.stdin.take().context("git stdin")?;
    let mut stdout = BufReader::new(batch.stdout.take().context("git stdout")?);
    let result = (|| -> Result<()> {
        for row in tree.split(|&b| b == 0).filter(|r| !r.is_empty()) {
            let Some(tab) = row.iter().position(|&b| b == b'\t') else {
                bail!("invalid ls-tree output")
            };
            let meta = std::str::from_utf8(&row[..tab])?;
            let path = std::str::from_utf8(&row[tab + 1..]).context("non-UTF-8 Git path")?;
            if !(meta.starts_with("100644 blob ") || meta.starts_with("100755 blob ")) {
                continue;
            }
            if !is_source(path) {
                continue;
            }
            valid(path)?;
            let hash = meta.split_whitespace().last().context("missing blob id")?;
            writeln!(stdin, "{hash}")?;
            stdin.flush()?;
            let mut header = String::new();
            stdout.read_line(&mut header)?;
            let fields: Vec<_> = header.split_whitespace().collect();
            ensure!(
                fields.len() == 3 && fields[0] == hash && fields[1] == "blob",
                "invalid git blob header"
            );
            let size: usize = fields[2].parse()?;
            let mut bytes = vec![0; size];
            stdout.read_exact(&mut bytes)?;
            let mut newline = [0];
            stdout.read_exact(&mut newline)?;
            ensure!(newline == *b"\n", "invalid git blob terminator");
            if let Ok(text) = String::from_utf8(bytes)
                && !text.contains('\0')
            {
                files.insert(path.into(), text);
            }
        }
        Ok(())
    })();
    drop(stdin);
    if result.is_err() {
        let _ = batch.kill();
    }
    let status = batch.wait()?;
    result?;
    ensure!(status.success(), "git cat-file failed");
    Ok(files)
}

fn is_source(path: &str) -> bool {
    [
        ".rs",
        ".toml",
        ".lock",
        ".json",
        ".md",
        ".yaml",
        ".yml",
        ".gitignore",
        "rust-toolchain",
    ]
    .iter()
    .any(|suffix| path.ends_with(suffix))
}

fn parse_names(bytes: &[u8]) -> Result<Vec<GitChange>> {
    let mut fields = bytes.split(|&b| b == 0).filter(|f| !f.is_empty());
    let mut out = Vec::new();
    while let Some(status) = fields.next() {
        let path = fields.next().context("missing Git path")?;
        out.push(GitChange {
            status: std::str::from_utf8(status)?.into(),
            path: std::str::from_utf8(path)?.into(),
        });
    }
    Ok(out)
}

/// All changed paths, including files outside the model. Renames are represented as delete/add.
pub fn changed(root: &Path, base: &str, head: &str) -> Result<Vec<GitChange>> {
    let base = revision(root, base)?;
    let head = revision(root, head)?;
    parse_names(&git(
        root,
        &[
            "diff",
            "--no-renames",
            "--name-status",
            "-z",
            &base,
            &head,
            "--",
        ],
    )?)
}

/// Changes relative to a commit, including staged, unstaged, and untracked paths.
pub fn working_changes(root: &Path, base: &str) -> Result<Vec<GitChange>> {
    let base = revision(root, base)?;
    let mut changes = parse_names(&git(
        root,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--name-status",
            "-z",
            &base,
            "--",
        ],
    )?)?;
    let untracked = git(root, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    for path in untracked.split(|&b| b == 0).filter(|p| !p.is_empty()) {
        changes.push(GitChange {
            status: "?".into(),
            path: std::str::from_utf8(path)?.into(),
        });
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn files(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
        entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn review_apply_undo_and_stale_inputs() -> Result<()> {
        let root = tempdir()?;
        let p = root.path();
        fs::write(p.join("a.rs"), "old\n")?;
        fs::write(p.join("keep.rs"), "untouched\n")?;
        let before = files(&[("a.rs", "old\n"), ("keep.rs", "untouched\n")]);
        let after = files(&[
            ("a.rs", "new\n"),
            ("keep.rs", "untouched\n"),
            ("nested/new.rs", "created\n"),
        ]);
        let plan = Plan::between(&before, &after)?;
        assert!(plan.diff().contains("-old"));
        assert!(!p.join("nested").exists());
        fs::write(p.join("keep.rs"), "user edit\n")?;
        assert!(apply(p, &plan).is_err());
        assert_eq!(fs::read_to_string(p.join("a.rs"))?, "old\n");
        fs::write(p.join("keep.rs"), "untouched\n")?;
        apply(p, &plan)?;
        assert_eq!(fs::read_to_string(p.join("nested/new.rs"))?, "created\n");
        apply(p, &plan.inverse())?;
        assert_eq!(fs::read_to_string(p.join("a.rs"))?, "old\n");
        assert!(!p.join("nested/new.rs").exists());
        Ok(())
    }

    #[test]
    fn interrupted_transaction_preserves_intervening_edits() -> Result<()> {
        let root = tempdir()?;
        let p = root.path();
        let before = files(&[("a", "old"), ("b", "old")]);
        let after = files(&[("a", "new"), ("b", "new")]);
        let plan = Plan::between(&before, &after)?;
        fs::create_dir(p.join(JOURNAL))?;
        fs::write(
            p.join(JOURNAL).join("plan.json"),
            serde_json::to_vec(&plan)?,
        )?;
        fs::write(p.join(JOURNAL).join("started-0"), "")?;
        fs::write(p.join(JOURNAL).join("started-1"), "")?;
        fs::write(p.join("a"), "new")?;
        fs::write(p.join("b"), "user edit")?;
        assert!(recover(p).is_err());
        assert_eq!(fs::read_to_string(p.join("a"))?, "old");
        assert_eq!(fs::read_to_string(p.join("b"))?, "user edit");
        assert!(p.join(JOURNAL).exists());
        fs::write(p.join("b"), "old")?;
        recover(p)?;
        assert!(!p.join(JOURNAL).exists());
        Ok(())
    }

    #[test]
    fn traversal_and_reserved_paths_are_rejected() {
        for path in [
            "../outside",
            "/tmp/outside",
            "a/../b",
            ".git/config",
            ".circuit-transaction/x",
            "a//b",
            "a\\b",
        ] {
            assert!(
                Plan::between(&BTreeMap::new(), &files(&[(path, "x")])).is_err(),
                "{path}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_never_written() -> Result<()> {
        use std::os::unix::fs::symlink;
        let root = tempdir()?;
        let outside = tempdir()?;
        fs::write(outside.path().join("victim"), "safe")?;
        symlink(outside.path(), root.path().join("link"))?;
        symlink(outside.path().join("victim"), root.path().join("file"))?;
        for path in ["link/victim", "file"] {
            let plan = Plan::between(&BTreeMap::new(), &files(&[(path, "bad")]))?;
            assert!(apply(root.path(), &plan).is_err());
        }
        assert_eq!(fs::read_to_string(outside.path().join("victim"))?, "safe");
        Ok(())
    }

    fn command(root: &Path, args: &[&str]) -> Result<()> {
        git(root, args)?;
        Ok(())
    }

    #[test]
    fn git_history_and_untracked_without_checkout() -> Result<()> {
        let root = tempdir()?;
        let p = root.path();
        command(p, &["init", "-q"])?;
        command(p, &["config", "user.name", "Test"])?;
        command(p, &["config", "user.email", "test@example.invalid"])?;
        fs::write(p.join("a.rs"), "first")?;
        fs::write(p.join("notes.txt"), "first")?;
        command(p, &["add", "."])?;
        command(p, &["commit", "-qm", "base"])?;
        let base = revision(p, "HEAD")?;
        fs::write(p.join("a.rs"), "second")?;
        fs::write(p.join("notes.txt"), "second")?;
        command(p, &["add", "."])?;
        command(p, &["commit", "-qm", "head"])?;
        fs::write(p.join("untracked.txt"), "user")?;
        fs::write(p.join("a.rs"), "working")?;
        assert_eq!(snapshot(p, &base)?.get("a.rs").unwrap(), "first");
        assert_eq!(fs::read_to_string(p.join("a.rs"))?, "working");
        let changes = changed(p, &base, "HEAD")?;
        assert_eq!(changes.len(), 2);
        let working = working_changes(p, &base)?;
        assert!(
            working
                .iter()
                .any(|c| c.path == "untracked.txt" && c.status == "?")
        );
        assert!(working.iter().any(|c| c.path == "notes.txt"));
        Ok(())
    }
}
