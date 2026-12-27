use rustc_middle::{
    mir::{
        AggregateKind, BinOp, Body, CastKind, Operand, Place, ProjectionElem, Rvalue,
        StatementKind, TerminatorKind, UnOp,
    },
    ty::{self, Ty, TyCtxt, UintTy},
};
use serde_json::{Value, json};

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
    Some(
        json!({"enum":format!("{}::{}",tcx.crate_name(adt.did().krate),tcx.def_path_str(adt.did())),
                "variants":variants, "ref":false}),
    )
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
        ty::Adt(..) => enum_shape(tcx, ty),
        ty::Ref(_, inner, ty::Mutability::Not) => {
            let mut value = enum_shape(tcx, inner)?;
            value["ref"] = json!(true);
            Some(value)
        }
        _ => None,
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
                enum_shape(tcx, inner)?;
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
            AggregateKind::Adt(def, variant, generic, _, _)
                if args.is_empty() && generic.is_empty() =>
            {
                let adt = tcx.adt_def(*def);
                if !adt.is_enum() || adt.has_dtor(tcx) {
                    return None;
                }
                let val = adt
                    .discriminant_for_variant(tcx, *variant)
                    .to_string()
                    .parse::<u64>()
                    .ok()?;
                Some(json!(["const", val]))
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
) -> Option<Value> {
    let inputs = body
        .args_iter()
        .map(|a| shape(tcx, body.local_decls[a].ty))
        .collect::<Option<Vec<_>>>()?;
    let result = shape(tcx, body.return_ty())?;
    fn contains_ref(shape: &Value) -> bool {
        match shape {
            Value::Array(fields) => fields.iter().any(contains_ref),
            Value::Object(_) => shape["ref"] == true,
            _ => false,
        }
    }
    if contains_ref(&result) {
        return None;
    }
    let op = |o: &Operand<'tcx>| operand(tcx, env, body, o);
    let mut blocks = vec![];
    for bb in body.basic_blocks.iter() {
        let mut stmts = vec![];
        for stmt in &bb.statements {
            match &stmt.kind {
                StatementKind::Assign(pair) => {
                    let (p, r) = &**pair;
                    shape(tcx, place_ty(body, *p))?;
                    stmts.push(json!([
                        place(tcx, body, *p, true)?,
                        rvalue(tcx, env, body, r)?
                    ]));
                }
                StatementKind::StorageLive(_)
                | StatementKind::StorageDead(_)
                | StatementKind::Nop => (),
                _ => return None,
            }
        }
        let term = match &bb.terminator().kind {
            TerminatorKind::Call {
                func,
                args,
                destination,
                target: Some(next),
                ..
            } => {
                let ty::FnDef(def, generics) = *func.ty(&body.local_decls, tcx).kind() else {
                    return None;
                };
                if !tcx.is_mir_available(def)
                    || !generics.skip_binder().is_empty()
                    || tcx.intrinsic(def).is_some()
                {
                    return None;
                }
                let target =
                    ty::Instance::try_resolve(tcx, env, def, generics.skip_binder()).ok()??;
                if !matches!(target.def,ty::InstanceKind::Item(d) if d==def) {
                    return None;
                }
                json!([
                    "call",
                    format!("{:?}", tcx.def_path_hash(def)),
                    args.iter()
                        .map(|a| op(&a.node))
                        .collect::<Option<Vec<_>>>()?,
                    place(tcx, body, *destination, true)?,
                    next.as_u32()
                ])
            }
            TerminatorKind::Goto { target } => json!(["goto", target.as_u32()]),
            TerminatorKind::Return => json!(["return"]),
            TerminatorKind::Unreachable => json!(["unreachable"]),
            TerminatorKind::SwitchInt { discr, targets } => json!([
                "switch",
                op(discr)?,
                targets
                    .iter()
                    .map(|(v, b)| Some((u64::try_from(v).ok()?, b.as_u32())))
                    .collect::<Option<Vec<_>>>()?,
                targets.otherwise().as_u32()
            ]),
            TerminatorKind::Assert {
                cond,
                expected,
                target,
                ..
            } => json!(["assert", op(cond)?, expected, target.as_u32()]),
            _ => return None,
        };
        blocks.push(json!([stmts, term]));
    }
    Some(json!({"inputs":inputs,"result":result,"blocks":blocks}))
}
