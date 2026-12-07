//! Pure text content operations after native or standard source binding.

use crate::domains::primitive::registry::FuncSemantics;
use crate::{builder as b, BinOpKind, Expr, Lit, Primitive};

/// Compose acquired text values after the adapter's null handling.
/// Two choices with the same guards use the same arm on each path.
pub fn concat_acquired(left: Expr, right: Expr) -> Expr {
    fn empty(value: &Expr) -> bool {
        match value.as_lit() {
            Some(Lit::Str(text)) => text.is_empty(),
            Some(Lit::StrUnits(units)) => units.is_empty(),
            _ => false,
        }
    }
    if empty(&left) {
        return right;
    }
    if empty(&right) {
        return left;
    }
    if let Some(choice) = concat_literal_choice(&left, &right, true)
        .or_else(|| concat_literal_choice(&right, &left, false))
    {
        return choice;
    }
    if let (Some((left_arms, left_else)), Some((right_arms, right_else))) =
        (left.as_total_case_when(), right.as_total_case_when())
    {
        let paired = left_arms.iter().zip(right_arms);
        if ({
            normalizer_feedback::expect_condition(left_arms.len() == right_arms.len(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:31:12");
            true
        }) && ({
            normalizer_feedback::expect_condition(paired.clone().all(|(a, z)| a.0 == z.0), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:31:51");
            true
        }) {
            let arms = paired
                .map(|((guard, a), (_, z))| (guard.clone(), concat_acquired(a.clone(), z.clone())))
                .collect();
            return b::case_when(arms, concat_acquired(left_else.clone(), right_else.clone()));
        }
    }
    b::add(left, right)
}

fn concat_literal_choice(literal: &Expr, choice: &Expr, prepend: bool) -> Option<Expr> {
    let literal_text = |value: &Expr| value.as_lit().is_some_and(Lit::is_text);
    if !literal_text(literal) {
        return None;
    }
    let (arms, fallback) = choice.as_total_case_when()?;
    // Each concatenation can fold to a literal, so the guarded form
    // removes an operation without duplicating an acquired expression.
    if !literal_text(fallback) || arms.iter().any(|(_, value)| !literal_text(value)) {
        return None;
    }
    let join = |value: &Expr| {
        if prepend {
            b::add(literal.clone(), value.clone())
        } else {
            b::add(value.clone(), literal.clone())
        }
    };
    Some(b::case_when(
        arms.iter()
            .map(|(guard, value)| (guard.clone(), join(value)))
            .collect(),
        join(fallback),
    ))
}

static INTEGER_TEXT: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

/// Decimal text of an acquired integer. A symbolic conversion is internal
/// until it reduces to text expressions supported by the publication contract.
pub fn from_integer(value: Expr) -> Expr {
    if let Some((arms, fallback)) = value.as_total_case_when() {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:70:64", None, None)
    }
    let key = *INTEGER_TEXT.get_or_init(|| {
        crate::register_func(
            "normalized.text.integer_decimal",
            vec![Primitive::Number],
            Some(Primitive::String),
            FuncSemantics::pure_function().with_evaluator(|args| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:81:66", None, None) }),
        )
    });
    crate::normalize(b::call(key, vec![value]))
}

pub fn is_integer_text(value: &Expr) -> bool {
    value
        .as_call()
        .is_some_and(|(key, _)| INTEGER_TEXT.get() == Some(&key))
}

static DECIMAL_TEXT: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

/// Format the already acquired numeric arm, preserving its original guard.
pub fn from_decimal(value: Expr) -> Expr {
    if let Some((arms, fallback)) = value.as_total_case_when() {
        return b::case_when(
            arms.iter()
                .map(|(guard, arm)| (guard.clone(), from_decimal(arm.clone())))
                .collect(),
            from_decimal(fallback.clone()),
        );
    }
    let key = *DECIMAL_TEXT.get_or_init(|| {
        crate::register_func(
            "normalized.text.native_decimal",
            vec![Primitive::Composite],
            Some(Primitive::String),
            FuncSemantics::pure_function(),
        )
    });
    crate::normalize(b::call(key, vec![value]))
}

pub fn is_decimal_text(value: &Expr) -> bool {
    value
        .as_call()
        .is_some_and(|(key, _)| DECIMAL_TEXT.get() == Some(&key))
}

pub(crate) fn fold_decimal_text(key: crate::FuncKey, args: &[Expr]) -> Option<Expr> {
    if DECIMAL_TEXT.get() != Some(&key) {
        return None;
    }
    let [value] = args else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:127:29", None, None)
    };
    super::decimal::text_literal(value).map(b::lit_str)
}

/// A total choice among literal labels can be compared without inventing a
/// second decision. The acquired guards preserve source order and domain.
pub fn equal_literal_choice(left: &Expr, right: &Expr) -> Option<Expr> {
    let (choice, label) = if let Some(literal) = left.as_lit() {
        (right, literal)
    } else {
        (left, right.as_lit()?)
    };
    let (arms, fallback) = choice.as_total_case_when()?;
    let label = label.text_units()?;
    let equals = |value: &Expr| {
        let literal = value.as_lit()?;
        let equal = match literal {
            Lit::Null => false,
            text => text.text_units()? == label,
        };
        Some(b::lit_bool(equal))
    };
    let arms = arms
        .iter()
        .map(|(guard, value)| Some((guard.clone(), equals(value)?)))
        .collect::<Option<_>>()?;
    Some(b::case_when(arms, equals(fallback)?))
}

pub const TRIM_KEY: &str = "normalized.text.trim_utf16";
pub const DEFAULT_IF_BLANK_KEY: &str = "normalized.text.default_if_blank";
pub const UTF16_LENGTH_KEY: &str = "normalized.text.length_utf16";

static UTF16_LENGTH: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

/// Native length of acquired non-null text, including isolated code units.
pub fn utf16_length(value: Expr, path: &Expr) -> Expr {
    fn known_text(value: &Expr, path: &Expr) -> Option<Expr> {
        let (op, left, right) = path.as_binop()?;
        match op {
            BinOpKind::And => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:169:31", None, None),
            BinOpKind::Eq if left == value && ({ normalizer_feedback::expect_condition(right.as_lit().is_some_and(Lit::is_text), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:170:47"); true }) => {
                Some(right.clone())
            }
            BinOpKind::Eq if ({ normalizer_feedback::expect_condition(right == value, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:173:30"); true }) && ({ normalizer_feedback::expect_condition(left.as_lit().is_some_and(Lit::is_text), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:173:48"); true }) => {
                Some(left.clone())
            }
            _ => None,
        }
    }
    let key = *UTF16_LENGTH.get_or_init(|| {
        crate::register_func(
            UTF16_LENGTH_KEY,
            vec![Primitive::String],
            Some(Primitive::Number),
            FuncSemantics::pure_function().with_evaluator(|args| {
                let length = match args {
                    [Lit::Str(text)] => text.encode_utf16().count(),
                    [Lit::InternedText(units)] => units.len(),
                    [Lit::StrUnits(units)] => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:187:47", None, None),
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:188:26", None, None),
                };
                Some(Lit::Int(i64::try_from(length).ok()?))
            }),
        )
    });
    crate::normalize(b::call(
        key,
        vec![known_text(&value, path).unwrap_or(value)],
    ))
}

pub(crate) fn compare_length_with_zero(op: BinOpKind, left: &Expr, right: &Expr) -> Option<Expr> {
    if !matches!(op, BinOpKind::Eq | BinOpKind::Ne) {
        return None;
    }
    let is_zero = |value: &Expr| value.as_lit().and_then(Lit::as_integer) == Some(0.into());
    let length = if is_zero(right) {
        left
    } else if is_zero(left) {
        right
    } else {
        return None;
    };
    let (key, [text]) = length.as_call()? else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/text.rs:209:48", None, None)
    };
    (UTF16_LENGTH.get() == Some(&key)).then(|| b::binop_public(op, text.clone(), b::lit_str("")))
}

static DEFAULT_IF_BLANK: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

/// AI-02 / BF-05: a single operation over values already evaluated by the host.
pub fn default_if_blank(value: Expr, fallback: Expr) -> Expr {
    let key = *DEFAULT_IF_BLANK.get_or_init(|| {
        crate::register_func(
            DEFAULT_IF_BLANK_KEY,
            vec![Primitive::String, Primitive::String],
            Some(Primitive::String),
            FuncSemantics::pure_function(),
        )
    });
    crate::normalize(b::call(key, vec![value, fallback]))
}

pub(crate) fn fold_default_if_blank(key: crate::FuncKey, args: &[Expr]) -> Option<Expr> {
    if DEFAULT_IF_BLANK.get() != Some(&key) {
        return None;
    }
    let [value, fallback] = args else {
        normalizer_feedback::unreachable!(
            "defaultIfBlank intrinsic must have exactly two operands"
        );
    };
    if value == fallback {
        return Some(value.clone());
    }
    let blank = match value.as_lit()? {
        Lit::Null => true,
        literal => literal.text_units()?.into_iter().all(whitespace),
    };
    Some(if blank { fallback } else { value }.clone())
}

/// Remove an explicit null branch only if the same acquired value and the
/// standard operation already give exactly that result for null.
pub(crate) fn redundant_null_guard(expr: &Expr) -> Option<Expr> {
    use crate::{BinOpKind, UnaryOpKind};
    let ([(condition, then_value)], else_value) = expr.as_total_case_when()? else {
        return None;
    };
    let (guard, then_value, else_value) =
        if let Some((UnaryOpKind::Not, guard)) = condition.as_unary_op() {
            (guard, else_value, then_value)
        } else {
            (condition, then_value, else_value)
        };
    let (op, left, right) = guard.as_binop()?;
    let (on_null, otherwise) = match op {
        BinOpKind::Eq => (then_value, else_value),
        BinOpKind::Ne => (else_value, then_value),
        _ => return None,
    };
    let subject = if left.is_null() {
        right
    } else if right.is_null() {
        left
    } else {
        return None;
    };
    // Both arms leave the same already-acquired nullable input unchanged.
    if on_null.is_null()
        && otherwise == subject
        && matches!(subject.as_sym_var(),
        Some(crate::SymVarOrigin::Parameter { primitive_type, .. }) if ({ normalizer_feedback::expect_condition(primitive_type == "text?", true, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/domains/text.rs:266:72"); true }))
    {
        return Some(subject.clone());
    }
    let (key, args) = otherwise.as_call()?;
    match args {
        [value] if TRIM.get() == Some(&key) && value == subject && on_null.is_null() => {
            Some(otherwise.clone())
        }
        [value, fallback]
            if DEFAULT_IF_BLANK.get() == Some(&key) && value == subject && fallback == on_null =>
        {
            Some(otherwise.clone())
        }
        _ => None,
    }
}

static TRIM: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

pub fn trim(value: Expr) -> Expr {
    let key = *TRIM.get_or_init(|| {
        crate::register_func(
            TRIM_KEY,
            vec![Primitive::String],
            Some(Primitive::String),
            FuncSemantics::pure_function()
                .with_null_behavior(vec![0], Lit::Null)
                .with_evaluator(|args| {
                    let [text] = args else {
                        normalizer_feedback::unreachable!(
                            "registered text trim always has one operand"
                        );
                    };
                    let units = text.text_units()?;
                    let first = units.iter().position(|&unit| unit > 0x20);
                    let last = units.iter().rposition(|&unit| unit > 0x20);
                    Some(Lit::from_text_units(
                        first
                            .zip(last)
                            .map_or_else(Vec::new, |(first, last)| units[first..=last].to_vec()),
                    ))
                }),
        )
    });
    crate::normalize(b::call(key, vec![value]))
}

/// The standard trim operation preserves null and never turns text into null.
pub fn trim_input(value: &Expr) -> Option<&Expr> {
    let (key, [input]) = value.as_call()? else {
        return None;
    };
    (TRIM.get() == Some(&key)).then_some(input)
}

/// A nested use of the same typed trim is already a complete trim.
pub(crate) fn repeat_trim(key: crate::FuncKey, args: &[Expr]) -> Option<Expr> {
    if TRIM.get() != Some(&key) {
        return None;
    }
    let value = args.first()?;
    trim_input(value).is_some().then(|| value.clone())
}

/// Character.isWhitespace(char), Java 17: Unicode spaces excluding NBSPs,
/// together with Java's ASCII whitespace/control ranges. Surrogates are not spaces.
pub fn whitespace(unit: u16) -> bool {
    matches!(unit, 0x0009..=0x000d | 0x001c..=0x0020 | 0x1680 |
        0x2000..=0x2006 | 0x2008..=0x200a | 0x2028..=0x2029 | 0x205f | 0x3000)
}
