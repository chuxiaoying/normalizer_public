//! Opaque immutable inputs and their typed projections.
//! The caller must supply a checked structural type.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use super::primitive::registry::FuncSemantics;
use crate::{builder as b, BinOpKind, Expr, Primitive, SymVarOrigin, UnaryOpKind};
use normalizer_feedback::Invariant as _;

pub fn output_name(name: &str) -> &str {
    match name {
        "value.field@number"
        | "value.field@boolean"
        | "value.field@string"
        | "value.field@composite"
        | "value.field@decimal"
        | "value.field@identity" => "value.field",
        _ => name,
    }
}
fn field_intrinsics(
) -> &'static std::sync::RwLock<std::collections::HashMap<crate::FuncKey, Primitive>> {
    static KEYS: std::sync::OnceLock<
        std::sync::RwLock<std::collections::HashMap<crate::FuncKey, Primitive>>,
    > = std::sync::OnceLock::new();
    KEYS.get_or_init(Default::default)
}
/// Evidence of a complete immutable field intrinsic actually registered by
/// this factory. A matching function name or pure return type is insufficient.
pub fn field_intrinsic_result(key: crate::FuncKey) -> Option<Primitive> {
    field_intrinsics()
        .read()
        .unwrap_invariant()
        .get(&key)
        .copied()
}

/// Read a checked field projection without assuming the shape of a generic Call.
pub fn field_projection(expr: &Expr) -> Option<(&Expr, &str, Primitive)> {
    let (key, args) = expr.as_call()?;
    let result = field_intrinsic_result(key)?;
    let [record, field] = args else {
        normalizer_feedback::unreachable!("a registered field intrinsic has exactly two arguments");
    };
    let crate::Lit::Str(name) = field.as_lit()? else {
        normalizer_feedback::unreachable!("a registered field intrinsic has a literal field name");
    };
    Some((record, name.as_str(), result))
}

fn field_key(registered: &str, result: Primitive) -> crate::FuncKey {
    let key = crate::register_func(
        registered,
        vec![Primitive::Composite, Primitive::String],
        Some(result),
        FuncSemantics::pure_function(),
    );
    field_intrinsics()
        .write()
        .unwrap_invariant()
        .insert(key, result);
    key
}

pub fn field(record: Expr, name: &str, result: Primitive) -> Expr {
    let key = field_key(&format!("value.field@{}", result.algebra_name()), result);
    crate::normalize(b::call(key, vec![record, b::lit_str(name)]))
}

// Decimal is a scalar business number, but keeps its own evidence. Using
// the integer projection key here would let integer-only proofs consume it.
static DECIMAL_FIELD: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

pub fn decimal_field(record: Expr, name: &str) -> Expr {
    let key = *DECIMAL_FIELD.get_or_init(|| field_key("value.field@decimal", Primitive::Composite));
    crate::normalize(b::call(key, vec![record, b::lit_str(name)]))
}

pub(crate) fn is_decimal_field(value: &Expr) -> bool {
    value
        .as_call()
        .is_some_and(|(key, _)| DECIMAL_FIELD.get() == Some(&key))
}

static VALUE_INPUT: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

pub fn input(name: &str) -> Expr {
    let key = *VALUE_INPUT.get_or_init(|| {
        crate::register_func(
            "value.input",
            vec![Primitive::String],
            Some(Primitive::Composite),
            FuncSemantics::pure_function(),
        )
    });
    crate::normalize(b::call(key, vec![b::lit_str(name)]))
}
// Provenance is kept at the intrinsic, separate from opaque function names.
static VECTOR_LENGTH: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

/// Project the length of an already acquired vector with known literal shapes.
pub fn literal_vector_length(value: &Expr) -> Option<Expr> {
    if let Some(items) = value.as_array_lit() {
        return Some(b::lit_integer(items.len()));
    }
    let (arms, fallback) = value.as_total_case_when()?;
    let lengths = arms
        .iter()
        .map(|(guard, vector)| Some((guard.clone(), literal_vector_length(vector)?)))
        .collect::<Option<Vec<_>>>()?;
    Some(b::case_when(lengths, literal_vector_length(fallback)?))
}

