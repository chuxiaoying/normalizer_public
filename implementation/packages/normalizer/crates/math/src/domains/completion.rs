//! Closed disjoint completion values: Return(value) | Throw(class, payload).
//!
//! A boundary's declared variants are exhaustive and mutually exclusive.
//! is_throw is total. value/payload are partial projections, defined only in
//! the corresponding variant; callers must retain the appropriate domain.
use crate::{builder as b, Expr, FuncSemantics, Primitive};
use normalizer_feedback::{raise, PanicKind::Unexpected};

pub fn output_name(name: &str) -> &str {
    match name.split_once('@') {
        Some((
            base,
            "number" | "decimal" | "date" | "boolean" | "string" | "identity" | "composite",
        )) if base == "completion.value" => base,
        _ => name,
    }
}
/// The class-bearing completion operations share the same checked operand shape.
pub fn class_observation<'a>(
    registered_name: &str,
    args: &'a [Expr],
) -> Option<(&'static str, &'a Expr, &'a str)> {
    let operation = match output_name(registered_name) {
        "completion.is_throw" => "completion.is_throw",
        "completion.is_return" => "completion.is_return",
        _ => return None,
    };
    let [receipt, class] = args else {
        raise(Unexpected, "unobserved path R158", None, None)
    };
    let crate::Lit::Str(class) = class.as_lit()? else {
        raise(
            Unexpected,
            "coverage blind spot: math/src/domains/completion.rs:31:9",
            None,
            None,
        )
    };
    Some((operation, receipt, class))
}

fn typed_throw_tag(test: &Expr) -> Option<(&Expr, u64, &str)> {
    let (key, args) = test.as_call()?;
    let (operation, receipt, class) = class_observation(&crate::func_name(key), args)?;
    let crate::SymVarOrigin::External {
        binding_id,
        primitive_type,
        ..
    } = receipt.as_sym_var()?
    else {
        raise(
            Unexpected,
            "coverage blind spot: math/src/domains/completion.rs:40:9",
            None,
            None,
        )
    };
    if {
        let condition = operation != "completion.is_throw";
        if !condition {
            normalizer_feedback::expect_condition(
                (primitive_type != "normalized.completion"),
                false,
                "unobserved condition R159",
            );
        }
        condition
    } {
        return None;
    }
    Some((receipt, *binding_id, class))
}

/// A positive throw test on a typed completion, not on the port, its
/// payload or a general Boolean value.
pub fn throw_tag(test: &Expr) -> Option<(&Expr, &str)> {
    let (receipt, _, class) = typed_throw_tag(test)?;
    Some((receipt, class))
}

/// The binding ID of the typed completion observed by a positive throw test.
pub fn throw_tag_binding(test: &Expr) -> Option<u64> {
    typed_throw_tag(test).map(|(_, binding_id, _)| binding_id)
}

/// Different class tags of one acquired completion cannot both match. A
/// separate receipt is a separate event, even for the same port and args.
pub(crate) fn different_throw_tags(left: &Expr, right: &Expr) -> bool {
    let (Some((left_receipt, left_class)), Some((right_receipt, right_class))) =
        (throw_tag(left), throw_tag(right))
    else {
        return false;
    };
    left_receipt == right_receipt && left_class != right_class
}

/// On a terminal guard, keep a later receipt's test under the tag that
/// guards its occurrence. A different tag of that same earlier receipt can
/// be checked in the fallback without inspecting the later receipt.
pub(crate) fn factor_terminal_tag_guard(value: &Expr) -> Option<Expr> {
    use crate::BinOpKind::{And, Or};
    let (Or, left, right) = value.as_binop()? else {
        return None;
    };
    for (earlier, guarded) in [(left, right), (right, left)] {
        let Some((And, a, z)) = guarded.as_binop() else {
            continue;
        };
        for (tag, rest) in [(a, z), (z, a)] {
            if different_throw_tags(earlier, tag) {
                return Some(b::case_when(
                    vec![(tag.clone(), rest.clone())],
                    earlier.clone(),
                ));
            }
        }
    }
    None
}

