//! Binding and checked rules for standard exact number operations.

pub(crate) fn quotient_intrinsic(
    program: &simulator_parser::JavaProgram,
    class: &simulator_parser::JavaClass,
    target: &str,
) -> bool {
    target == "N.quotient" && crate::text_bindings::bound_receiver(program, class, "N")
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

/// A rounding strategy specified entirely by standard constants and source guards.
pub(crate) enum RoundMode<'a> {
    Fixed(normalizer_ir::source_literals::DecimalRounding),
    Conditional {
        condition: &'a simulator_parser::JavaExpr,
        when_true: Box<Self>,
        when_false: Box<Self>,
    },
}

impl<'a> RoundMode<'a> {
    pub(crate) fn parse(mode: &'a simulator_parser::JavaExpr) -> Option<Self> {
        use normalizer_ir::source_literals::DecimalRounding;
        use simulator_parser::JavaExpr as E;

        match mode {
            E::FieldAccess { target, field } if matches!(target.as_ref(), E::Ident(name) if name == "N") => {
                match field.as_str() {
                    "HALF_UP" => Some(Self::Fixed(DecimalRounding::HalfUp)),
                    "HALF_EVEN" => Some(Self::Fixed(DecimalRounding::HalfEven)),
                    _ => None,
                }
            }
            E::Ternary {
                cond,
                then_expr,
                else_expr,
            } => Some(Self::Conditional {
                condition: cond,
                when_true: Box::new(Self::parse(then_expr)?),
                when_false: Box::new(Self::parse(else_expr)?),
            }),
            _ => None,
        }
    }

    pub(crate) fn check_guards(
        &self,
        check: &mut impl FnMut(&simulator_parser::JavaExpr) -> Result<(), String>,
    ) -> Result<(), String> {
        match self {
            Self::Fixed(_) => Ok(()),
            Self::Conditional {
                condition,
                when_true,
                when_false,
            } => {
                check(condition)?;
                when_true.check_guards(check)?;
                when_false.check_guards(check)
            }
        }
    }
}
