use crate::{
    flow::{self, Flow},
    project,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub struct Args {
    /// Выбор функции, например src/lib.rs#Type::method или src/lib.rs#run@poll_fn.
    #[arg(long, required = true)]
    pub entry: Vec<String>,
    /// Git-ревизия для сравнения.
    #[arg(long, conflicts_with = "before_dir")]
    pub base: Option<String>,
    /// Каталог второй копии исходников для сравнения без Git.
    #[arg(long)]
    pub before_dir: Option<PathBuf>,
    /// Другая версия набора функций для базы, если функции появились или исчезли.
    #[arg(long)]
    pub before_entry: Vec<String>,
    #[arg(long, default_value = "WORKTREE")]
    pub head: String,
    #[arg(long)]
    pub title: Option<String>,
    #[arg(long)]
    pub context: Option<String>,
    /// Явно предоставленная таблица наблюдений, отдельно от автоматических выводов.
    #[arg(long)]
    pub observations: Option<PathBuf>,
    #[arg(long)]
    pub html: Option<PathBuf>,
    #[arg(long,default_value="5s",value_parser=crate::cli::duration)]
    pub budget: std::time::Duration,
    #[arg(long)]
    pub json: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Section {
    pub path: String,
    pub flow: Flow,
    pub source: String,
    pub changed: Vec<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    pub scope: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<String>,
}
impl Table {
    pub fn origin(&self) -> &'static str {
        if self.base.is_some() {
            "Внешние наблюдения · указанные SHA совпадают"
        } else {
            "Внешние наблюдения · без привязки к версиям"
        }
    }
}
pub fn table(path: &Path, base: Option<&str>, head: &str) -> Result<Table> {
    let t: Table = serde_json::from_slice(&fs::read(path)?)?;
    ensure!(
        !t.scope.trim().is_empty()
            && !t.columns.is_empty()
            && t.rows.iter().all(|r| r.len() == t.columns.len()),
        "Требуются область наблюдений и строки с одинаковым числом значений"
    );
    ensure!(
        t.details.is_empty() || t.details.len() == t.rows.len(),
        "Нужна одна запись details на строку наблюдений"
    );
    if t.base.is_some() || t.head.is_some() {
        ensure!(
            t.base.is_some()
                && t.base.as_deref() == base
                && t.head.as_deref() == Some(head)
                && head != "WORKTREE"
                && base != Some("До"),
            "Наблюдения относятся к другой паре версий. Нужны оба полных SHA из этого сравнения"
        );
    }
    Ok(t)
}

#[derive(Serialize)]
pub struct Reading {
    pub title: String,
    pub context: Option<String>,
    pub base: Option<String>,
    pub head: String,
    pub before: Vec<Section>,
    pub after: Vec<Section>,
    pub observations: Option<Table>,
    pub shifts: Vec<crate::focus::Shift>,
    pub assertions: crate::focus::Assertions,
}

fn extract(root: &Path, revision: &str, targets: &[String]) -> Result<Vec<Section>> {
    let files = if revision == "WORKTREE" {
        None
    } else {
        Some(project::git_files(root, revision)?)
    };
    let mut result = vec![];
    for target in targets {
        let (path, name) = target
            .rsplit_once('#')
            .context("Ожидается путь.rs#функция")?;
        ensure!(
            path.ends_with(".rs")
                && Path::new(path)
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_))),
            "Нужен относительный путь к Rust внутри проекта"
        );
        let text = if let Some(map) = &files {
            map.get(path)
                .with_context(|| format!("Нет {path} на {revision}"))?
                .to_owned()
        } else {
            let file = root
                .join(path)
                .canonicalize()
                .with_context(|| format!("Не найден {path}"))?;
            ensure!(
                file.starts_with(root.canonicalize()?),
                "Путь за пределами проекта"
            );
            fs::read_to_string(file)?
        };
        let flow = flow::extract(&text, name).with_context(|| format!("{path} · {name}"))?;
        let source = text
            .lines()
            .skip(flow.start - 1)
            .take(flow.end - flow.start + 1)
            .collect::<Vec<_>>()
            .join("\n");
        result.push(Section {
            path: path.into(),
            flow,
            source,
            changed: vec![],
        });
    }
    Ok(result)
}

