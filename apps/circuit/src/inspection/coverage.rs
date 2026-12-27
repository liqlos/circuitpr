//! Attribution of changed source ranges to the model. Attribution alone is not proof.
use crate::project::Workspace;
use circuit_patch::GitChange;
use serde::Serialize;
use similar::{ChangeTag, TextDiff};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize)]
pub struct Fragment {
    pub path: String,
    pub side: String,
    pub start: usize,
    pub end: usize,
    pub nodes: Vec<String>,
    pub kind: String,
    pub text: String,
}

#[derive(Clone, Debug)]
struct Range {
    start: usize,
    end: usize,
    node: String,
    opaque: bool,
}

type ByteRanges = Vec<(usize, usize)>;

// Return the changed byte ranges in each side. Character diff is confined to
// changed line groups so two functions on one line can be attributed separately.
fn changed_ranges(
    old: &str,
    new: &str,
    deadline: Option<std::time::Instant>,
) -> (ByteRanges, ByteRanges) {
    let mut config = TextDiff::configure();
    if let Some(t) = deadline {
        config.deadline(t);
    }
    let lines = config.diff_lines(old, new);
    fn offsets(lines: &[&str]) -> Vec<usize> {
        let mut offsets = Vec::with_capacity(lines.len() + 1);
        offsets.push(0);
        for line in lines {
            offsets.push(offsets.last().unwrap() + line.len());
        }
        offsets
    }
    let old_offsets = offsets(lines.old_slices());
    let new_offsets = offsets(lines.new_slices());
    let mut old_ranges = Vec::new();
    let mut new_ranges = Vec::new();
    for op in lines.ops() {
        if op.tag() == similar::DiffTag::Equal {
            continue;
        }
        let a = op.old_range();
        let b = op.new_range();
        let old_start = old_offsets[a.start];
        let new_start = new_offsets[b.start];
        let old_text = lines.old_slices()[a].concat();
        let new_text = lines.new_slices()[b].concat();
        if old_text.is_empty()
            || new_text.is_empty()
            || deadline.is_some_and(|t| std::time::Instant::now() >= t)
        {
            if !old_text.is_empty() {
                old_ranges.push((old_start, old_start + old_text.len()));
            }
            if !new_text.is_empty() {
                new_ranges.push((new_start, new_start + new_text.len()));
            }
            continue;
        }
        let chars = config.diff_chars(&old_text, &new_text);
        let (mut x, mut y) = (old_start, new_start);
        for change in chars.iter_all_changes() {
            let len = change.value().len();
            match change.tag() {
                ChangeTag::Equal => {
                    x += len;
                    y += len;
                }
                ChangeTag::Delete => {
                    old_ranges.push((x, x + len));
                    x += len;
                }
                ChangeTag::Insert => {
                    new_ranges.push((y, y + len));
                    y += len;
                }
            }
        }
    }
    (merge(old_ranges), merge(new_ranges))
}

fn merge(ranges: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (start, end) in ranges {
        if let Some(last) = out.last_mut()
            && start <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            out.push((start, end));
        }
    }
    out
}

fn source_ranges(w: &Workspace, path: &str) -> Vec<Range> {
    w.view
        .locations
        .iter()
        .filter_map(|loc| {
            let span = &loc.function;
            if span.file != path || span.end <= span.start {
                return None;
            }
            let node = w.view.schema.node(&loc.node)?;
            let opaque = !node.has_rule()
                || !w
                    .raw
                    .nodes
                    .iter()
                    .any(|n| (n.id == loc.node || n.symbol() == node.symbol()) && n.has_rule())
                || w.view.diagnostics.iter().any(|d| d.node == loc.node);
            Some(Range {
                start: span.start,
                end: span.end,
                node: loc.node.clone(),
                opaque,
            })
        })
        .collect()
}