fn typed(name: &str, args: Vec<Expr>, params: Vec<Primitive>, result: Primitive) -> Expr {
    let key = crate::register_func(
        &format!("{name}@{}", result.algebra_name()),
        params,
        Some(result),
        FuncSemantics::pure_function(),
    );
    crate::normalize(b::call(key, args))
}
pub fn is_throw(value: Expr, class: &str) -> Expr {
    let key = crate::register_func(
        "completion.is_throw",
        vec![Primitive::Composite, Primitive::String],
        Some(Primitive::Boolean),
        FuncSemantics::pure_function(),
    );
    crate::normalize(b::call(key, vec![value, b::lit_str(class)]))
}
pub(crate) struct FailurePartition<'a> {
    pub(crate) receipt: &'a Expr,
    pub(crate) binding_id: u64,
    pub(crate) classes: Vec<&'a str>,
}

/// All positive thrown-class terms in a guard must belong to one receipt.
pub(crate) fn failure_partition(test: &Expr) -> Option<FailurePartition<'_>> {
    fn visit<'a>(
        test: &'a Expr,
        receipt: &mut Option<(&'a Expr, u64)>,
        classes: &mut Vec<&'a str>,
    ) -> Option<()> {
        if let Some((crate::BinOpKind::Or, left, right)) = test.as_binop() {
            visit(left, receipt, classes)?;
            return visit(right, receipt, classes);
        }
        let (value, binding_id, class) = typed_throw_tag(test)?;
        if receipt.is_some_and(|(earlier, _)| earlier != value) {
            return None;
        }
        *receipt = Some((value, binding_id));
        classes.push(class);
        Some(())
    }
    let mut receipt = None;
    let mut classes = Vec::new();
    visit(test, &mut receipt, &mut classes)?;
    classes.sort_unstable();
    classes.dedup();
    let (receipt, binding_id) = receipt?;
    Some(FailurePartition {
        receipt,
        binding_id,
        classes,
    })
}

/// Caller must establish issuance in the evaluation domain and provide the
/// whole declared failure partition of this exact typed receipt.
pub fn closed_return(receipt: Expr, classes: &[&str]) -> Expr {
    if let [class] = classes {
        return singleton_return(receipt, class);
    }
    let key = crate::register_func(
        "completion.is_return",
        vec![Primitive::Composite, Primitive::Composite],
        Some(Primitive::Boolean),
        FuncSemantics::pure_function(),
    );
    b::call(
        key,
        vec![
            receipt,
            b::array_lit(classes.iter().map(|class| b::lit_str(*class)).collect()),
        ],
    )
}

pub fn multi_failure_return<'a>(name: &str, args: &'a [Expr]) -> Option<(&'a Expr, Vec<&'a str>)> {
    if name != "completion.is_return" {
        return None;
    }
    let [receipt, classes] = args else {
        raise(Unexpected, "unobserved path R161", None, None)
    };
    let classes = classes
        .as_array_lit()?
        .iter()
        .map(|class| match class.as_lit()? {
            crate::Lit::Str(name) => Some(name.as_str()),
            _ => raise(
                Unexpected,
                "coverage blind spot: math/src/domains/completion.rs:190:1",
                None,
                None,
            ),
        })
        .collect::<Option<Vec<_>>>()?;
    Some((receipt, classes))
}

/// Caller must have proved a total acquired completion with exactly this
/// one failure class. The second slot carries that declaration, not a value read.
pub(crate) fn singleton_return(receipt: Expr, exception: &str) -> Expr {
    let key = crate::register_func(
        "completion.is_return",
        vec![Primitive::Composite, Primitive::String],
        Some(Primitive::Boolean),
        FuncSemantics::pure_function(),
    );
    b::call(key, vec![receipt, b::lit_str(exception)])
}

fn singleton_return_tag(test: &Expr) -> Option<(&Expr, &str)> {
    let (key, args) = test.as_call()?;
    let (operation, receipt, class) = class_observation(&crate::func_name(key), args)?;
    (operation == "completion.is_return").then_some((receipt, class))
}

pub(crate) fn single_failure_complement(a: &Expr, b: &Expr) -> bool {
    [(a, b), (b, a)].into_iter().any(|(success, failure)| {
        singleton_return_tag(success)
            .zip(throw_tag(failure))
            .is_some_and(|(a, b)| a == b)
    })
}

