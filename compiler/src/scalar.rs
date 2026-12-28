use rustc_middle::{
    mir::{
        AggregateKind, BinOp, Body, BorrowKind, CastKind, Operand, Place, ProjectionElem, Rvalue,
        StatementKind, TerminatorKind, UnOp,
    },
    ty::{self, Ty, TyCtxt, TypeVisitableExt, UintTy},
};
use rustc_span::sym;
use serde_json::{Value, json};

pub struct Unsupported {
    stage: &'static str,
    operation: String,
    block: Option<usize>,
    statement: Option<usize>,
}

impl Unsupported {
    fn new(
        stage: &'static str,
        operation: String,
        block: Option<usize>,
        statement: Option<usize>,
    ) -> Self {
        Self {
            stage,
            operation,
            block,
            statement,
        }
    }

    pub fn into_json(self) -> Value {
        json!({
            "stage": self.stage,
            "operation": self.operation,
            "block": self.block,
            "statement": self.statement,
        })
    }
}

pub fn has_non_lifetime_substitutions<'tcx>(args: &[ty::GenericArg<'tcx>]) -> bool {
    args.iter()
        .any(|arg| !matches!(arg.kind(), ty::GenericArgKind::Lifetime(_)))
}

fn substitution_kind<'tcx>(args: &[ty::GenericArg<'tcx>]) -> &'static str {
    let has_type = args
        .iter()
        .any(|arg| matches!(arg.kind(), ty::GenericArgKind::Type(_)));
    let has_const = args
        .iter()
        .any(|arg| matches!(arg.kind(), ty::GenericArgKind::Const(_)));
    match (has_type, has_const) {
        (true, true) => "type and const substitutions",
        (true, false) => "type substitutions",
        (false, true) => "const substitutions",
        (false, false) => "lifetime-only arguments",
    }
}

fn adt_identity<'tcx>(tcx: TyCtxt<'tcx>, adt: ty::AdtDef<'tcx>, ty: Ty<'tcx>) -> String {
    let erased = tcx.erase_and_anonymize_regions(ty);
    if adt.did().is_local() {
        format!(
            "{}::{}::{}",
            tcx.crate_name(adt.did().krate),
            tcx.def_path_str(adt.did()),
            erased
        )
    } else {
        format!(
            "{:x}:{:?}:{}",
            tcx.stable_crate_id(adt.did().krate).as_u64(),
            tcx.def_path_hash(adt.did()),
            erased
        )
    }
}

fn enum_shape<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<Value> {
    let ty::Adt(adt, args) = *ty.kind() else {
        return None;
    };
    if !adt.is_enum() || adt.has_dtor(tcx) || !args.is_empty() || adt.variants().is_empty() {
        return None;
    }
    let mut variants = vec![];
    for (index, variant) in adt.variants().iter_enumerated() {
        if !variant.fields.is_empty() {
            return None;
        }
        let discr = adt
            .discriminant_for_variant(tcx, index)
            .to_string()
            .parse::<u64>()
            .ok()?;
        variants.push((variant.name.to_string(), discr));
    }
    Some(json!({"enum":adt_identity(tcx, adt, ty), "variants":variants, "ref":false}))
}

fn token_shape<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<Value> {
    let ty::Adt(adt, args) = *ty.kind() else {
        return None;
    };
    if !adt.is_struct() || adt.has_dtor(tcx) || adt.variants().len() != 1 {
        return None;
    }
    let identity = adt_identity(tcx, adt, ty);
    if adt.is_phantom_data() {
        return Some(json!({"token": identity, "fields": []}));
    }
    if !ty.has_param() {
        let erased = tcx.erase_and_anonymize_regions(ty);
        let layout = tcx
            .layout_of(ty::TypingEnv::fully_monomorphized().as_query_input(erased))
            .ok()?;
        if layout.size.bytes() != 0 {
            return None;
        }
    }
    let mut fields = vec![];
    for field in adt.non_enum_variant().fields.iter() {
        fields.push(token_shape(tcx, field.ty(tcx, args).skip_norm_wip())?);
    }
    Some(json!({"token": identity, "fields": fields}))
}

