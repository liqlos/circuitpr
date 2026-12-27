use crate::{
    generate,
    project::{Workspace, scalar},
};
use anyhow::{Context, Result, bail, ensure};
use circuit_lift::ExprLocation;
use circuit_model::{Expr, FileMap, Mode, Node, Schema, SourceSpan, Value};
use std::collections::BTreeMap;

pub fn same_local(x: &Node, y: &Node) -> bool {
    let signature = |n: &Node| {
        n.inputs
            .iter()
            .chain(&n.outputs)
            .map(|p| p.ty.clone())
            .collect::<Vec<_>>()
    };
    x.kind == y.kind
        && x.inputs.len() == y.inputs.len()
        && signature(x) == signature(y)
        && x.bindings == y.bindings
        && x.results == y.results
        && x.behavior == y.behavior
        && x.effects == y.effects
        && x.inputs.iter().zip(&y.inputs).all(|(a, b)| a.id == b.id)
}

fn cmp(op: &str) -> Option<(&'static str, &'static str)> {
    match op {
        "lt" => Some(("<", ">=")),
        "le" => Some(("<=", ">")),
        "gt" => Some((">", "<=")),
        "ge" => Some((">=", "<")),
        "eq" => Some(("==", "!=")),
        "ne" => Some(("!=", "==")),
        _ => None,
    }
}

fn literal(value: &Value, old: &str) -> Result<String> {
    if let Value::Bool(x) = value {
        return Ok(x.to_string());
    }
    let old = old.trim_start_matches('-');
    let v = value.as_int().context("Ожидалось целое число")?;
    let lit =
        syn::parse_str::<syn::LitInt>(old).context("Для точечной правки нужен литерал Rust")?;
    let suffix = lit.suffix();
    ensure!(
        suffix.is_empty() || suffix == value.ty(),
        "Суффикс Rust и тип не совпадают"
    );
    let digits = old.strip_suffix(suffix).unwrap_or(old);
    let mut out = v.unsigned_abs().to_string();
    if digits.trim_end_matches('_').contains('_') {
        let mut i = out.len();
        while i > 3 {
            i -= 3;
            out.insert(i, '_');
        }
    }
    if v < 0 {
        out.insert(0, '-');
    }
    if digits.ends_with('_') && !suffix.is_empty() {
        out.push('_');
    }
    out.push_str(suffix);
    Ok(out)
}

#[derive(Default)]
pub struct Edits {
    changes: BTreeMap<(String, usize, usize), String>,
}
impl Edits {
    fn replace(&mut self, s: &SourceSpan, new: String) -> Result<()> {
        let key = (s.file.clone(), s.start, s.end);
        if let Some(old) = self.changes.get(&key) {
            ensure!(
                *old == new,
                "Две правки затрагивают одно место {}:{}",
                s.file,
                s.line
            );
        }
        self.changes.insert(key, new);
        Ok(())
    }
    pub fn apply(self, files: &mut FileMap) -> Result<()> {
        let mut changes = self.changes.into_iter().collect::<Vec<_>>();
        changes
            .sort_by_key(|((file, start, end), _)| (file.clone(), *start, std::cmp::Reverse(*end)));
        let mut disjoint: Vec<((String, usize, usize), String)> = vec![];
        for ((file, start, end), text) in changes {
            if let Some(((prior, begin, stop), replacement)) = disjoint.last()
                && prior == &file
                && start < *stop
            {
                // A projected expression may have both a parenthesized and an
                // inner source span for the same replacement.
                ensure!(
                    start >= *begin && end <= *stop && text == *replacement,
                    "Перекрывающиеся изменения в {file}"
                );
                continue;
            }
            disjoint.push(((file, start, end), text));
        }
        for ((file, start, end), text) in disjoint.into_iter().rev() {
            let src = files.get_mut(&file).context("Не найден исходник")?;
            ensure!(
                src.get(start..end).is_some(),
                "Недействительный диапазон {file}"
            );
            src.replace_range(start..end, &text);
        }
        Ok(())
    }
}

