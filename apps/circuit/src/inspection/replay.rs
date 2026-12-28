use super::Section;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub base: String,
    pub head: String,
    pub package: String,
    pub toolchain: String,
    pub target: String,
    pub tried: usize,
    pub notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub witness: Option<Witness>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Witness {
    pub call: String,
    pub program: String,
    pub before: Outcome,
    pub after: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control: Option<Control>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub call: String,
    pub value: String,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Returned,
    Panic,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub kind: Kind,
    pub value: String,
    pub path: String,
    pub line: usize,
    pub symbol: String,
}

fn validate(
    report: &Report,
    base: &str,
    head: &str,
    before: &[Section],
    after: &[Section],
) -> Result<()> {
    let sha = |s: &str| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit());
    ensure!(
        sha(base) && sha(head) && report.base == base && report.head == head,
        "Replay requires matching full commit IDs"
    );
    ensure!(
        !report.package.trim().is_empty()
            && !report.toolchain.trim().is_empty()
            && !report.target.trim().is_empty(),
        "Missing replay build information"
    );
    if let Some(w) = &report.witness {
        ensure!(
            report.tried > 0 && !w.call.trim().is_empty() && !w.program.trim().is_empty(),
            "Missing replay invocation"
        );
        ensure!(
            w.before.kind != w.after.kind || w.before.value != w.after.value,
            "Replay outcomes do not differ"
        );
        for (o, sections) in [(&w.before, before), (&w.after, after)] {
            ensure!(
                !o.value.trim().is_empty()
                    && !o.symbol.trim().is_empty()
                    && sections.iter().any(|s| s.path == o.path
                        && s.flow.name == o.symbol
                        && o.line >= s.flow.start
                        && o.line <= s.flow.end),
                "Replay source anchor is outside the selected function"
            );
        }
        if let Some(c) = &w.control {
            ensure!(
                w.before.kind == Kind::Returned
                    && w.after.kind == Kind::Returned
                    && !c.call.trim().is_empty()
                    && !c.value.trim().is_empty(),
                "Invalid replay control"
            );
        }
    } else {
        ensure!(
            report.reason.as_ref().is_some_and(|s| !s.trim().is_empty()),
            "An open replay requires a reason"
        );
    }
    Ok(())
}

pub fn load(
    path: &Path,
    base: &str,
    head: &str,
    before: &[Section],
    after: &[Section],
) -> Result<Report> {
    let report = serde_json::from_slice(&fs::read(path).context("Read replay report")?)
        .context("Parse replay report")?;
    validate(&report, base, head, before, after)?;
    Ok(report)
}

impl Report {
    pub fn summary(&self) -> String {
        if let Some(w) = &self.witness {
            format!(
                "\nExternally supplied replay · {}\nBefore: {} · {}:{}\nAfter: {} · {}:{}\nReported observations only; equivalence remains open.\n",
                w.call,
                w.before.value,
                w.before.path,
                w.before.line,
                w.after.value,
                w.after.path,
                w.after.line
            )
        } else {
            format!(
                "\nReplay open · {}\n",
                self.reason.as_deref().unwrap_or_default()
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn witness_requires_distinct_outcomes_and_source_anchors() {
        let a = "a".repeat(40);
        let b = "b".repeat(40);
        let section: Section = serde_json::from_value(serde_json::json!({
            "path":"src/lib.rs", "flow":{"name":"f","start":2,"end":6,"steps":[]},
            "source":"", "changed":[]
        }))
        .unwrap();
        let outcome = || Outcome {
            kind: Kind::Returned,
            value: "1".into(),
            path: "src/lib.rs".into(),
            line: 3,
            symbol: "f".into(),
        };
        let mut report = Report {
            base: a.clone(),
            head: b.clone(),
            package: "lib".into(),
            toolchain: "rustc".into(),
            target: "host".into(),
            tried: 1,
            notes: vec![],
            reason: None,
            witness: Some(Witness {
                call: "f()".into(),
                program: "fn main() {}".into(),
                before: outcome(),
                after: outcome(),
                control: None,
            }),
        };
        let sections = std::slice::from_ref(&section);
        assert!(validate(&report, &a, &b, sections, sections).is_err());
        report.witness.as_mut().unwrap().after.value = "2".into();
        assert!(validate(&report, &a, &b, sections, sections).is_ok());
        report.witness.as_mut().unwrap().before.line = 7;
        assert!(validate(&report, &a, &b, sections, sections).is_err());
    }

    #[test]
    fn open_report_requires_matching_commits_and_reason() {
        let a = "a".repeat(40);
        let b = "b".repeat(40);
        let mut report = Report {
            base: a.clone(),
            head: b.clone(),
            package: "lib".into(),
            toolchain: "rustc".into(),
            target: "host".into(),
            tried: 0,
            notes: vec![],
            reason: None,
            witness: None,
        };
        assert!(validate(&report, &a, &b, &[], &[]).is_err());
        report.reason = Some("No executable candidate".into());
        assert!(validate(&report, &a, &b, &[], &[]).is_ok());
        assert!(validate(&report, &b, &a, &[], &[]).is_err());
        assert!(validate(&report, &a, "WORKTREE", &[], &[]).is_err());
    }
}
