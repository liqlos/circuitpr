#![feature(rustc_private)]
extern crate rustc_data_structures;
extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_interface;
extern crate rustc_middle;
extern crate rustc_span;
use rustc_data_structures::{
    fingerprint::Fingerprint,
    stable_hash::{StableHash, StableHasher},
};
use rustc_driver::{Callbacks, Compilation};
use rustc_hir::{def::DefKind, def_id::DefId};
use rustc_middle::{
    mir::{Body, TerminatorKind},
    ty::{self, TyCtxt},
};
use serde_json::json;
use std::{env, fs, hash::Hasher, io::Write, path::PathBuf, process::Command};

mod scalar;

struct Inspect(PathBuf);
impl Callbacks for Inspect {
    fn config(&mut self, config: &mut rustc_interface::interface::Config) {
        // Match rustc's TimePassesCallbacks for the existing --emit=mir reader.
        config.opts.trimmed_def_paths = true;
    }

    fn after_analysis<'tcx>(
        &mut self,
        _: &rustc_interface::interface::Compiler,
        tcx: TyCtxt<'tcx>,
    ) -> Compilation {
        ty::print::with_no_trimmed_paths!(self.collect(tcx));
        Compilation::Continue
    }
}

fn supported_call<'tcx>(
    tcx: TyCtxt<'tcx>,
    env: ty::TypingEnv<'tcx>,
    def: DefId,
    args: ty::GenericArgsRef<'tcx>,
) -> bool {
    !scalar::has_non_lifetime_substitutions(args)
        && tcx.is_mir_available(def)
        && tcx.intrinsic(def).is_none()
        && ty::Instance::try_resolve(tcx, env, def, args)
            .ok()
            .flatten()
            .is_some_and(|target| matches!(target.def, ty::InstanceKind::Item(d) if d == def))
}

fn mir_calls<'tcx>(
    tcx: TyCtxt<'tcx>,
    env: ty::TypingEnv<'tcx>,
    body: &Body<'tcx>,
) -> (Vec<serde_json::Value>, bool, Vec<DefId>) {
    let mut calls = vec![];
    let mut drops = false;
    let mut supported_external = vec![];
    for (block, bb) in body.basic_blocks.iter().enumerate() {
        match &bb.terminator().kind {
            TerminatorKind::Call { func, .. } | TerminatorKind::TailCall { func, .. } => {
                let ty = func.ty(&body.local_decls, tcx);
                if let ty::FnDef(def, args) = *ty.kind() {
                    let target = ty::Instance::try_resolve(tcx, env, def, args.skip_binder())
                        .ok()
                        .flatten();
                    if !def.is_local() && supported_call(tcx, env, def, args.skip_binder()) {
                        supported_external.push(def);
                    }
                    let path = tcx.def_path_str(def);
                    let core = tcx.lang_items().sized_trait().map(|id| id.krate);
                    let standard_ord = core == Some(def.krate)
                        && [
                            "std::cmp::min",
                            "std::cmp::max",
                            "std::cmp::Ord::min",
                            "std::cmp::Ord::max",
                            "core::cmp::min",
                            "core::cmp::max",
                            "core::cmp::Ord::min",
                            "core::cmp::Ord::max",
                        ]
                        .contains(&path.as_str());
                    calls.push(json!({
                        "block": block,
                        "standard_ord": standard_ord,
                        "path": path,
                        "id": format!("{:?}", tcx.def_path_hash(def)),
                        "crate": tcx.crate_name(def.krate).to_string(),
                        "instance": target.map(|v| tcx.def_path_str(v.def_id())),
                        "args": format!("{args:?}")
                    }));
                } else {
                    calls.push(json!({"indirect": ty.to_string()}))
                }
            }
            TerminatorKind::Drop { .. } => drops = true,
            _ => {}
        }
    }
    (calls, drops, supported_external)
}

fn body_fingerprint<'tcx>(tcx: TyCtxt<'tcx>, body: &Body<'tcx>) -> Fingerprint {
    let mut hasher = StableHasher::new();
    tcx.with_stable_hashing_context(|mut cx| {
        cx.while_hashing_spans(false, |cx| {
            body.arg_count.stable_hash(cx, &mut hasher);
            for local in body.local_decls.iter() {
                local.ty.stable_hash(cx, &mut hasher);
            }
            for bb in body.basic_blocks.iter() {
                bb.stable_hash(cx, &mut hasher);
            }
        });
    });
    hasher.finish()
}