pub fn certified_vector_length(input: Expr) -> Expr {
    let key = *VECTOR_LENGTH.get_or_init(|| {
        crate::register_func(
            "value.vector_length",
            vec![Primitive::Composite],
            Some(Primitive::Number),
            FuncSemantics::pure_function(),
        )
    });
    b::call(key, vec![input])
}

pub fn vector_length_input(expr: &Expr) -> Option<&Expr> {
    let (key, args) = expr.as_call()?;
    let [input] = args else {
        return None;
    };
    (VECTOR_LENGTH.get() == Some(&key)).then_some(input)
}
pub fn input_name(expr: &Expr) -> Option<&str> {
    let (key, args) = expr.as_call()?;
    if VALUE_INPUT.get() != Some(&key) {
        return None;
    }
    let [name] = args else {
        normalizer_feedback::unreachable!("value.input is constructed with one name")
    };
    let Some(crate::Lit::Str(name)) = name.as_lit() else {
        normalizer_feedback::unreachable!("value.input is constructed with a string literal")
    };
    Some(name)
}

pub(crate) fn fold_vector_length_predicate(expr: &Expr) -> Option<Expr> {
    use crate::BinOpKind::*;
    let (op, left, right) = expr.as_binop()?;
    let (op, subject, point) = if vector_length_input(left).is_some() {
        (op, left, right)
    } else if vector_length_input(right).is_some() {
        (op.swapped_comparison()?, right, left)
    } else {
        return None;
    };
    // Work in inclusive upper bounds internally, then emit the strict
    // CF-07 representative. A verified Vector length is a natural number
    // even if its elements or the comparison literal can be fractional.
    let (op, n) = if let Some(n) = point.as_lit().and_then(crate::Lit::as_integer) {
        match op {
            Ge => (Gt, n - 1),
            Lt => (Le, n - 1),
            _ => (op, n),
        }
    } else {
        let floor = super::decimal::fractional_floor(point)?;
        match op {
            Lt | Le => (Le, floor),
            Gt | Ge => (Gt, floor),
            Eq | Ne => return Some(b::lit_bool(op == Ne)),
            _ => return None,
        }
    };
    let zero: crate::Integer = 0.into();
    let canonical = match op {
        Gt if n < zero => b::lit_bool(true),
        Le | Eq if n < zero => b::lit_bool(false),
        Ne if n < zero => b::lit_bool(true),
        Ne if n == zero => b::gt(subject.clone(), b::lit_int(0)),
        Le if n == zero => b::eq(subject.clone(), b::lit_int(0)),
        Gt => b::gt(subject.clone(), b::lit_integer(n)),
        Le => b::lt(subject.clone(), b::lit_integer(n + 1)),
        _ => return None,
    };
    (canonical != *expr).then_some(canonical)
}

// Only acquired, total values are eligible for changing a Vector's CASE
// geometry. A numeric type alone does not make an E/T, call, or heap
// observation total. This deliberately small proof covers literal and input
// expressions without assigning new meaning to field or receipt reads.
fn total_number(expr: &Expr) -> bool {
    if expr.as_lit().and_then(crate::Lit::as_integer).is_some()
        || matches!(
            super::decimal::view(expr),
            Some(super::decimal::View::Literal(..))
        )
    {
        return true;
    }
    if let Some(SymVarOrigin::Parameter {
        name,
        primitive_type,
    }) = expr.as_sym_var()
    {
        return matches!(
            primitive_type.as_str(),
            "integer" | super::decimal::VALUE_TAG
        ) && direct_parameter(name);
    }
    if let Some((BinOpKind::Add | BinOpKind::Sub | BinOpKind::Mul, left, right)) = expr.as_binop() {
        return total_number(left) && total_number(right);
    }
    expr.as_total_case_when().is_some_and(|(arms, fallback)| {
        total_number(fallback)
            && arms
                .iter()
                .all(|(guard, value)| total_guard(guard) && total_number(value))
    })
}

// The host also uses Parameter storage for synthetic observations and field
// paths. Do not mistake those private names for acquired input declarations.
fn direct_parameter(name: &str) -> bool {
    !name.starts_with('$') && !name.contains(['.', '[', ']'])
}