fn record_shape<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<Value> {
    let ty::Adt(adt, args) = *ty.kind() else {
        return None;
    };
    if !adt.is_struct() || adt.has_dtor(tcx) || ty.has_param() || adt.variants().len() != 1 {
        return None;
    }
    let erased = tcx.erase_and_anonymize_regions(ty);
    let layout = tcx
        .layout_of(ty::TypingEnv::fully_monomorphized().as_query_input(erased))
        .ok()?;
    if layout.largest_niche.is_some() {
        return None;
    }
    let mut fields = vec![];
    for field in adt.non_enum_variant().fields.iter() {
        fields.push(shape(tcx, field.ty(tcx, args).skip_norm_wip())?);
    }
    let identity = adt_identity(tcx, adt, ty);
    Some(json!({"record": identity, "fields": fields}))
}

fn atomic_shape<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<Value> {
    let ty::Adt(adt, args) = *ty.kind() else {
        return None;
    };
    if !adt.is_struct()
        || args.len() != 1
        || tcx.get_diagnostic_item(sym::Atomic) != Some(adt.did())
    {
        return None;
    }
    let value = shape(tcx, args[0].expect_ty())?;
    if !value.is_string() {
        return None;
    }
    let identity = adt_identity(tcx, adt, ty);
    Some(json!({"atomic": identity, "value": value}))
}

fn bounded_string_shape() -> Value {
    json!({"string": {"alphabet": ["a", "b"], "max_len": 2}})
}

fn shape<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<Value> {
    match *ty.kind() {
        ty::Bool
        | ty::Uint(UintTy::U8 | UintTy::U16 | UintTy::U32 | UintTy::U64)
        | ty::Int(ty::IntTy::I8 | ty::IntTy::I16 | ty::IntTy::I32 | ty::IntTy::I64) => {
            Some(json!(ty.to_string()))
        }
        ty::Int(ty::IntTy::Isize) => Some(json!(format!(
            "isize{}",
            tcx.data_layout.pointer_size().bits()
        ))),
        ty::Uint(UintTy::Usize) => Some(json!(format!(
            "usize{}",
            tcx.data_layout.pointer_size().bits()
        ))),
        ty::Tuple(fields) => Some(Value::Array(
            fields
                .iter()
                .map(|t| shape(tcx, t))
                .collect::<Option<Vec<_>>>()?,
        )),
        ty::Adt(..) => atomic_shape(tcx, ty)
            .or_else(|| enum_shape(tcx, ty))
            .or_else(|| token_shape(tcx, ty))
            .or_else(|| record_shape(tcx, ty)),
        ty::Ref(_, inner, ty::Mutability::Not) => {
            let inner = if matches!(*inner.kind(), ty::Str) {
                bounded_string_shape()
            } else {
                shape(tcx, inner)?
            };
            Some(json!({"reference": inner}))
        }
        _ => None,
    }
}

fn is_core_ordering<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    let ty::Adt(adt, args) = *ty.kind() else {
        return false;
    };
    adt.is_enum() && args.is_empty() && tcx.get_diagnostic_item(sym::Ordering) == Some(adt.did())
}

fn is_core_atomic_method<'tcx>(tcx: TyCtxt<'tcx>, def: rustc_hir::def_id::DefId) -> bool {
    let Some(impl_def) = tcx.inherent_impl_of_assoc(def) else {
        return false;
    };
    let Some(adt) = tcx
        .type_of(impl_def)
        .instantiate_identity()
        .skip_norm_wip()
        .ty_adt_def()
    else {
        return false;
    };
    tcx.get_diagnostic_item(sym::Atomic) == Some(adt.did())
}

