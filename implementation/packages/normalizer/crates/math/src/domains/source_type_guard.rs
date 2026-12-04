//! Symbolic observations of the runtime tag of an untrusted source value.
//! The typed projection is not a conversion. The caller must introduce it
//! only on the success branch of the corresponding native type guard.
use crate::domains::primitive::registry::FuncSemantics;
use crate::{builder as b, BinOpKind, Expr, Primitive};
use normalizer_feedback::{raise, PanicKind::Unexpected};

pub const TYPEOF: &str = "normalized.source.typeof";
pub const TEXT_PROJECTION: &str = "normalized.source.narrow_text";
const WIDENED_TEXT: &str = "normalized.source.widened_text";
const BOXED_PRIMITIVE: &str = "normalized.source.boxed_primitive";

/// The payload preserves text observations while the reference's identity
/// remains unspecified. A reference comparison must not compare payloads.
pub fn widened_text(content: Expr) -> Expr {
    let key = crate::register_func(
        WIDENED_TEXT,
        vec![Primitive::String],
        Some(Primitive::Composite),
        FuncSemantics::pure_function(),
    );
    b::call(key, vec![content])
}

pub fn widened_text_content(value: &Expr) -> Option<&Expr> {
    marked_content(value, WIDENED_TEXT)
}

/// The wrapper proves a non-null reference, while the payload records the
/// primitive result. Equal payloads cannot establish a Java box's identity.
pub fn box_primitive(value: Expr, domain: Primitive) -> Expr {
    let key = crate::register_func(
        BOXED_PRIMITIVE,
        vec![domain],
        Some(Primitive::Composite),
        FuncSemantics::pure_function(),
    );
    b::call(key, vec![value])
}

pub fn boxed_primitive_content(value: &Expr) -> Option<&Expr> {
    marked_content(value, BOXED_PRIMITIVE)
}

pub fn boxed_primitive_parts(value: &Expr) -> Option<(Primitive, &Expr)> {
    let (key, args) = value.as_call()?;
    let (name, domains, _) = crate::domains::primitive::registry::func_signature(key);
    if name != BOXED_PRIMITIVE {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/source_type_guard.rs:48:32", None, None)
    }
    let ([domain], [content]) = (domains.as_slice(), args) else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/source_type_guard.rs:51:65", None, None)
    };
    Some((*domain, content))
}

fn marked_content<'a>(value: &'a Expr, marker: &str) -> Option<&'a Expr> {
    let (key, args) = value.as_call()?;
    let [content] = args else {
        return None;
    };
    (crate::func_name(key) == marker).then_some(content)
}

/// A known text symbol excludes null by its acquisition contract.
pub fn is_nonnull_text_symbol(value: &Expr) -> bool {
    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/source_type_guard.rs:66:53", None, None)
}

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
            if crate::func_name(key) != TYPEOF {
                raise(
                    Unexpected,
                    "coverage blind spot: math/src/domains/source_type_guard.rs:31:16",
                    None,
                    None,
                )
            }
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