fn external_effects<'tcx>(tcx: TyCtxt<'tcx>, body: &Body<'tcx>, result: &str) -> Vec<String> {
    let mut effects = vec![];
    if result.contains("Future") || result.contains("async") {
        effects.push("async".into());
    }
    for bb in body.basic_blocks.iter() {
        match &bb.terminator().kind {
            TerminatorKind::Call { func, .. } | TerminatorKind::TailCall { func, .. } => {
                let ty = func.ty(&body.local_decls, tcx);
                if let ty::FnDef(def, _) = *ty.kind() {
                    if !def.is_local() || !tcx.is_mir_available(def) {
                        effects.push("external".into());
                    }
                } else {
                    effects.push("indirect".into());
                }
            }
            TerminatorKind::Drop { .. } => effects.push("drop".into()),
            TerminatorKind::Assert { .. } | TerminatorKind::Unreachable => {
                effects.push("panic".into())
            }
            _ => {}
        }
    }
    effects.sort();
    effects.dedup();
    effects
}

fn fingerprint_bytes(bytes: &[u8]) -> String {
    let mut hasher = StableHasher::new();
    hasher.write(bytes);
    let hash: Fingerprint = hasher.finish();
    format!("{hash:?}")
}

fn write_environment(tcx: TyCtxt<'_>, dir: &std::path::Path) {
    let executable = env::current_exe().expect("driver executable");
    let bytes = fs::read(executable).expect("driver executable metadata");
    let krate = tcx.crate_name(rustc_hir::def_id::LOCAL_CRATE).to_string();
    let mut cfg = vec![];
    let mut features = vec![];
    for entry in tcx.sess.config.iter() {
        let name = entry.0.to_string();
        let value = entry.1.as_ref().map(|value| value.to_string());
        if name == "feature" && value.is_some() {
            features.push(value.clone().unwrap());
        }
        cfg.push(match value {
            Some(value) => format!("{name}={value}"),
            None => name,
        });
    }
    let mut language_features = tcx
        .features()
        .enabled_features()
        .iter()
        .map(|feature| feature.to_string())
        .collect::<Vec<_>>();
    cfg.sort();
    features.sort();
    language_features.sort();
    cfg.dedup();
    features.dedup();
    language_features.dedup();
    let row = json!({
        "schema": 1,
        "crate": krate,
        "features": features,
        "language_features": language_features,
        "cfg": cfg,
        "target": tcx.sess.target.llvm_target.to_string(),
        "rustc": env!("CIRCUIT_VERSION"),
        "driver": fingerprint_bytes(&bytes),
        "options": format!("{:?}", tcx.sess.opts.dep_tracking_hash(true)),
    });
    let path = dir.join(format!(
        "circuit-environment-{}-{}.json",
        krate,
        std::process::id()
    ));
    fs::write(path, serde_json::to_vec(&row).unwrap()).unwrap();
}