pub fn atomic_identity_program<'tcx>(
    tcx: TyCtxt<'tcx>,
    body: &Body<'tcx>,
    def: rustc_hir::def_id::DefId,
) -> Option<Value> {
    let path = tcx.def_path_str(def);
    let is_load = path.ends_with("::load");
    if !is_core_atomic_method(tcx, def) || !(is_load || path.ends_with("::new")) {
        return None;
    }
    let mut inputs = vec![];
    let mut input_types = vec![];
    for arg in body.args_iter() {
        let ty = body.local_decls[arg].ty;
        input_types.push(ty);
        inputs.push(shape(tcx, ty)?);
    }
    let result = shape(tcx, body.return_ty())?;
    if is_load {
        if inputs.len() != 2 || !is_core_ordering(tcx, input_types[1]) {
            return None;
        }
        let reference = inputs[0].get("reference")?;
        let atomic = reference.get("atomic")?.as_str()?;
        let value = reference.get("value")?.as_str()?;
        if atomic.is_empty() || result.as_str()? != value {
            return None;
        }
        let ordering = inputs[1].as_object()?;
        if ordering.get("ref")?.as_bool()? {
            return None;
        }
        let variants = ordering.get("variants")?.as_array()?;
        if variants.len() != 5 {
            return None;
        }
        let mut cases = vec![];
        let mut discriminants = vec![];
        let mut invalid = 0;
        for variant in variants {
            let pair = variant.as_array()?;
            if pair.len() != 2 {
                return None;
            }
            let name = pair[0].as_str()?;
            let discriminant = pair[1].as_u64()?;
            discriminants.push(discriminant);
            match name {
                "Relaxed" | "Acquire" | "SeqCst" => {
                    cases.push(json!([discriminant, 1]));
                }
                "Release" | "AcqRel" => invalid += 1,
                _ => return None,
            }
        }
        discriminants.sort_unstable();
        if cases.len() != 3 || invalid != 2 || discriminants != vec![0, 1, 2, 3, 4] {
            return None;
        }
        return Some(json!({
            "blocks": [
                [[], ["switch", ["read", [2, []]], cases, 2]],
                [[[[0, []], ["read", [1, []]]]], ["return"]],
                [[], ["assert", ["const", 0], 1, 1]]
            ],
            "inputs": inputs,
            "result": result
        }));
    }
    if inputs.len() != 1 {
        return None;
    }
    let input = inputs[0].as_str()?;
    let atomic = result.get("atomic")?.as_str()?;
    let value = result.get("value")?.as_str()?;
    if atomic.is_empty() || input != value {
        return None;
    }
    Some(json!({
        "blocks": [[[[[0, []], ["read", [1, []]]]], ["return"]]],
        "inputs": inputs,
        "result": result
    }))
}

fn bounded_string_domain() -> Vec<(u64, u64)> {
    let mut values = vec![(0, 1)];
    for length in 1u64..=2 {
        for _ in 0..(1u64 << length) {
            values.push((length, 0));
        }
    }
    values
}

fn constant_return(value: u64) -> Value {
    json!([[[[0, []], ["const", value]]], ["return"]])
}

fn is_shared_str<'tcx>(ty: Ty<'tcx>) -> bool {
    matches!(
        *ty.kind(),
        ty::Ref(_, inner, ty::Mutability::Not) if matches!(*inner.kind(), ty::Str)
    )
}

fn is_core_str_method<'tcx>(tcx: TyCtxt<'tcx>, def: rustc_hir::def_id::DefId) -> bool {
    let Some(impl_def) = tcx.inherent_impl_of_assoc(def) else {
        return false;
    };
    let owner = tcx.type_of(impl_def).instantiate_identity().skip_norm_wip();
    matches!(*owner.kind(), ty::Str)
}

fn string_predicate_kind<'tcx>(
    tcx: TyCtxt<'tcx>,
    def: rustc_hir::def_id::DefId,
) -> Option<&'static str> {
    let path = tcx.def_path_str(def);
    let kind = match path.as_str() {
        "core::str::<impl str>::starts_with" => "starts_with",
        "core::str::<impl str>::ends_with" => "ends_with",
        "core::str::<impl str>::contains" => "contains",
        _ => return None,
    };
    is_core_str_method(tcx, def).then_some(kind)
}