fn compare(before: &mut [Section], after: &mut [Section]) {
    for a in &mut *before {
        let Some(b) = after
            .iter_mut()
            .find(|b| b.path == a.path && a.flow.name == b.flow.name)
        else {
            a.changed = (a.flow.start..=a.flow.end).collect();
            continue;
        };
        for diff in similar::TextDiff::from_lines(&a.source, &b.source).iter_all_changes() {
            match diff.tag() {
                similar::ChangeTag::Insert => {
                    b.changed.push(b.flow.start + diff.new_index().unwrap())
                }
                similar::ChangeTag::Delete => {
                    a.changed.push(a.flow.start + diff.old_index().unwrap())
                }
                _ => {}
            }
        }
    }
    for b in after {
        if !before
            .iter()
            .any(|a| b.path == a.path && b.flow.name == a.flow.name)
        {
            b.changed = (b.flow.start..=b.flow.end).collect();
        }
    }
}

pub fn read(root: &Path, args: &Args) -> Result<Reading> {
    let deadline = std::time::Instant::now().checked_add(args.budget);
    let head = if args.head == "WORKTREE" {
        args.head.clone()
    } else {
        circuit_patch::resolve_revision(root, &args.head)?
    };
    let base = args
        .base
        .as_deref()
        .map(|b| circuit_patch::resolve_revision(root, b))
        .transpose()?
        .or_else(|| args.before_dir.as_ref().map(|_| "До".into()));
    ensure!(
        base.is_some() || args.before_entry.is_empty(),
        "Для --before-entry укажите --base или --before-dir"
    );
    let mut after = extract(root, &head, &args.entry)?;
    let mut before = if base.is_some() {
        let prior = if args.before_entry.is_empty() {
            &args.entry
        } else {
            &args.before_entry
        };
        extract(
            args.before_dir.as_deref().unwrap_or(root),
            if args.base.is_some() {
                base.as_deref().unwrap()
            } else {
                "WORKTREE"
            },
            prior,
        )?
    } else {
        vec![]
    };
    if base.is_some() {
        compare(&mut before, &mut after);
    }
    let observations = args
        .observations
        .as_deref()
        .map(|p| table(p, base.as_deref(), &head))
        .transpose()?;
    let shifts = crate::focus::diff(&before, &after, &Default::default(), deadline);
    let assertions = crate::focus::assertions(&before, &after, &Default::default());
    Ok(Reading {
        shifts,
        assertions,
        title: args
            .title
            .clone()
            .unwrap_or_else(|| after[0].flow.name.clone()),
        context: args.context.clone(),
        base,
        head,
        before,
        after,
        observations,
    })
}

pub fn text(r: &Reading) -> String {
    let mut out = format!("{}\n", r.title);
    if let Some(t) = &r.context {
        out.push_str(t);
        out.push('\n');
    }
    r.assertions.text(&mut out, &r.before, &r.after, |_| true);
    crate::focus::text(&mut out, &r.shifts, &r.after);
    for (title, sections) in [("До", &r.before), ("После", &r.after)] {
        if r.base.is_some() {
            out.push_str(&format!("\n{title}\n"));
        }
        for s in sections {
            out.push('\n');
            out.push_str(&s.path);
            out.push_str(" · ");
            out.push_str(&flow::outline(&s.flow));
        }
    }
    if let Some(t) = &r.observations {
        out.push_str(&format!(
            "\n{} · {}\n{}\n",
            t.origin(),
            t.scope,
            t.columns.join("\t")
        ));
        for row in &t.rows {
            out.push_str(&row.join("\t"));
            out.push('\n');
        }
    }
    out.push_str("\nOPEN · Порядок ветвей по синтаксису Rust. Вызовы, макросы, замыкания и внешнее состояние требуют отдельной проверки.\n");
    out
}