// Locate top-level nodes in the serialized schema without treating strings
// containing braces or escaped quotes as JSON structure.
fn schema_ranges(text: &str) -> Vec<Range> {
    fn ws(bytes: &[u8], mut i: usize) -> usize {
        while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        i
    }
    fn string_end(bytes: &[u8], mut i: usize) -> Option<usize> {
        if bytes.get(i) != Some(&b'"') {
            return None;
        }
        i += 1;
        while let Some(&b) = bytes.get(i) {
            match b {
                b'\\' => i += 2,
                b'"' => return Some(i + 1),
                _ => i += 1,
            }
        }
        None
    }
    fn value_end(bytes: &[u8], start: usize) -> Option<usize> {
        match *bytes.get(start)? {
            b'"' => string_end(bytes, start),
            b'{' | b'[' => {
                let mut depth = 0usize;
                let mut i = start;
                while let Some(&b) = bytes.get(i) {
                    match b {
                        b'"' => {
                            i = string_end(bytes, i)?;
                            continue;
                        }
                        b'{' | b'[' => depth += 1,
                        b'}' | b']' => {
                            depth = depth.checked_sub(1)?;
                            if depth == 0 {
                                return Some(i + 1);
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                None
            }
            _ => {
                let mut i = start;
                while bytes
                    .get(i)
                    .is_some_and(|b| !b.is_ascii_whitespace() && !b",]}".contains(b))
                {
                    i += 1;
                }
                (i > start).then_some(i)
            }
        }
    }
    fn parse(text: &str) -> Option<Vec<Range>> {
        let bytes = text.as_bytes();
        let mut i = ws(bytes, 0);
        if bytes.get(i) != Some(&b'{') {
            return None;
        }
        i += 1;
        loop {
            i = ws(bytes, i);
            let key_end = string_end(bytes, i)?;
            let key: String = serde_json::from_str(text.get(i..key_end)?).ok()?;
            i = ws(bytes, key_end);
            if bytes.get(i) != Some(&b':') {
                return None;
            }
            i = ws(bytes, i + 1);
            if key == "nodes" && bytes.get(i) == Some(&b'[') {
                let mut ranges = Vec::new();
                i += 1;
                loop {
                    i = ws(bytes, i);
                    if bytes.get(i) == Some(&b']') {
                        return Some(ranges);
                    }
                    let end = value_end(bytes, i)?;
                    let node: serde_json::Value = serde_json::from_str(text.get(i..end)?).ok()?;
                    if let Some(id) = node.get("id").and_then(|v| v.as_str()) {
                        ranges.push(Range {
                            start: i,
                            end,
                            node: id.into(),
                            opaque: false,
                        });
                    }
                    i = ws(bytes, end);
                    if bytes.get(i) == Some(&b',') {
                        i += 1;
                    } else if bytes.get(i) != Some(&b']') {
                        return None;
                    }
                }
            }
            i = ws(bytes, value_end(bytes, i)?);
            if bytes.get(i) != Some(&b',') {
                return None;
            }
            i += 1;
        }
    }
    parse(text).unwrap_or_default()
}

fn line_at(text: &str, offset: usize) -> usize {
    1 + text.as_bytes()[..offset.min(text.len())]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
}

fn emit(
    out: &mut Vec<Fragment>,
    path: &str,
    side: &str,
    text: &str,
    changes: &[(usize, usize)],
    ranges: &[Range],
    schema: bool,
) {
    for &(start, end) in changes {
        let mut cuts = vec![start, end];
        for r in ranges {
            if r.start > start && r.start < end {
                cuts.push(r.start);
            }
            if r.end > start && r.end < end {
                cuts.push(r.end);
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let Some(part) = text.get(a..b) else { continue };
            if part.is_empty() {
                continue;
            }
            let covered: Vec<_> = ranges
                .iter()
                .filter(|r| r.start <= a && b <= r.end)
                .collect();
            let nodes: BTreeSet<_> = covered.iter().map(|r| r.node.clone()).collect();
            let kind = if schema {
                "schema"
            } else if covered.is_empty() {
                "unmapped"
            } else if covered.iter().all(|r| r.opaque) {
                "opaque"
            } else if covered.iter().any(|r| r.opaque) {
                "mixed"
            } else {
                "code"
            };
            out.push(Fragment {
                path: path.into(),
                side: side.into(),
                start: line_at(text, a),
                end: line_at(text, b - 1),
                nodes: nodes.into_iter().collect(),
                kind: kind.into(),
                text: part.into(),
            });
        }
    }
}

/// Report both sides of every Git change. Files absent from the workspace
/// remain visible as external changes. A source association grants no proof.
pub fn fragments(before: &Workspace, after: &Workspace, changes: &[GitChange]) -> Vec<Fragment> {
    fragments_until(before, after, changes, None)
}
pub fn fragments_until(
    before: &Workspace,
    after: &Workspace,
    changes: &[GitChange],
    deadline: Option<std::time::Instant>,
) -> Vec<Fragment> {
    let mut out = Vec::new();
    for change in changes {
        let path = &change.path;
        let old = before.files.get(path).map(String::as_str);
        let new = after.files.get(path).map(String::as_str);
        let (a, b) = (old.unwrap_or(""), new.unwrap_or(""));
        if a == b {
            out.push(Fragment {
                path: path.clone(),
                side: "external".into(),
                start: 0,
                end: 0,
                nodes: vec![],
                kind: "external".into(),
                text: format!(
                    "{} · содержимое не доступно или не изменилось",
                    change.status
                ),
            });
            continue;
        }
        if path != crate::project::MODEL && !path.ends_with(".rs") {
            out.push(Fragment {
                path: path.clone(),
                side: "external".into(),
                start: 0,
                end: 0,
                nodes: vec![],
                kind: "configuration".into(),
                text: format!("{} · изменена конфигурация", change.status),
            });
            continue;
        }
        let schema = path == crate::project::MODEL;
        let (old_changes, new_changes) = changed_ranges(a, b, deadline);
        for (side, w, text, changed) in [
            ("before", before, a, &old_changes),
            ("after", after, b, &new_changes),
        ] {
            let ranges = if schema {
                schema_ranges(text)
            } else {
                source_ranges(w, path)
            };
            emit(&mut out, path, side, text, changed, &ranges, schema);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_line_does_not_hide_unmapped_code() {
        let old = "fn a(){1} fn b(){2} fn unknown(){3}";
        let new = "fn a(){4} fn b(){5} fn unknown(){6}";
        let (_, changed) = changed_ranges(old, new, None);
        let ranges = vec![
            Range {
                start: 0,
                end: 9,
                node: "a".into(),
                opaque: false,
            },
            Range {
                start: 10,
                end: 19,
                node: "b".into(),
                opaque: false,
            },
        ];
        let mut out = Vec::new();
        emit(&mut out, "x.rs", "after", new, &changed, &ranges, false);
        assert!(out.iter().any(|f| f.nodes == ["a"]));
        assert!(out.iter().any(|f| f.nodes == ["b"]));
        assert!(out.iter().any(|f| f.kind == "unmapped" && f.text == "6"));
        assert!(out.iter().all(|f| f.start == 1 && f.end == 1));
    }

    #[test]
    fn json_strings_and_nested_objects_do_not_break_node_ranges() {
        let json = r#"{"note":"nodes","nodes":[{"id":"a","note":"} \" [","nested":{"x":1}},{"id":"b"}],"other":1}"#;
        let ranges = schema_ranges(json);
        assert_eq!(ranges.len(), 2);
        assert_eq!(ranges[0].node, "a");
        assert_eq!(ranges[1].node, "b");
        assert!(json[ranges[0].start..ranges[0].end].ends_with('}'));
    }

    #[test]
    fn unicode_and_deletions_use_byte_boundaries() {
        let (old, new) = changed_ranges("я\nстарое\n", "я\nновое\n", None);
        assert!(!old.is_empty() && !new.is_empty());
        assert!(old.iter().all(|&(a, b)| "я\nстарое\n".get(a..b).is_some()));
        assert!(new.iter().all(|&(a, b)| "я\nновое\n".get(a..b).is_some()));
        assert_eq!(line_at("я\nновое\n", 3), 2);
    }

    #[test]
    fn real_workspace_keeps_unselected_function_visible() -> anyhow::Result<()> {
        fn workspace(a: u32, b: u32) -> anyhow::Result<Workspace> {
            let files = [
                ("Cargo.toml".into(), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n".into()),
                ("src/lib.rs".into(), format!("pub fn selected(x: u32) -> u32 {{ x + {a} }} pub fn other() -> u32 {{ {b} }}")),
            ].into_iter().collect();
            Workspace::new(files, "selected")
        }
        let old = workspace(1, 3)?;
        let new = workspace(2, 4)?;
        let changes = [GitChange {
            status: "M".into(),
            path: "src/lib.rs".into(),
        }];
        let result = fragments(&old, &new, &changes);
        assert!(
            result
                .iter()
                .any(|f| f.kind == "code" && f.nodes.iter().any(|n| n.ends_with("selected"))),
            "{result:?}"
        );
        assert!(
            result
                .iter()
                .any(|f| f.kind == "unmapped" && f.text.contains('4')),
            "{result:?}"
        );
        Ok(())
    }

    #[test]
    fn overlapping_opaque_ranges_remain_visible() {
        let ranges = [
            Range {
                start: 0,
                end: 3,
                node: "known".into(),
                opaque: false,
            },
            Range {
                start: 1,
                end: 2,
                node: "manual".into(),
                opaque: true,
            },
        ];
        let mut out = Vec::new();
        emit(&mut out, "x.rs", "after", "abc", &[(0, 3)], &ranges, false);
        assert!(out.iter().any(|f| f.kind == "mixed" && f.nodes.len() == 2));
    }
}