fn total_guard(expr: &Expr) -> bool {
    if expr.as_bool().is_some() { raise(Unexpected, "coverage blind spot: math/src/domains/composite.rs:214:8", None, None) }
    if let Some(SymVarOrigin::Parameter {
        name,
        primitive_type,
    }) = expr.as_sym_var()
    {
        return { normalizer_feedback::expect_condition((primitive_type == "boolean"), true, "unobserved condition R162"); direct_parameter(name) };
    }
    if let Some((UnaryOpKind::Not, operand)) = expr.as_unary_op() {
        return total_guard(operand);
    }
    match expr.as_binop() {
        Some((BinOpKind::And | BinOpKind::Or, left, right)) => {
            total_guard(left) && total_guard(right)
        }
        Some((op, left, right)) => { normalizer_feedback::expect_condition((op.swapped_comparison().is_some()), true, "unobserved condition R164"); {
            total_number(left) && total_number(right)
        } },
        _ => false,
    }
}

fn binary_slot(item: &Expr) -> Option<(&Expr, &Expr, &Expr)> {
    let ([(guard, yes)], no) = item.as_total_case_when()? else {
        return None;
    };
    Some((guard, yes, no))
}

/// Construct a certified immutable numeric Vector in slot order. Independent
/// slot guards stay nested, rather than making a Cartesian product. If the
/// entire decision is shared by multiple slots, one outer CASE instead strictly
/// reduces the primary complexity measure (number of conditional arms).
pub fn number_vector(items: Vec<Expr>) -> Expr {
    if let Some(shared) = shared_vector_choice(&items) {
        return shared;
    }
    b::array_lit(items)
}

fn shared_vector_choice(items: &[Expr]) -> Option<Expr> {
    let mut guard = None;
    let mut varying = 0;
    let mut yes = Vec::with_capacity(items.len());
    let mut no = Vec::with_capacity(items.len());
    for item in items {
        if let Some((candidate, then_value, else_value)) = binary_slot(item) {
            if !total_guard(candidate)
                || ![then_value, else_value]
                    .into_iter()
                    .all(|value| !value.has_case_when() && total_number(value))
            {
                return None;
            }
            let base = *guard.get_or_insert(candidate);
            let (then_value, else_value) = if base == candidate {
                (then_value, else_value)
            } else if crate::normalize(b::not(candidate.clone())) == *base { raise(Unexpected, "coverage blind spot: math/src/domains/composite.rs:273:23", None, None) } else {
                return None;
            };
            varying += 1;
            yes.push(then_value.clone());
            no.push(else_value.clone());
        } else {
            // A nested conditional decision would be replicated across arms.
            if item.has_case_when() || !total_number(item) {
                return None;
            }
            yes.push(item.clone());
            no.push(item.clone());
        }
    }
    let guard = guard.filter(|_| varying > 1)?;
    Some(crate::normalize(b::case_when(
        vec![(guard.clone(), b::array_lit(yes))],
        b::array_lit(no),
    )))
}

/// Factor a selection between two actual Vector literals at their only
/// differing slot. The typed caller promises immutable content (not reference
/// identity); this proof additionally rules out partial or effectful operands.
/// Multiple varying slots retain the one shared selector.
pub fn number_vector_choice(guard: &Expr, yes: &Expr, no: &Expr) -> Option<Expr> {
    let (yes, no) = (yes.as_array_lit()?, no.as_array_lit()?);
    if !total_guard(guard) || !yes.iter().chain(no).all(total_number) {
        return None;
    }
    factor_one_vector_slot(guard, yes, no, |_| true)
}

/// The two vector expressions were settled under their respective guards.
/// Only unchanged slots move across that decision; the varying slot keeps
/// exactly the same lazy CASE. The engine certifies any moved observations.
pub fn settled_number_vector_choice(
    value: &Expr,
    acquired: impl Fn(&Expr) -> bool,
) -> Option<Expr> {
    let ([(guard, yes)], no) = value.as_total_case_when()? else {
        return None;
    };
    if !total_guard(guard) {
        return None;
    }
    let candidate =
        factor_one_vector_slot(guard, yes.as_array_lit()?, no.as_array_lit()?, |item| {
            total_number(item) || acquired(item)
        })?;
    crate::canonical_order::canonical_cost_compare(&candidate, value, &crate::DefaultSortContext)
        .is_lt()
        .then_some(candidate)
}