struct Local<'a> {
    w: &'a Workspace,
    schema: &'a Schema,
    node: &'a Node,
    binding: &'a str,
}
impl Local<'_> {
    fn sites(&self, path: &[usize]) -> Vec<&ExprLocation> {
        let mut sites: Vec<_> = self
            .w
            .view
            .expressions
            .iter()
            .filter(|e| e.node == self.node.id && e.binding == self.binding && e.path.matches(path))
            .collect();
        if path.is_empty() && sites.len() > 1 {
            sites.retain(|e| self.text(&e.whole) != self.binding);
        }
        sites.sort_by_key(|e| (&e.whole.file, e.whole.start, e.whole.end));
        sites.dedup_by_key(|e| (&e.whole.file, e.whole.start, e.whole.end));
        sites
    }
    fn text(&self, span: &SourceSpan) -> &str {
        &self.w.files[&span.file][span.start..span.end]
    }
    fn edit(&self, edits: &mut Edits, path: &mut Vec<usize>, a: &Expr, b: &Expr) -> Result<()> {
        if a == b {
            return Ok(());
        }
        let sites = self.sites(path);
        if let (Expr::Op { op: x, args: xs }, Expr::Op { op: y, args: ys }) = (a, b)
            && xs.len() == ys.len()
        {
            // Binding::new wraps a bare Rust literal or reference in an
            // identity. Its operand occupies the same source span.
            if x == "identity"
                && x == y
                && let ([left], [right]) = (xs.as_slice(), ys.as_slice())
            {
                return self.edit(edits, path, left, right);
            }
            let mut descend = x == y;
            if let (Some((direct, inverse)), Some((new, new_inverse))) = (cmp(x), cmp(y))
                && x != y
                && !sites.is_empty()
                && sites.iter().all(|s| s.operator.is_some())
            {
                for site in &sites {
                    let span = site.operator.as_ref().unwrap();
                    let old = self.text(span);
                    let replacement = if old == direct {
                        new
                    } else if old == inverse {
                        new_inverse
                    } else {
                        bail!("Оператор {old} не связан однозначно с {x}")
                    };
                    edits.replace(span, replacement.into())?;
                }
                descend = true;
            }
            if descend {
                for (i, (u, v)) in xs.iter().zip(ys).enumerate() {
                    path.push(i);
                    self.edit(edits, path, u, v)?;
                    path.pop();
                }
                return Ok(());
            }
        }
        ensure!(
            !sites.is_empty(),
            "Нет точной позиции {} · {} {path:?}",
            self.node.id,
            self.binding
        );
        for e in sites {
            let mut span = &e.whole;
            let mut raw = self.text(span);
            let mut inner = path.clone();
            inner.push(0);
            if raw.starts_with('{')
                && let Some(site) = self.sites(&inner).first()
            {
                span = &site.whole;
                raw = self.text(span);
            }
            let replacement = match (a, b) {
                (Expr::Val(x), Expr::Val(y)) if x.ty() == y.ty() => literal(y, raw)?,
                _ => {
                    ensure!(
                        !raw.contains("//") && !raw.contains("/*"),
                        "Правка удалит комментарий {}:{}",
                        span.file,
                        span.line
                    );
                    let text = circuit_execute::expression(
                        self.schema,
                        &self.node.id,
                        self.binding,
                        path,
                    )?;
                    generate::bind_calls(&text, self.node, self.schema)?
                }
            };
            edits.replace(span, replacement)?;
        }
        Ok(())
    }
}

fn local_change(a: &Expr, b: &Expr) -> bool {
    match (a, b) {
        (Expr::Val(x), Expr::Val(y)) => x.ty() == y.ty(),
        (Expr::Op { op: x, args: xs }, Expr::Op { op: y, args: ys }) => {
            (x == y || cmp(x).is_some() && cmp(y).is_some())
                && xs.len() == ys.len()
                && xs.iter().zip(ys).all(|(a, b)| local_change(a, b))
        }
        _ => a == b,
    }
}

