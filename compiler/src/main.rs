#![feature(rustc_private)]
extern crate rustc_data_structures;
extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_interface;
extern crate rustc_middle;
use rustc_data_structures::{
    fingerprint::Fingerprint,
    stable_hash::{StableHash, StableHasher},
};
use rustc_driver::{Callbacks, Compilation};
use rustc_hir::def::DefKind;
use rustc_middle::{
    mir::TerminatorKind,
    ty::{self, TyCtxt},
};
use serde_json::json;
use std::{env, fs, io::Write, path::PathBuf, process::Command};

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

impl Inspect {
    fn collect(&self, tcx: TyCtxt<'_>) {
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
            let mut calls = vec![];
            let mut drops = false;
            let typing = ty::TypingEnv::post_analysis(tcx, id);
            for bb in mir.basic_blocks.iter() {
                match &bb.terminator().kind {
                    TerminatorKind::Call { func, .. } | TerminatorKind::TailCall { func, .. } => {
                        let ty = func.ty(&mir.local_decls, tcx);
                        if let ty::FnDef(def, args) = *ty.kind() {
                            let target =
                                ty::Instance::try_resolve(tcx, typing, def, args.skip_binder())
                                    .ok()
                                    .flatten();
                            if !def.is_local()
                                && args.skip_binder().is_empty()
                                && tcx.is_mir_available(def)
                                && tcx.intrinsic(def).is_none()
                            {
                                external.insert(def);
                            }
                            calls.push(json!({
                                "path": tcx.def_path_str(def),
                                "id": format!("{:?}",tcx.def_path_hash(def)),
                                "crate": tcx.crate_name(def.krate).to_string(),
                                "instance": target.map(|v|tcx.def_path_str(v.def_id())),
                                "args": format!("{args:?}")
                            }));
                        } else {
                            calls.push(json!({"indirect":ty.to_string()}))
                        }
                    }
                    TerminatorKind::Drop { .. } => drops = true,
                    _ => {}
                }
            }
            let mut hasher = StableHasher::new();
            tcx.with_stable_hashing_context(|mut cx| {
                cx.while_hashing_spans(false, |cx| {
                    mir.arg_count.stable_hash(cx, &mut hasher);
                    for local in mir.local_decls.iter() {
                        local.ty.stable_hash(cx, &mut hasher)
                    }
                    for bb in mir.basic_blocks.iter() {
                        bb.stable_hash(cx, &mut hasher)
                    }
                })
            });
            let hash: Fingerprint = hasher.finish();
            let row = json!({
                "program": scalar::program(tcx, typing, mir),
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
            if let Some(program) = scalar::program(tcx, env, body) {
                for block in body.basic_blocks.iter() {
                    if let TerminatorKind::Call { func, .. } = &block.terminator().kind
                        && let ty::FnDef(next, _) = *func.ty(&body.local_decls, tcx).kind()
                        && external.insert(next)
                    {
                        pending.push(next);
                    }
                }
                writeln!(out,"{}",json!({"external":tcx.def_path_str(def),"def":format!("{:?}",tcx.def_path_hash(def)),"program":program})).unwrap();
            }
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
