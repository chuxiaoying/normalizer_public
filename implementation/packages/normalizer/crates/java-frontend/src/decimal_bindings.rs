//! Binding and checked rules for standard exact decimal operations.
pub(crate) fn native_operator(
    op: simulator_parser::JavaBinOp,
) -> Option<normalizer_ir::carrier::ExactDecimalOperator> {
    use normalizer_ir::carrier::ExactDecimalOperator as O;
    use simulator_parser::JavaBinOp as B;
    Some(match op {
        B::Add => O::Add,
        B::Sub => O::Sub,
        B::Mul => O::Mul,
        B::Eq => O::Eq,
        B::Ne => O::Ne,
        B::Lt => O::Lt,
        B::Le => O::Le,
        B::Gt => O::Gt,
        B::Ge => O::Ge,
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub(crate) enum DecimalIntrinsic {
    Multiply,
    Round,
}

pub(crate) fn decimal_intrinsic(
    program: &simulator_parser::JavaProgram,
    class: &simulator_parser::JavaClass,
    target: &str,
) -> Option<DecimalIntrinsic> {
    if !crate::text_bindings::bound_receiver(program, class, "N") {
        return None;
    }
    match target {
        "N.multiply" => Some(DecimalIntrinsic::Multiply),
        "N.round" => Some(DecimalIntrinsic::Round),
        _ => None,
    }
}

pub(crate) fn round_mode(
    mode: &simulator_parser::JavaExpr,
) -> Option<normalizer_ir::source_literals::DecimalRounding> {
    use normalizer_ir::source_literals::DecimalRounding as Mode;
    use simulator_parser::JavaExpr as E;
    let E::FieldAccess { target, field } = mode else {
        return None;
    };
    if !matches!(target.as_ref(), E::Ident(name) if name == "N") {
        return None;
    }
    match field.as_str() {
        "HALF_UP" => Some(Mode::HalfUp),
        "HALF_EVEN" => Some(Mode::HalfEven),
        _ => None,
    }
}