// A projected binding can stand for a whole else-if, with its constants
// repeated elsewhere. A structural edit must preserve the owning Rust local.
fn materialize(
    w: &Workspace,
    schema: &Schema,
    n: &Node,
    group: &[String; 3],
    edits: &mut Edits,
) -> Result<()> {
    use syn::spanned::Spanned;
    let binding = &group[2];
    let local = Local {
        w,
        schema,
        node: n,
        binding,
    };
    let sites = local.sites(&[]);
    let [site] = sites.as_slice() else {
        bail!("Нет однозначной привязки {binding}")
    };
    let span = &site.whole;
    let src = &w.files[&span.file];
    let raw = local.text(span);
    ensure!(
        !raw.contains("//") && !raw.contains("/*"),
        "Правка удалит комментарий {}:{}",
        span.file,
        span.line
    );
    let location = w
        .view
        .locations
        .iter()
        .find(|x| x.node == n.id)
        .context("Нет функции")?;
    let start = location.function.start;
    let f = syn::parse_str::<syn::ItemFn>(local.text(&location.function))?;
    let statement = f
        .block
        .stmts
        .iter()
        .find_map(|stmt| {
            let syn::Stmt::Local(l) = stmt else {
                return None;
            };
            let init = l.init.as_ref()?;
            let r = init.expr.span().byte_range();
            (start + r.start == span.start && start + r.end == span.end && l.attrs.is_empty())
                .then_some(l)
        })
        .context("Для этой правки требуется отдельный let в теле функции")?;
    let pos = start + statement.let_token.span.byte_range().start;
    let indent = src[..pos].rsplit('\n').next().unwrap_or("");
    let separator = if indent.trim().is_empty() {
        format!("\n{indent}")
    } else {
        " ".to_owned()
    };
    let render = |id: &str| {
        generate::bind_calls(
            &circuit_execute::expression(schema, &n.id, id, &[])?,
            n,
            schema,
        )
    };
    let mut definitions = String::new();
    for id in &group[..2] {
        definitions.push_str(&format!("let {id} = {};{separator}", render(id)?));
    }
    edits.replace(
        &SourceSpan {
            start: pos,
            end: pos,
            ..span.clone()
        },
        definitions,
    )?;
    edits.replace(span, render(binding)?)
}

pub fn patch_node(
    w: &Workspace,
    prior: &Schema,
    schema: &Schema,
    n: &Node,
    edits: &mut Edits,
) -> Result<()> {
    ensure!(!n.is_manual(), "{} защищён от перезаписи", n.id);
    let old = w.view.code.node(&n.id).context("Нет исходного блока")?;
    if scalar(n) && same_local(n, old) {
        return Ok(());
    }
    ensure!(
        !circuit_lift::has_loop_summary(old),
        "Для {} формула выведена из цикла. Измените цикл в Rust и заново проверьте схему.",
        n.id
    );
    let in_impl = w
        .view
        .symbols
        .iter()
        .find(|s| s.id == old.symbol() && s.owner.is_some());
    ensure!(
        !in_impl.is_some_and(|s| s.receiver.is_some()),
        "Поля self служат входами модели. Для изменения метода {} отредактируйте Rust.",
        n.id
    );
    if n.kind == "glob" {
        bail!("Редактируйте список правил в .gitignore или примите изменения из файла");
    }
    let loc = w
        .view
        .locations
        .iter()
        .find(|l| l.node == n.id)
        .context("Нет привязки к функции")?;
    let before = &w.files[&loc.function.file][loc.function.start..loc.function.end];
    if in_impl.is_none()
        && let Some(saved) = prior.node(&n.id)
        && saved
            .implementation
            .as_ref()
            .is_some_and(|i| i.mode == Mode::Generated)
        && let Ok(rendered) = generate::function(prior, saved)
        && before.trim() == rendered.trim()
    {
        return edits.replace(
            &loc.function,
            generate::function(schema, n)?.trim_end().into(),
        );
    }
    ensure!(
        scalar(n),
        "Специализированная реализация меняется через генерацию отдельного модуля"
    );
    ensure!(
        old.kind == "pure" && n.kind == "pure",
        "Блок {} не разобран как чистое вычисление",
        n.id
    );
    ensure!(
        old.results == n.results
            && old
                .inputs
                .iter()
                .map(|p| (&p.id, &p.ty))
                .eq(n.inputs.iter().map(|p| (&p.id, &p.ty)))
            && old
                .bindings
                .iter()
                .map(|b| &b.id)
                .eq(n.bindings.iter().map(|b| &b.id)),
        "Изменилась структура {}. Точечная правка требует привязки к текущему коду.",
        n.id
    );
    let mut expanded = std::collections::BTreeSet::new();
    for (_, group) in w.projected_groups.iter().filter(|(id, _)| id == &n.id) {
        if group.iter().any(|id| {
            old.binding(id)
                .zip(n.binding(id))
                .is_some_and(|(a, b)| !local_change(&a.expr(), &b.expr()))
        }) {
            materialize(w, schema, n, group, edits)?;
            expanded.extend(group.iter());
        }
    }
    for (a, b) in old.bindings.iter().zip(&n.bindings) {
        if expanded.contains(&a.id) {
            continue;
        }
        if a == b {
            continue;
        }
        let local = Local {
            w,
            schema,
            node: n,
            binding: &b.id,
        };
        local.edit(edits, &mut vec![], &a.expr(), &b.expr())?;
    }
    Ok(())
}