impl Inspect {
    fn collect(&self, tcx: TyCtxt<'_>) {
        write_environment(tcx, &self.0);
        let sm = tcx.sess.source_map();
        let krate = tcx.crate_name(rustc_hir::def_id::LOCAL_CRATE);
        let mut out = fs::File::create(self.0.join(format!(
            "{}-{}.jsonl",
            krate,
            std::process::id()
        )))
        .unwrap();
        let mut external = std::collections::HashSet::new();
        for &id in tcx.mir_keys(()).iter() {
            if !matches!(tcx.def_kind(id), DefKind::Fn | DefKind::AssocFn) {
                continue;
            }
            let Some(span) = tcx.def_ident_span(id.to_def_id()) else {
                continue;
            };
            let Some(file) = sm.span_to_filename(span).into_local_path() else {
                continue;
            };
            let Ok(file) = file.canonicalize() else {
                continue;
            };
            let mir = tcx.optimized_mir(id.to_def_id());
            let typing = ty::TypingEnv::post_analysis(tcx, id);
            let (calls, drops, supported_external) = mir_calls(tcx, typing, mir);
            external.extend(supported_external);
            let hash = body_fingerprint(tcx, mir);
            let (program, unsupported) = match scalar::program(tcx, typing, mir) {
                Ok(program) => (Some(program), None),
                Err(error) => (None, Some(error.into_json())),
            };
            let row = json!({
                "program": program,
                "unsupported": unsupported,
                "crate": krate.to_string(),
                "path": tcx.def_path_str(id),
                "name": tcx.item_name(id.to_def_id()).to_string(),
                "def": format!("{:?}",tcx.def_path_hash(id.to_def_id())),
                "file": file,
                "offset": sm.lookup_byte_offset(span.lo()).sf.original_relative_byte_pos(span.lo()).0,
                "line": sm.lookup_char_pos(span.lo()).line,
                "expanded": span.from_expansion() || tcx.def_span(id).from_expansion(),
                "target": tcx.sess.target.llvm_target.to_string(),
                "generic": tcx.generics_of(id).count()>0,
                "inputs": mir.args_iter().map(|a|mir.local_decls[a].ty.to_string()).collect::<Vec<_>>(),
                "result": mir.return_ty().to_string(),
                "calls": calls,
                "drop": drops,
                "blocks": mir.basic_blocks.len(),
                "body": format!("{hash:?}"),
            });
            writeln!(out, "{row}").unwrap();
        }
        let mut pending: Vec<_> = external.iter().copied().collect();
        while let Some(def) = pending.pop() {
            let body = tcx.optimized_mir(def);
            let env = ty::TypingEnv::post_analysis(tcx, def);
            let (calls, drops, supported_external) = mir_calls(tcx, env, body);
            let hash = body_fingerprint(tcx, body);
            let result = body.return_ty().to_string();
            let mut effects = external_effects(tcx, body, &result);
            let identity_program = if effects.iter().all(|effect| effect == "external") {
                scalar::atomic_identity_program(tcx, body, def)
                    .or_else(|| scalar::string_identity_program(tcx, body, def))
            } else {
                None
            };
            if identity_program.is_some() && tcx.def_path_str(def).ends_with("::load") {
                effects.push("panic".into());
                effects.sort();
                effects.dedup();
            }
            let (program, unsupported) = match identity_program {
                Some(program) => (Some(program), None),
                None => match scalar::program(tcx, env, body) {
                    Ok(program) => (Some(program), None),
                    Err(error) => (None, Some(error.into_json())),
                },
            };
            if program.is_some() {
                for next in supported_external {
                    if external.insert(next) {
                        pending.push(next);
                    }
                }
            }
            writeln!(out, "{}", json!({
                "external": tcx.def_path_str(def),
                "def": format!("{:?}", tcx.def_path_hash(def)),
                "program": program,
                "unsupported": unsupported,
                "crate": tcx.crate_name(def.krate).to_string(),
                "path": tcx.def_path_str(def),
                "inputs": body.args_iter().map(|a| body.local_decls[a].ty.to_string()).collect::<Vec<_>>(),
                "result": result,
                "calls": calls,
                "drop": drops,
                "blocks": body.basic_blocks.len(),
                "body": format!("{hash:?}"),
                "effects": effects,
            })).unwrap();
        }
    }
}
fn main() -> std::process::ExitCode {
    let mut args: Vec<_> = env::args().skip(1).collect();
    let Some(dir) = env::var_os("CIRCUIT_FACTS") else {
        panic!("set CIRCUIT_FACTS to an output directory")
    };
    if !args.iter().any(|x| x == "--crate-name")
        || args
            .iter()
            .any(|x| x == "___" || x == "build_script_build" || x == "proc-macro")
    {
        std::process::exit(
            Command::new(&args[0])
                .args(&args[1..])
                .status()
                .unwrap()
                .code()
                .unwrap_or(1),
        );
    }
    let version = Command::new(&args[0]).arg("-vV").output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        env!("CIRCUIT_VERSION"),
        "rebuild circuit-rustc for this toolchain"
    );
    if !args.iter().any(|x| x == "--sysroot") {
        args.extend(["--sysroot".into(), env!("CIRCUIT_SYSROOT").into()]);
    }
    rustc_driver::catch_with_exit_code(|| {
        rustc_driver::run_compiler(&args, &mut Inspect(dir.into()))
    })
}