fn factor_one_vector_slot(
    guard: &Expr,
    yes: &[Expr],
    no: &[Expr],
    common_is_acquired: impl Fn(&Expr) -> bool,
) -> Option<Expr> {
    if yes.len() != no.len() {
        return None;
    }
    let mut changed = None;
    for (index, (left, right)) in yes.iter().zip(no).enumerate() {
        if left == right {
            if !common_is_acquired(left) {
                return None;
            }
        } else if changed.replace((index, left, right)).is_some() {
            return None;
        }
    }
    let (index, then_value, else_value) = changed?;
    // A nested varying slot may increase the CASE count after flattening.
    if then_value.has_case_when() || else_value.has_case_when() {
        return None;
    }
    let mut items = yes.to_vec();
    items[index] = crate::normalize(b::case_when(
        vec![(guard.clone(), then_value.clone())],
        else_value.clone(),
    ));
    Some(b::array_lit(items))
}

// The constructor is a typed content value, not a JS reference allocation.
static ORDERED_TEXT_MAP: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

fn ordered_text_map(entries: Vec<Expr>) -> Expr {
    let key = *ORDERED_TEXT_MAP.get_or_init(|| {
        crate::register_func(
            "value.ordered_text_map",
            vec![Primitive::Composite],
            Some(Primitive::Composite),
            FuncSemantics::pure_function(),
        )
    });
    b::call(key, vec![b::array_lit(entries)])
}

pub fn ordered_text_map_entries(expr: &Expr) -> Option<&[Expr]> {
    let (key, args) = expr.as_call()?;
    let [entries] = args else {
        return None;
    };
    if ORDERED_TEXT_MAP.get() != Some(&key) {
        return None;
    }
    entries.as_array_lit()
}

pub fn lifted_ordered_text_map(entries: &[(Expr, Expr, Option<Expr>)]) -> Result<Expr, &'static str> {
    // Explore the last distinct null decision first, as for source-order
    // insertion. A repeated null test is one decision, not another product
    // axis. A constant null check consumes no decision at all.
    let mut decisions = Vec::<Expr>::new();
    let mut selectors = Vec::with_capacity(entries.len());
    for (_, _, presence_value) in entries.iter().rev() {
        let guard = presence_value.as_ref().map_or_else(
            || b::lit_bool(false),
            |value| crate::normalize(b::eq(value.clone(), b::lit_null())),
        );
        selectors.push(if let Some(absent) = guard.as_bool() {
            Presence::Known(!absent)
        } else if let Some(index) = decisions.iter().position(|known| *known == guard) {
            Presence::Decision(index)
        } else {
            if decisions.len() == 7 {
                return Err("readonly Map CASE lift exceeds its expansion budget");
            }
            let index = decisions.len();
            decisions.push(guard);
            Presence::Decision(index)
        });
    }
    selectors.reverse();

    #[derive(Clone, Copy)]
    enum Presence {
        Known(bool),
        Decision(usize),
    }

    fn lift(
        entries: &[(Expr, Expr, Option<Expr>)],
        selectors: &[Presence],
        decisions: &[Expr],
        depth: usize,
        present: u8,
    ) -> Expr {
        let Some(guard) = decisions.get(depth) else {
            let mut ordered = Vec::<(&Expr, &Expr)>::new();
            for ((key, value, _), selector) in entries.iter().zip(selectors) {
                let include = match selector {
                    Presence::Known(include) => *include,
                    Presence::Decision(index) => present & (1 << index) != 0,
                };
                if !include {
                    continue;
                }
                // Map.set replaces a value without moving the original key slot.
                if let Some((_, acquired)) =
                    ordered.iter_mut().find(|(existing, _)| *existing == key)
                {
                    *acquired = value;
                } else {
                    ordered.push((key, value));
                }
            }
            return ordered_text_map(
                ordered
                    .into_iter()
                    .map(|(key, value)| b::array_lit(vec![key.clone(), value.clone()]))
                    .collect(),
            );
        };
        let without = lift(entries, selectors, decisions, depth + 1, present);
        let with = lift(
            entries,
            selectors,
            decisions,
            depth + 1,
            present | (1 << depth),
        );
        b::case_when(vec![(guard.clone(), without)], with)
    }
    Ok(crate::normalize(lift(
        entries, &selectors, &decisions, 0, 0,
    )))
}