// A one-arm CASE with a false default can be true only when both its guard
// and selected result are true. Each collected fact was read on that path.
pub(crate) fn requires_disjoint_outcomes(value: &Expr) -> bool {
    let mut pending = vec![value];
    let mut outcomes = std::collections::HashMap::new();
    let mut exact_tests = std::collections::HashMap::new();
    while let Some(test) = pending.pop() {
        if let Some((crate::BinOpKind::And, left, right)) = test.as_binop() {
            pending.extend([left, right]);
            continue;
        }
        if let Some(([(guard, selected)], fallback)) = test.as_total_case_when() {
            if fallback.as_bool() == Some(false) {
                pending.extend([guard, selected]);
                continue;
            }
        }
        let (atom, positive) = match test.as_not() {
            Some(atom) => (atom, false),
            None => (test, true),
        };
        let observed = throw_tag(atom)
            .map(|(receipt, class)| (receipt, Some(class)))
            .or_else(|| {
                let (key, args) = atom.as_call()?;
                let receipt = singleton_return_tag(atom)
                    .map(|(receipt, _)| receipt)
                    .or_else(|| {
                        multi_failure_return(&crate::func_name(key), args)
                            .map(|(receipt, _)| receipt)
                    })?;
                Some((receipt, None))
            });
        let Some((receipt, outcome)) = observed else {
            continue;
        };
        if !matches!(receipt.as_sym_var(), Some(crate::SymVarOrigin::External {
            primitive_type, path, ..
        }) if ({ normalizer_feedback::expect_condition(primitive_type == "normalized.completion", true, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/domains/completion.rs:267:15"); true }) && ({ normalizer_feedback::expect_condition(path.is_empty(), true, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/domains/completion.rs:267:60"); true }))
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/completion.rs:267:77", None, None)
        }
        if exact_tests
            .insert(atom, positive)
            .is_some_and(|truth| truth != positive)
            || (positive
                && ({
                    normalizer_feedback::expect_condition(outcomes.insert(receipt, outcome).is_some_and(|other| other != outcome), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/completion.rs:273:29");
                    false
                }))
        {
            return true;
        }
    }
    false
}

pub(crate) fn failure_domain_of_typed_return(expr: &Expr) -> Option<Expr> {
    if let Some((receipt, class)) = singleton_return_tag(expr) {
        return Some(is_throw(receipt.clone(), class));
    }
    let (key, args) = expr.as_call()?;
    let (receipt, classes) = multi_failure_return(&crate::func_name(key), args)?;
    Some(
        classes
            .into_iter()
            .fold(b::lit_bool(false), |guard, class| {
                b::or(guard, is_throw(receipt.clone(), class))
            }),
    )
}

pub fn value(completion: Expr, ty: Primitive) -> Expr {
    typed(
        "completion.value",
        vec![completion],
        vec![Primitive::Composite],
        ty,
    )
}

// A tagged receipt preserves the precise numeric domain of its declared
// value, without converting a conditional read into a total observation.
static DECIMAL_VALUE: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

pub fn decimal_value(completion: Expr) -> Expr {
    let key = *DECIMAL_VALUE.get_or_init(|| {
        crate::register_func(
            "completion.value@decimal",
            vec![Primitive::Composite],
            Some(Primitive::Composite),
            FuncSemantics::pure_function(),
        )
    });
    b::call(key, vec![completion])
}

pub(crate) fn is_decimal_value(value: &Expr) -> bool {
    value
        .as_call()
        .is_some_and(|(key, _)| DECIMAL_VALUE.get() == Some(&key))
}

/// The successful integer projection has exact numeric order only where it
/// is defined. This predicate does not discharge its receipt guard.
pub(crate) fn is_integer_value(value: &Expr) -> bool {
    value
        .as_call()
        .is_some_and(|(key, _)| crate::func_name(key) == "completion.value@number")
}

// This is one exception payload with two ordered slots, not an allocation
// of a new cause value. Both arguments are the original acquired values.
static ERROR_PAYLOAD: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

pub fn error_payload(message: Expr, cause: Expr) -> Expr {
    let operation = *ERROR_PAYLOAD.get_or_init(|| {
        crate::register_func(
            "completion.error_payload",
            vec![Primitive::String, Primitive::Composite],
            Some(Primitive::Composite),
            FuncSemantics::pure_function(),
        )
    });
    b::call(operation, vec![message, cause])
}

pub fn error_payload_parts(value: &Expr) -> Option<(&Expr, &Expr)> {
    let (key, args) = value.as_call()?;
    if ERROR_PAYLOAD.get() != Some(&key) {
        return None;
    }
    let [message, cause] = args else {
        normalizer_feedback::unreachable!("error payload has message and cause");
    };
    Some((message, cause))
}
