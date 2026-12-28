use crate::{
    project::{self, Workspace},
    verify::{self, Inputs},
};
use anyhow::{Context, Result, bail, ensure};
use circuit_execute::{Options, Outcome, execute_until};
use circuit_model::{Node, Value};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub observations: Vec<Observation>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Observation {
    pub origin: String,
    pub inputs: Inputs,
    pub expected: Outcome,
    pub actual: Outcome,
    pub differs: Option<bool>,
}

fn scalar(ty: &str) -> bool {
    matches!(
        ty,
        "bool" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64"
    )
}

fn argument(value: &Value) -> Result<String> {
    Ok(match value {
        Value::Bool(x) => x.to_string(),
        Value::Tuple(_) => bail!("Кортеж не поддержан как аргумент Rust"),
        x => x.as_int().context("Нужен целый аргумент")?.to_string(),
    })
}

fn output_types(n: &Node, w: &Workspace) -> Result<Vec<String>> {
    let mut env: BTreeMap<_, _> = n
        .inputs
        .iter()
        .map(|p| (p.id.clone(), p.ty.clone()))
        .collect();
    for b in &n.bindings {
        let ty =
            circuit_execute::infer(&b.expr(), &env, &w.view.schema).map_err(anyhow::Error::msg)?;
        env.insert(b.id.clone(), ty);
    }
    let types = n
        .results
        .iter()
        .map(|r| {
            env.get(&r.r#ref)
                .cloned()
                .with_context(|| format!("Неизвестный результат {}", r.r#ref))
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        !types.is_empty() && types.iter().all(|t| scalar(t)),
        "Нужен хотя бы один результат, все типы должны быть скалярными"
    );
    if !n.outputs.is_empty() {
        ensure!(
            n.outputs.iter().map(|p| &p.ty).eq(types.iter()),
            "Типы выходов не совпадают с правилами"
        );
    }
    Ok(types)
}

fn harness(
    root: &Path,
    w: &Workspace,
    b: &circuit_mir::Build,
    n: &Node,
) -> Result<(String, Vec<String>)> {
    ensure!(
        project::scalar(n),
        "Для этого вида узла нет нативного скалярного запуска"
    );
    let imp = n
        .implementation
        .as_ref()
        .context("Нет привязки реализации")?;
    let file = imp.file.as_ref().context("Не указан файл реализации")?;
    let found = w.resolve(n.symbol())?;
    let symbol = found.id.as_str();
    ensure!(
        symbol.split("::").all(|s| !s.is_empty()
            && s.bytes().enumerate().all(|(i, c)| c.is_ascii_alphabetic()
                || c == b'_'
                || (i > 0 && c.is_ascii_digit()))
            && syn::parse_str::<syn::Ident>(s).is_ok()),
        "Недопустимое имя функции"
    );
    ensure!(
        &found.file == file && found.crate_root == b.lib_file,
        "Привязка {symbol} не соответствует файлу или корню собранной библиотеки"
    );
    let root = root.canonicalize()?;
    for path in [file, &b.lib_file] {
        let p = root.join(path).canonicalize()?;
        ensure!(p.starts_with(&root), "Исходник находится вне проекта");
    }
    ensure!(
        project::read_files(&root)? == w.files,
        "Исходники изменились после извлечения схемы"
    );
    let mut inputs: Vec<_> = n.inputs.iter().map(|p| p.ty.as_str()).collect();
    ensure!(
        inputs.iter().all(|t| scalar(t)),
        "Неподдержанный тип аргумента"
    );
    let outputs = output_types(n, w)?;
    let mut ret = if outputs.len() == 1 {
        outputs[0].clone()
    } else {
        format!("({})", outputs.join(","))
    };
    // Target normalization represents usize as a bit vector. The native
    // function pointer still needs the declared Rust type at the same width.
    let signature = w.files[file]
        .get(found.span.start..found.span.end)
        .and_then(|source| syn::parse_str::<syn::ItemFn>(source).ok())
        .map(|item| item.sig);
    let word = format!("u{}", usize::BITS);
    if let Some(sig) = &signature
        && found.receiver.is_none()
        && found.records.is_empty()
        && sig.inputs.len() == inputs.len()
    {
        for (arg, ty) in sig.inputs.iter().zip(&mut inputs) {
            if let syn::FnArg::Typed(arg) = arg
                && matches!(arg.ty.as_ref(), syn::Type::Path(t) if t.path.is_ident("usize"))
                && *ty == word
            {
                *ty = "usize";
            }
        }
    }
    let args = inputs.iter().enumerate().map(|(i, ty)| {
        format!("let a{i}: {ty} = args.next().expect(\"missing argument\").parse().expect(\"invalid argument\");")
    }).collect::<Vec<_>>().join("\n");
    let mut types = inputs.iter().map(|ty| ty.to_string()).collect::<Vec<_>>();
    let mut arguments = (0..inputs.len())
        .map(|i| format!("a{i}"))
        .collect::<Vec<_>>();
    let symbol = found
        .native_path
        .as_deref()
        .unwrap_or_else(|| found.in_crate());
    project::check_input_fields(found, n)?;
    let mut setup = String::new();
    if let Some(receiver) = &found.receiver {
        let (owner, _) = symbol.rsplit_once("::").context("Нет типа self")?;
        ensure!(
            owner
                .split("::")
                .all(|x| syn::parse_str::<syn::Ident>(x).is_ok())
                && receiver
                    .fields
                    .iter()
                    .all(|f| syn::parse_str::<syn::Ident>(&f.name).is_ok()),
            "Неверное имя типа или поля"
        );
        let count = receiver.fields.len();
        let fields = receiver
            .fields
            .iter()
            .enumerate()
            .map(|(i, f)| format!("{}:a{i}", f.name))
            .collect::<Vec<_>>()
            .join(",");
        let prefix = if receiver.by_value {
            ""
        } else if receiver.mutable {
            "&mut "
        } else {
            "&"
        };
        types.splice(..count, [format!("{prefix}subject::{owner}")]);
        let construct = format!("subject::{owner}{{{fields}}}");
        let argument = if receiver.by_value {
            construct
        } else if receiver.mutable {
            setup = format!("let mut receiver=std::mem::ManuallyDrop::new({construct});");
            "&mut *receiver".to_owned()
        } else {
            // A borrowed method does not own or drop its caller's object.
            setup = format!("let receiver=std::mem::ManuallyDrop::new({construct});");
            "&*receiver".to_owned()
        };
        arguments.splice(..count, [argument]);
    }
    for (start, record) in found.record_inputs() {
        let path = &record.native_path;
        ensure!(
            path.split("::")
                .all(|s| syn::parse_str::<syn::Ident>(s).is_ok()),
            "Недопустимый путь типа параметра {}",
            record.name
        );
        let len = record.fields.len();
        ensure!(
            record
                .fields
                .iter()
                .all(|f| syn::parse_str::<syn::Ident>(&f.id).is_ok()),
            "Недопустимое имя поля аргумента {}",
            record.name
        );
        let fields = record
            .fields
            .iter()
            .enumerate()
            .map(|(i, f)| format!("{}:a{}", f.id, start + i))
            .collect::<Vec<_>>()
            .join(",");
        types.splice(
            record.index..record.index + len,
            [format!("subject::{path}")],
        );
        arguments.splice(
            record.index..record.index + len,
            [format!("subject::{path}{{{fields}}}")],
        );
    }
    let call = arguments.join(",");
    let state = found.receiver.as_ref().filter(|r| r.mutable);
    let returned = if let Some(r) = state {
        &n.outputs[1..n.outputs.len() - r.fields.len()]
    } else {
        &n.outputs[..]
    };
    let variant = circuit_mir::Variant::from_ports(returned);
    let mut parts = Vec::new();
    match variant {
        Some(circuit_mir::Variant::Option(t)) => {
            ret = format!("Option<{t}>");
            parts.push("returned.is_some_and(|v|v.is_some())");
            parts.push("returned.flatten().unwrap_or_default()");
        }
        Some(circuit_mir::Variant::Result(ok, err)) => {
            ret = format!("Result<{ok},{err}>");
            parts.push("returned.is_some_and(|v|v.is_ok())");
            if ok != "()" {
                parts.push("returned.and_then(Result::ok).unwrap_or_default()")
            }
            if err != "()" {
                parts.push("returned.and_then(Result::err).unwrap_or_default()")
            }
        }
        None => {}
    }
    let invocation = if let Some(receiver) = state {
        let mut values = vec!["result.is_err()".to_string()];
        if variant.is_some() {
            values.extend(parts.into_iter().map(str::to_owned));
        } else if outputs.len() == receiver.fields.len() + 2 {
            ret.clone_from(&outputs[1]);
            values.push("result.unwrap_or_default()".to_string());
        } else {
            ret = "()".into();
        }
        values.extend(
            receiver
                .fields
                .iter()
                .map(|f| format!("receiver.{}", f.name)),
        );
        let capture = if variant.is_some() {
            "let returned=result.as_ref().ok().copied();"
        } else {
            ""
        };
        format!(
            "{{let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||f({call}))); {capture} Ok::<_,()>(({}))}}",
            values.join(",")
        )
    } else if variant.is_some() {
        format!(
            "std::panic::catch_unwind(|| {{let returned=Some(f({call})); ({})}})",
            parts.join(",")
        )
    } else {
        format!("std::panic::catch_unwind(|| f({call}))")
    };
    let printed = if found.owner.is_some() && n.outputs.iter().any(|p| p.id.starts_with("result."))
    {
        let (owner, _) = symbol.rsplit_once("::").context("Нет типа результата")?;
        ret = format!("subject::{owner}");
        let fields = n
            .outputs
            .iter()
            .map(|p| {
                let field =
                    p.id.strip_prefix("result.")
                        .context("Нет имени поля результата")?;
                ensure!(
                    syn::parse_str::<syn::Ident>(field).is_ok(),
                    "Неверное имя поля результата"
                );
                Ok(format!("v.{field}.to_string()"))
            })
            .collect::<Result<Vec<_>>>()?;
        format!(
            "{{let v=std::mem::ManuallyDrop::new(v); [{}].join(\"\\t\")}}",
            fields.join(",")
        )
    } else if outputs.len() == 1 {
        "v.to_string()".to_owned()
    } else {
        format!(
            "[{}].join(\"\\t\")",
            (0..outputs.len())
                .map(|i| format!("v.{i}.to_string()"))
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    if let Some(syn::ReturnType::Type(_, ty)) = signature.map(|s| s.output) {
        let declared = quote::quote!(#ty).to_string().replace(' ', "");
        if (declared == "usize" || declared == "Option<usize>")
            && declared.replace("usize", &word) == ret
        {
            ret = declared;
        }
    }
    let code = format!(
        r#"
fn main() {{
    std::panic::set_hook(Box::new(|_| {{}}));
    let mut args = std::env::args().skip(1);
    let reply = args.next().unwrap();
    {args}
    assert!(args.next().is_none());
    {setup}
    let f: fn({}) -> {ret} = subject::{symbol};
    match {invocation} {{
        Ok(v) => std::fs::write(reply, format!("CIRCUIT_NATIVE_V1\tRETURN\t{{}}", {printed})).unwrap(),
        Err(_) => std::fs::write(reply, "CIRCUIT_NATIVE_V1\tPANIC").unwrap(),
    }}
}}
"#,
        types.join(",")
    );
    Ok((code, outputs))
}

fn parse_value(ty: &str, s: &str) -> Result<Value> {
    if ty == "bool" {
        return Ok(Value::Bool(s.parse()?));
    }
    Value::integer(ty, s.parse()?).context("Нативный результат вне диапазона")
}

fn run(
    exe: &Path,
    dir: &Path,
    inputs: &Inputs,
    n: &Node,
    outputs: &[String],
    deadline: Instant,
) -> Result<Outcome> {
    ensure!(inputs.len() == n.inputs.len(), "Неверное число аргументов");
    let args = n
        .inputs
        .iter()
        .map(|p| {
            let v = inputs
                .get(&p.id)
                .with_context(|| format!("Нет аргумента {}", p.id))?;
            ensure!(v.ty() == p.ty, "Неверный тип аргумента {}", p.id);
            argument(v)
        })
        .collect::<Result<Vec<_>>>()?;
    let reply = tempfile::NamedTempFile::new_in(dir)?;
    let status = match circuit_mir::process::status_until(
        Command::new(exe)
            .arg(reply.path())
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
        deadline,
    ) {
        Ok(status) => status,
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
            return Ok(Outcome::Open {
                message: e.to_string(),
            });
        }
        Err(e) => return Err(e).context("Не удалось запустить нативный пример"),
    };
    if !status.success() {
        return Ok(Outcome::Open {
            message: format!("Нативный процесс завершился с ошибкой {status}"),
        });
    }
    let line = fs::read_to_string(reply.path())?;
    if line.is_empty() {
        return Ok(Outcome::Open {
            message: "Нет результата нативного запуска".into(),
        });
    }
    if line == "CIRCUIT_NATIVE_V1\tPANIC" {
        return Ok(Outcome::Panic {
            message: "Rust panic".into(),
        });
    }
    let Some(raw) = line.strip_prefix("CIRCUIT_NATIVE_V1\tRETURN\t") else {
        return Ok(Outcome::Open {
            message: "Некорректный ответ нативного запуска".into(),
        });
    };
    let values = raw.split('\t').collect::<Vec<_>>();
    ensure!(
        values.len() == outputs.len(),
        "Неверное число нативных результатов"
    );
    let values = outputs
        .iter()
        .zip(values)
        .map(|(t, v)| parse_value(t, v))
        .collect::<Result<_>>()?;
    Ok(Outcome::Returned { values })
}

/// Run selected witnesses and scenario rows against the exact library artifact
/// returned by the requested Cargo build. This executes trusted project code.
pub fn check(
    root: &Path,
    w: &Workspace,
    b: &circuit_mir::Build,
    id: &str,
    proof: Option<&circuit_prove::Report>,
    example: Option<&Inputs>,
) -> Result<Summary> {
    check_until(
        root,
        w,
        b,
        id,
        proof,
        example,
        Instant::now() + Duration::from_secs(15),
    )
}

pub(crate) fn require_host(b: &circuit_mir::Build) -> Result<()> {
    ensure!(
        b.is_host(),
        "Нативный запуск требует сборки для платформы хоста. Цель Cargo — {}. Для проверки без запуска используйте --mir без --native.",
        b.target
    );
    Ok(())
}

pub fn check_until(
    root: &Path,
    w: &Workspace,
    b: &circuit_mir::Build,
    id: &str,
    proof: Option<&circuit_prove::Report>,
    example: Option<&Inputs>,
    deadline: Instant,
) -> Result<Summary> {
    require_host(b)?;
    let n = w.view.schema.node(id).context("Узел не найден")?;
    let scenarios: Vec<_> = if example.is_none() {
        w.view
            .schema
            .scenarios
            .iter()
            .filter(|s| s.node == id)
            .collect()
    } else {
        vec![]
    };
    let mut jobs = Vec::new();
    if let Some(x) = example {
        jobs.push(("вход".to_owned(), x.clone()));
    } else if let Some(p) = proof {
        for (name, x) in [
            ("различие", &p.witness),
            ("паника схемы", &p.safety.left_witness),
            ("паника кода", &p.safety.right_witness),
        ] {
            if let Some(x) = x {
                jobs.push((name.to_owned(), x.clone()));
            }
        }
    }
    if jobs.is_empty() && scenarios.is_empty() {
        return Ok(Summary {
            observations: vec![],
        });
    }
    ensure!(Instant::now() < deadline, "Истекло время нативного запуска");
    let (source, outputs) = harness(root, w, b, n)?;
    let rlib = b
        .rlib
        .as_ref()
        .context("Cargo не вернул rlib выбранной библиотеки")?
        .canonicalize()?;
    let target = b.target_dir.canonicalize()?;
    ensure!(
        rlib.starts_with(&target),
        "Артефакт библиотеки находится вне каталога сборки"
    );
    let dir = tempfile::Builder::new()
        .prefix("native-")
        .tempdir_in(&target)?;
    let file = dir.path().join("main.rs");
    let exe = dir.path().join(if cfg!(windows) {
        "native.exe"
    } else {
        "native"
    });
    fs::write(&file, source)?;
    let out = circuit_mir::process::output_until(
        Command::new("rustc")
            .current_dir(root)
            .arg(&file)
            .arg("--edition=2024")
            .arg("--extern")
            .arg(format!("subject={}", rlib.display()))
            .args(
                b.dependency_dirs
                    .iter()
                    .map(|p| format!("-Ldependency={}", p.display())),
            )
            .arg("-o")
            .arg(&exe),
        Some(deadline),
    )
    .context("Сборка нативного примера")?;
    ensure!(
        out.status.success(),
        "Не удалось скомпилировать нативный вызов {id}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let observe = |inputs: Inputs, origin: String| -> Result<Observation> {
        let expected = execute_until(
            &w.view.schema,
            &n.id,
            &inputs,
            &Options::default(),
            Some(deadline),
        )
        .outcome;
        let actual = run(&exe, dir.path(), &inputs, n, &outputs, deadline)?;
        let differs = verify::difference(&expected, &actual);
        Ok(Observation {
            origin,
            inputs,
            expected,
            actual,
            differs,
        })
    };
    let mut observations = Vec::new();
    for (origin, inputs) in jobs {
        observations.push(observe(inputs, origin)?);
    }
    for scenario in scenarios {
        let mut feedback: BTreeMap<String, Value> = BTreeMap::new();
        for (i, row) in scenario.rows.iter().enumerate() {
            let mut inputs = row.clone();
            for (input, output) in &scenario.feedback {
                if let Some(v) = feedback.get(output) {
                    inputs.insert(input.clone(), v.clone());
                }
            }
            let observation = observe(inputs, format!("{} · шаг {}", scenario.name, i + 1))?;
            feedback.clear();
            if let Outcome::Returned { values } = &observation.actual {
                for (r, v) in n.results.iter().zip(values) {
                    feedback.insert(r.r#ref.clone(), v.clone());
                }
                for (p, v) in n.outputs.iter().zip(values) {
                    feedback.insert(p.id.clone(), v.clone());
                }
            }
            let returned = matches!(observation.actual, Outcome::Returned { .. });
            observations.push(observation);
            if !returned {
                break;
            }
        }
    }
    Ok(Summary { observations })
}