pub fn supported_substitutions<'tcx>(
    tcx: TyCtxt<'tcx>,
    def: rustc_hir::def_id::DefId,
    args: &[ty::GenericArg<'tcx>],
) -> bool {
    if !has_non_lifetime_substitutions(args) {
        return true;
    }
    if string_predicate_kind(tcx, def).is_none() {
        return false;
    }
    args.iter().all(|arg| match arg.kind() {
        ty::GenericArgKind::Lifetime(_) => true,
        ty::GenericArgKind::Type(ty) => is_shared_str(ty),
        ty::GenericArgKind::Const(_) => false,
    })
}

pub fn string_identity_program<'tcx>(
    tcx: TyCtxt<'tcx>,
    body: &Body<'tcx>,
    def: rustc_hir::def_id::DefId,
) -> Option<Value> {
    let path = tcx.def_path_str(def);
    let kind = match path.as_str() {
        "core::str::<impl str>::len" => "len",
        "core::str::<impl str>::is_empty" => "is_empty",
        _ => return None,
    };
    if !is_core_str_method(tcx, def) {
        return None;
    }
    let mut inputs = vec![];
    let mut input_types = vec![];
    for arg in body.args_iter() {
        let ty = body.local_decls[arg].ty;
        input_types.push(ty);
        inputs.push(shape(tcx, ty)?);
    }
    let result = shape(tcx, body.return_ty())?;
    if inputs.len() != 1 || input_types.iter().any(|ty| !is_shared_str(*ty)) {
        return None;
    }
    let expected = if kind == "len" {
        format!("usize{}", tcx.data_layout.pointer_size().bits())
    } else {
        "bool".into()
    };
    if result.as_str()? != expected {
        return None;
    }
    let domain = bounded_string_domain();
    let mut cases = vec![];
    let mut blocks = vec![];
    for (index, (length, empty)) in domain.iter().enumerate() {
        let value = if kind == "len" { *length } else { *empty };
        cases.push(json!([index, index + 1]));
        blocks.push(constant_return(value));
    }
    let default = domain.len() + 1;
    blocks.push(constant_return(0));
    let mut all = vec![json!([[], ["switch", ["read", [1, []]], cases, default]])];
    all.extend(blocks);
    Some(json!({
        "blocks": all,
        "inputs": inputs,
        "result": result
    }))
}

fn contains_ref(shape: &Value) -> bool {
    match shape {
        Value::Array(fields) => fields.iter().any(contains_ref),
        Value::Object(object) => {
            object.contains_key("reference")
                || object.get("ref").and_then(Value::as_bool) == Some(true)
                || object
                    .get("fields")
                    .and_then(Value::as_array)
                    .is_some_and(|fields| fields.iter().any(contains_ref))
        }
        _ => false,
    }
}

fn place<'tcx>(tcx: TyCtxt<'tcx>, body: &Body<'tcx>, p: Place<'tcx>, write: bool) -> Option<Value> {
    let mut fields = vec![];
    for (index, projection) in p.projection.iter().enumerate() {
        match projection {
            ProjectionElem::Field(i, _) => fields.push(i.as_u32()),
            ProjectionElem::Deref if !write && index == 0 => {
                let ty::Ref(_, inner, ty::Mutability::Not) = *body.local_decls[p.local].ty.kind()
                else {
                    return None;
                };
                shape(tcx, inner)?;
            }
            _ => return None,
        }
    }
    Some(json!([p.local.as_u32(), fields]))
}

fn operand<'tcx>(
    tcx: TyCtxt<'tcx>,
    env: ty::TypingEnv<'tcx>,
    body: &Body<'tcx>,
    o: &Operand<'tcx>,
) -> Option<Value> {
    match o {
        Operand::Copy(p) | Operand::Move(p) => Some(json!(["read", place(tcx, body, *p, false)?])),
        Operand::Constant(c) => {
            let ty = c.const_.ty();
            shape(tcx, ty)?;
            let bits = c.const_.try_eval_bits(tcx, env)?;
            Some(json!(["const", u64::try_from(bits).ok()?]))
        }
        _ => None,
    }
}

