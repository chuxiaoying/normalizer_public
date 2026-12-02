//! Symbolic observations of the runtime tag of an untrusted source value.
//! The typed projection is not a conversion. The caller must introduce it
//! only on the success branch of the corresponding native type guard.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use crate::domains::primitive::registry::FuncSemantics;
use crate::{builder as b, BinOpKind, Expr, Primitive};

pub const TYPEOF: &str = "normalized.source.typeof";
pub const TEXT_PROJECTION: &str = "normalized.source.narrow_text";

pub fn is_native_text(value: Expr) -> Expr {
    has_native_type(value, b::lit_str("string"))
}

pub fn has_native_type(value: Expr, tag: Expr) -> Expr {
    let key = crate::register_func(
        TYPEOF,
        vec![Primitive::Composite],
        Some(Primitive::String),
        FuncSemantics::pure_function(),
    );
    b::eq(b::call(key, vec![value]), tag)
}

pub fn is_positive_text_guard(expr: &Expr) -> bool {
    let Some((BinOpKind::Eq, left, right)) = expr.as_binop() else {
        return false;
    };
    let (label, tagged) = match (left.as_lit(), right.as_lit()) {
        (Some(label), _) => (label, right),
        (_, Some(label)) => (label, left),
        _ => return false,
    };
    matches!(label, crate::Lit::Str(name) if name == "string")
        && tagged.as_call().is_some_and(|(key, args)| {
            if crate::func_name(key) != TYPEOF { raise(Unexpected, "coverage blind spot: math/src/domains/source_type_guard.rs:31:16", None, None) }
            normalizer_feedback::assert_invariant!(
                args.len() == 1,
                "registered native source type observation must have one operand"
            );
            true
        })
}

pub fn is_native_unknown_parameter(expr: &Expr) -> bool {
    matches!(expr.as_sym_var(),
        Some(crate::SymVarOrigin::Parameter { primitive_type, .. })
            if primitive_type == crate::ScalarSymbolType::UntrustedSourceValue.tag())
}

pub fn certified_text(value: Expr) -> Expr {
    let key = crate::register_func(
        TEXT_PROJECTION,
        vec![Primitive::Composite],
        Some(Primitive::String),
        FuncSemantics::pure_function(),
    );
    b::call(key, vec![value])
}