fn place_ty<'tcx>(body: &Body<'tcx>, p: Place<'tcx>) -> Ty<'tcx> {
    let mut ty = body.local_decls[p.local].ty;
    for projection in p.projection.iter() {
        match projection {
            ProjectionElem::Field(_, field_ty) => ty = field_ty,
            ProjectionElem::Deref => {
                if let ty::Ref(_, inner, _) = *ty.kind() {
                    ty = inner;
                }
            }
            _ => (),
        }
    }
    ty
}

fn operand_ty<'tcx>(body: &Body<'tcx>, o: &Operand<'tcx>) -> Option<Ty<'tcx>> {
    match o {
        Operand::Copy(p) | Operand::Move(p) => Some(place_ty(body, *p)),
        Operand::Constant(c) => Some(c.const_.ty()),
        _ => None,
    }
}

fn rvalue<'tcx>(
    tcx: TyCtxt<'tcx>,
    env: ty::TypingEnv<'tcx>,
    body: &Body<'tcx>,
    r: &Rvalue<'tcx>,
) -> Option<Value> {
    let op = |o: &Operand<'tcx>| operand(tcx, env, body, o);
    match r {
        Rvalue::Use(o, _) => op(o),
        Rvalue::Ref(_, BorrowKind::Shared, p) => {
            Some(json!(["read", place(tcx, body, *p, false)?]))
        }
        Rvalue::Cast(CastKind::IntToInt, o, ty) => Some(json!([
            "cast",
            shape(tcx, *ty)?,
            op(o)?,
            shape(tcx, operand_ty(body, o)?)?
        ])),
        Rvalue::Discriminant(p) => Some(json!(["read", place(tcx, body, *p, false)?])),
        Rvalue::Aggregate(kind, args) => match &**kind {
            AggregateKind::Tuple => Some(json!([
                "tuple",
                args.iter().map(op).collect::<Option<Vec<_>>>()?
            ])),
            AggregateKind::Adt(def, variant, generic, _, _) => {
                let adt = tcx.adt_def(*def);
                if adt.has_dtor(tcx) {
                    return None;
                }
                if adt.is_enum() {
                    if !args.is_empty() || !generic.is_empty() {
                        return None;
                    }
                    let val = adt
                        .discriminant_for_variant(tcx, *variant)
                        .to_string()
                        .parse::<u64>()
                        .ok()?;
                    return Some(json!(["const", val]));
                }
                if !adt.is_struct() || adt.variants().len() != 1 {
                    return None;
                }
                let record_ty = tcx
                    .type_of(adt.did())
                    .instantiate(tcx, generic)
                    .skip_norm_wip();
                if !matches!(shape(tcx, record_ty), Some(Value::Object(ref object)) if object.contains_key("record"))
                    || args.len() != adt.non_enum_variant().fields.len()
                {
                    return None;
                }
                Some(json!([
                    "tuple",
                    args.iter().map(op).collect::<Option<Vec<_>>>()?
                ]))
            }
            _ => None,
        },
        Rvalue::UnaryOp(UnOp::Not, a) => Some(json!([
            "un",
            "Not",
            shape(tcx, operand_ty(body, a)?)?,
            op(a)?
        ])),
        Rvalue::BinaryOp(bin, args) => {
            let name = match bin {
                BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::AddWithOverflow
                | BinOp::SubWithOverflow
                | BinOp::MulWithOverflow
                | BinOp::Div
                | BinOp::Rem
                | BinOp::BitXor
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::Shl
                | BinOp::Shr
                | BinOp::Eq
                | BinOp::Lt
                | BinOp::Le
                | BinOp::Ne
                | BinOp::Ge
                | BinOp::Gt => format!("{bin:?}"),
                _ => return None,
            };
            let (a, b) = &**args;
            let ty = shape(tcx, operand_ty(body, a)?)?;
            if !ty.is_string() {
                return None;
            }
            Some(json!(["bin", name, ty, op(a)?, op(b)?]))
        }
        _ => None,
    }
}

pub fn program<'tcx>(
    tcx: TyCtxt<'tcx>,
    env: ty::TypingEnv<'tcx>,
    body: &Body<'tcx>,
) -> Result<Value, Unsupported> {
    let mut inputs = vec![];
    for (index, a) in body.args_iter().enumerate() {
        let ty = body.local_decls[a].ty;
        let value = shape(tcx, ty).ok_or_else(|| {
            Unsupported::new("input shape", format!("argument {index}: {ty}"), None, None)
        })?;
        inputs.push(value);
    }
    let result_ty = body.return_ty();
    let result = shape(tcx, result_ty).ok_or_else(|| {
        Unsupported::new(
            "return shape",
            format!("return type {result_ty}"),
            None,
            None,
        )
    })?;
    if contains_ref(&result) {
        return Err(Unsupported::new(
            "return shape",
            "reference in return value".into(),
            None,
            None,
        ));
    }
    let op = |o: &Operand<'tcx>| operand(tcx, env, body, o);
    let mut blocks = vec![];
    for (block_index, bb) in body.basic_blocks.iter().enumerate() {
        let mut stmts = vec![];
        for (statement_index, stmt) in bb.statements.iter().enumerate() {
            match &stmt.kind {
                StatementKind::Assign(pair) => {
                    let (p, r) = &**pair;
                    let destination_ty = place_ty(body, *p);
                    shape(tcx, destination_ty).ok_or_else(|| {
                        Unsupported::new(
                            "projection",
                            format!("destination type {destination_ty}"),
                            Some(block_index),
                            Some(statement_index),
                        )
                    })?;
                    let destination = place(tcx, body, *p, true).ok_or_else(|| {
                        Unsupported::new(
                            "projection",
                            format!(
                                "destination local {} with {} projections",
                                p.local.as_u32(),
                                p.projection.len()
                            ),
                            Some(block_index),
                            Some(statement_index),
                        )
                    })?;
                    let value = rvalue(tcx, env, body, r).ok_or_else(|| {
                        Unsupported::new(
                            "expression",
                            format!("{r:?}"),
                            Some(block_index),
                            Some(statement_index),
                        )
                    })?;
                    stmts.push(json!([destination, value]));
                }
                StatementKind::StorageLive(_)
                | StatementKind::StorageDead(_)
                | StatementKind::Nop => (),
                _ => {
                    return Err(Unsupported::new(
                        "statement",
                        format!("{:?}", stmt.kind),
                        Some(block_index),
                        Some(statement_index),
                    ));
                }
            }
        }
        let terminator = &bb.terminator().kind;
        let term = match terminator {
            TerminatorKind::Call {
                func,
                args,
                destination,
                target: Some(next),
                ..
            } => {
                let func_ty = func.ty(&body.local_decls, tcx);
                let ty::FnDef(def, generics) = *func_ty.kind() else {
                    return Err(Unsupported::new(
                        "call",
                        format!("indirect callee {func_ty}"),
                        Some(block_index),
                        None,
                    ));
                };
                let substitutions = generics.skip_binder();
                if !tcx.is_mir_available(def) {
                    return Err(Unsupported::new(
                        "call",
                        format!("unavailable body: {}", tcx.def_path_str(def)),
                        Some(block_index),
                        None,
                    ));
                }
                if !supported_substitutions(tcx, def, substitutions) {
                    let kind = substitution_kind(substitutions);
                    return Err(Unsupported::new(
                        "call",
                        format!("{kind}: {substitutions:?}"),
                        Some(block_index),
                        None,
                    ));
                }
                if tcx.intrinsic(def).is_some() {
                    return Err(Unsupported::new(
                        "call",
                        format!("intrinsic: {}", tcx.def_path_str(def)),
                        Some(block_index),
                        None,
                    ));
                }
                let target = ty::Instance::try_resolve(tcx, env, def, substitutions)
                    .ok()
                    .flatten()
                    .ok_or_else(|| {
                        Unsupported::new(
                            "instance",
                            format!("unresolved instance: {}", tcx.def_path_str(def)),
                            Some(block_index),
                            None,
                        )
                    })?;
                if !matches!(target.def, ty::InstanceKind::Item(d) if d == def) {
                    return Err(Unsupported::new(
                        "instance",
                        format!("non-item instance: {}", tcx.def_path_str(def)),
                        Some(block_index),
                        None,
                    ));
                }
                let call_args = args
                    .iter()
                    .map(|a| op(&a.node))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| {
                        Unsupported::new(
                            "call arguments",
                            "unsupported argument".into(),
                            Some(block_index),
                            None,
                        )
                    })?;
                let destination_ty = place_ty(body, *destination);
                let destination_shape = shape(tcx, destination_ty).ok_or_else(|| {
                    Unsupported::new(
                        "return destination",
                        format!("destination type {destination_ty}"),
                        Some(block_index),
                        None,
                    )
                })?;
                if contains_ref(&destination_shape) {
                    return Err(Unsupported::new(
                        "return destination",
                        "reference in return destination".into(),
                        Some(block_index),
                        None,
                    ));
                }
                let destination_value = place(tcx, body, *destination, true).ok_or_else(|| {
                    Unsupported::new(
                        "return destination",
                        "unsupported destination place".into(),
                        Some(block_index),
                        None,
                    )
                })?;
                if let Some(kind) = string_predicate_kind(tcx, def) {
                    if call_args.len() != 2 {
                        return Err(Unsupported::new(
                            "call",
                            "string predicate arity".into(),
                            Some(block_index),
                            None,
                        ));
                    }
                    json!([
                        "string",
                        kind,
                        bounded_string_shape(),
                        call_args,
                        destination_value,
                        next.as_u32()
                    ])
                } else {
                    json!([
                        "call",
                        format!("{:?}", tcx.def_path_hash(def)),
                        call_args,
                        destination_value,
                        next.as_u32()
                    ])
                }
            }
            TerminatorKind::Call { .. } => {
                return Err(Unsupported::new(
                    "call",
                    "call without a normal return target".into(),
                    Some(block_index),
                    None,
                ));
            }
            TerminatorKind::Drop { .. } => {
                return Err(Unsupported::new(
                    "side effect",
                    "drop".into(),
                    Some(block_index),
                    None,
                ));
            }
            TerminatorKind::Goto { target } => json!(["goto", target.as_u32()]),
            TerminatorKind::Return => json!(["return"]),
            TerminatorKind::Unreachable => json!(["unreachable"]),
            TerminatorKind::SwitchInt { discr, targets } => {
                let discriminant = op(discr).ok_or_else(|| {
                    Unsupported::new("switch", format!("{discr:?}"), Some(block_index), None)
                })?;
                let values = targets
                    .iter()
                    .map(|(v, b)| Some((u64::try_from(v).ok()?, b.as_u32())))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| {
                        Unsupported::new(
                            "switch",
                            "unsupported discriminant value".into(),
                            Some(block_index),
                            None,
                        )
                    })?;
                json!(["switch", discriminant, values, targets.otherwise().as_u32()])
            }
            TerminatorKind::Assert {
                cond,
                expected,
                target,
                ..
            } => {
                let condition = op(cond).ok_or_else(|| {
                    Unsupported::new("assert", format!("{cond:?}"), Some(block_index), None)
                })?;
                json!(["assert", condition, expected, target.as_u32()])
            }
            _ => {
                return Err(Unsupported::new(
                    "terminator",
                    format!("{terminator:?}"),
                    Some(block_index),
                    None,
                ));
            }
        };
        blocks.push(json!([stmts, term]));
    }
    Ok(json!({"inputs":inputs,"result":result,"blocks":blocks}))
}
