//! Opaque immutable inputs and their typed projections.
//! The caller must supply a checked structural type.
use super::primitive::registry::FuncSemantics;
use crate::{builder as b, BinOpKind, Expr, Primitive, SymVarOrigin, UnaryOpKind};
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};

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
) -> &'static std::sync::RwLock<std::collections::HashMap<crate::FuncKey, Option<Primitive>>> {
    static KEYS: std::sync::OnceLock<
        std::sync::RwLock<std::collections::HashMap<crate::FuncKey, Option<Primitive>>>,
    > = std::sync::OnceLock::new();
    KEYS.get_or_init(Default::default)
}
/// Evidence of a complete immutable field intrinsic actually registered by
/// this factory. A registered opaque field has no primitive result type.
fn field_intrinsic_result(key: crate::FuncKey) -> Option<Option<Primitive>> {
    field_intrinsics()
        .read()
        .unwrap_invariant()
        .get(&key)
        .copied()
}

/// Read a checked field projection without assuming the shape of a generic Call.
pub fn field_projection(expr: &Expr) -> Option<(&Expr, &str, Option<Primitive>)> {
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

fn field_key(registered: &str, result: Option<Primitive>) -> crate::FuncKey {
    let key = crate::register_func(
        registered,
        vec![Primitive::Composite, Primitive::String],
        result,
        FuncSemantics::pure_function(),
    );
    field_intrinsics()
        .write()
        .unwrap_invariant()
        .insert(key, result);
    key
}

pub fn field(record: Expr, name: &str, result: Primitive) -> Expr {
    let key = field_key(
        &format!("value.field@{}", result.algebra_name()),
        Some(result),
    );
    crate::normalize(b::call(key, vec![record, b::lit_str(name)]))
}

pub fn opaque_field(record: Expr, name: &str) -> Expr {
    let key = field_key("value.field@identity", None);
    b::call(key, vec![record, b::lit_str(name)])
}

// Decimal is a scalar business number, but keeps its own evidence. Using
// the integer projection key here would let integer-only proofs consume it.
static DECIMAL_FIELD: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

pub fn decimal_field(record: Expr, name: &str) -> Expr {
    let key =
        *DECIMAL_FIELD.get_or_init(|| field_key("value.field@decimal", Some(Primitive::Composite)));
    crate::normalize(b::call(key, vec![record, b::lit_str(name)]))
}

pub(crate) fn is_decimal_field(value: &Expr) -> bool {
    value
        .as_call()
        .is_some_and(|(key, _)| DECIMAL_FIELD.get() == Some(&key))
}

static FIELD_PRESENCE: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

/// Presence of a declared key in the same acquired record, independent of its value.
pub fn field_presence(record: Expr, key: &str) -> Expr {
    let op = *FIELD_PRESENCE.get_or_init(|| {
        crate::register_func(
            "value.has_field",
            vec![Primitive::Composite, Primitive::String],
            Some(Primitive::Boolean),
            FuncSemantics::pure_function(),
        )
    });
    b::call(op, vec![record, b::lit_str(key)])
}

pub fn field_presence_operands(value: &Expr) -> Option<(&Expr, &Expr)> {
    let (op, arguments) = value.as_call()?;
    let [record, key] = arguments else {
        return None;
    };
    (FIELD_PRESENCE.get() == Some(&op)).then_some((record, key))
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

static VECTOR_CONCAT: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

pub fn vector_concat_operands(value: &Expr) -> Option<(&Expr, &Expr)> {
    let (key, args) = value.as_call()?;
    let [left, right] = args else {
        return None;
    };
    (VECTOR_CONCAT.get() == Some(&key)).then_some((left, right))
}

pub fn concatenate_number_vectors(parts: Vec<Expr>) -> Expr {
    // Flatten nested concatenations and merge adjacent literal slots, keeping
    // unknown-length segments at their original positions.
    let mut pending = parts;
    pending.reverse();
    let mut segments = Vec::new();
    let mut literals = Vec::new();
    while let Some(part) = pending.pop() {
        if let Some((left, right)) = vector_concat_operands(&part) {
            pending.push(right.clone());
            pending.push(left.clone());
        } else if let Some(items) = part.as_array_lit() {
            literals.extend(items.iter().cloned());
        } else {
            if !literals.is_empty() {
                segments.push(number_vector(std::mem::take(&mut literals)));
            }
            segments.push(part);
        }
    }
    if !literals.is_empty() {
        segments.push(number_vector(literals));
    }
    segments
        .into_iter()
        .reduce(|left, right| {
            let key = *VECTOR_CONCAT.get_or_init(|| {
                crate::register_func(
                    "value.vector_concat",
                    vec![Primitive::Composite, Primitive::Composite],
                    Some(Primitive::Composite),
                    FuncSemantics::pure_function(),
                )
            });
            b::call(key, vec![left, right])
        })
        .unwrap_or_else(|| number_vector(Vec::new()))
}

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
    if let Some(length) = literal_vector_length(&input) {
        return length;
    }
    if let Some((left, right)) = vector_concat_operands(&input) {
        return crate::normalize(b::add(
            certified_vector_length(left.clone()),
            certified_vector_length(right.clone()),
        ));
    }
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

static VECTOR_NUMBER_AT: std::sync::OnceLock<crate::FuncKey> = std::sync::OnceLock::new();

pub fn vector_index_operands(value: &Expr) -> Option<(&Expr, &Expr)> {
    let (key, args) = value.as_call()?;
    let [vector, index] = args else {
        return None;
    };
    (VECTOR_NUMBER_AT.get() == Some(&key)).then_some((vector, index))
}

fn integer_index(index: &Expr) -> bool {
    index.as_lit().and_then(crate::Lit::as_integer).is_some()
        || ({ normalizer_feedback::expect_condition(index.as_sym_var().is_some_and(|origin| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:196:52", None, None)), false, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/domains/composite.rs:196:12"); false })
        || matches!(index.kind(), crate::expr::ExprKind::RowValue {
            acquired_number: Some(crate::expr::AcquiredRowNumber::Integer), ..
        })
        || ({ normalizer_feedback::expect_condition(vector_length_input(index).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:200:12"); true })
        || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:201:12", None, None)
}

// Only an equality for this exact acquired vector can certify its length.
// For ordered boolean CASE, every potentially true arm needs such evidence.
fn length_equality_satisfies(
    active: &Expr,
    length: &Expr,
    accept: &impl Fn(crate::Integer) -> bool,
) -> bool {
    if active.as_bool() == Some(false) {
        return true;
    }
    if let Some((arms, fallback)) = active.as_total_case_when() {
        return ({
            if arms.iter().all(|(guard, result)| {
                ({
                    if length_equality_satisfies(guard, length, accept) {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFN composite:246:13:246:61:T",
                            None,
                            None,
                        )
                    } else {
                        false
                    }
                }) || length_equality_satisfies(result, length, accept)
            }) {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFG active-case-arm-without-length-proof",
                    None,
                    None,
                )
            }
        }) && length_equality_satisfies(fallback, length, accept);
    }
    match active.as_binop() {
        Some((BinOpKind::And, left, right)) => normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFN composite:251:48:254:10:L",
            None,
            None,
        ),
        Some((BinOpKind::Eq, left, right)) => {
            let literal = if left == length {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFN composite:256:30:256:44:T",
                    None,
                    None,
                )
            } else if ({
                if right == length {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN composite:258:23:258:38:F",
                        None,
                        None,
                    )
                }
            }) {
                left
            } else {
                {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN composite:261:17:261:29:L",
                        None,
                        None,
                    )
                };
            };
            literal
                .as_lit()
                .and_then(crate::Lit::as_integer)
                .is_some_and(accept)
        }
        _ => false,
    }
}

pub fn vector_length_is(length: &Expr, active: &Expr, expected: i64) -> bool {
    if !b::path_implies(
        active,
        &crate::normalize(b::eq(length.clone(), b::lit_int(expected))),
    ) {
        normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFN composite:308:5:311:6:F",
            None,
            None,
        );
    }
    true
}

/// Project only an integer position proved available on this path. Split
/// at the concatenation boundary before projecting an underlying vector.
pub fn vector_number_at(vector: &Expr, index: &Expr, active: &Expr) -> Option<Expr> {
    if !integer_index(index) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:210:30", None, None)
    }
    if let Some(items) = vector.as_array_lit() {
        let index = usize::try_from(index.as_lit()?.as_integer()?).ok()?;
        return items.get(index).cloned();
    }
    if let Some((left, right)) = vector_concat_operands(vector) {
        let boundary = certified_vector_length(left.clone());
        if *index == boundary {
            return vector_number_at(right, &b::lit_int(0), active);
        }
        let before = crate::normalize(b::lt(index.clone(), boundary.clone()));
        if {
            normalizer_feedback::expect_condition(b::path_implies(active, &before), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:223:12");
            true
        } {
            return vector_number_at(left, index, active);
        }
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/domains/composite.rs:221:9", None, None)
        }
    }
    let length = certified_vector_length(vector.clone());
    let bounds = crate::normalize(b::and(
        b::ge(index.clone(), b::lit_int(0)),
        b::lt(index.clone(), length.clone()),
    ));
    if !b::path_implies(active, &bounds) {
        if !index
            .as_lit()
            .and_then(crate::Lit::as_integer)
            .is_some_and(|position| {
                ({
                    if position >= 0.into() {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFN composite:315:17:315:37:F",
                            None,
                            None,
                        )
                    }
                }) && length_equality_satisfies(active, &length, &|size| position < size)
            })
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:236:42", None, None)
        }
    }
    let key = *VECTOR_NUMBER_AT.get_or_init(|| {
        crate::register_func(
            "value.vector_number_at",
            vec![Primitive::Composite, Primitive::Number],
            Some(Primitive::Composite),
            FuncSemantics::pure_function(),
        )
    });
    Some(b::call(key, vec![vector.clone(), index.clone()]))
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

// The host also uses Parameter storage for synthetic observations and field
// paths. Do not mistake those private names for acquired input declarations.
fn direct_parameter(name: &str) -> bool {
    !name.starts_with('$') && !name.contains(['.', '[', ']'])
}

/// A change to a Vector's CASE layout may reuse only total values. Receipt
/// identity and acquisition are checked by the caller on the observation path.
struct VectorProof<F>(F);

impl<F: Fn(&Expr, &Expr) -> bool> VectorProof<F> {
    fn number(&self, expr: &Expr, path: &Expr) -> bool {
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
        if let Some((BinOpKind::Add | BinOpKind::Sub | BinOpKind::Mul, left, right)) =
            expr.as_binop()
        {
            return self.number(left, path) && self.number(right, path);
        }
        self.case(expr, path, Self::number) || (self.0)(expr, path)
    }

    fn guard(&self, expr: &Expr, path: &Expr) -> bool {
        if expr.as_bool().is_some() {
            return true;
        }
        if let Some(SymVarOrigin::Parameter {
            name,
            primitive_type,
        }) = expr.as_sym_var()
        {
            return primitive_type == "boolean" && direct_parameter(name);
        }
        if let Some((UnaryOpKind::Not, operand)) = expr.as_unary_op() {
            return self.guard(operand, path);
        }
        match expr.as_binop() {
            Some((BinOpKind::And | BinOpKind::Or, left, right)) => {
                self.guard(left, path) && self.guard(right, path)
            }
            Some((op, left, right))
                if ({
                    normalizer_feedback::expect_condition(op.swapped_comparison().is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:365:40");
                    true
                }) =>
            {
                (matches!(op, BinOpKind::Eq | BinOpKind::Ne)
                    && self.guard(left, path)
                    && ({
                        normalizer_feedback::expect_condition(self.guard(right, path), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:368:24");
                        true
                    }))
                    || (self.number(left, path) && self.number(right, path))
            }
            _ => self.case(expr, path, Self::guard),
        }
    }

    fn case(&self, expr: &Expr, path: &Expr, prove: fn(&Self, &Expr, &Expr) -> bool) -> bool {
        let Some((arms, fallback)) = expr.as_total_case_when() else {
            return false;
        };
        let mut active = path.clone();
        for (guard, value) in arms {
            if !self.guard(guard, &active)
                || !prove(self, value, &b::and(active.clone(), guard.clone()))
            {
                return false;
            }
            active = b::and(active, b::not(guard.clone()));
        }
        prove(self, fallback, &active)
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
    let proof = VectorProof(|_: &Expr, _: &Expr| false);
    if let Some(shared) = shared_vector_choice(&items, &proof, &b::lit_bool(true)) {
        return shared;
    }
    b::array_lit(items)
}

fn shared_vector_choice<F: Fn(&Expr, &Expr) -> bool>(
    items: &[Expr],
    proof: &VectorProof<F>,
    path: &Expr,
) -> Option<Expr> {
    let mut guard = None;
    let mut varying = 0;
    let mut yes = Vec::with_capacity(items.len());
    let mut no = Vec::with_capacity(items.len());
    for item in items {
        if let Some((candidate, then_value, else_value)) = binary_slot(item) {
            if !proof.guard(candidate, path)
                || then_value.has_case_when()
                || ({
                    normalizer_feedback::expect_condition(else_value.has_case_when(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:424:20");
                    false
                })
                || !proof.number(then_value, &b::and(path.clone(), candidate.clone()))
                || !proof.number(else_value, &b::and(path.clone(), b::not(candidate.clone())))
            {
                return None;
            }
            let base = *guard.get_or_insert(candidate);
            let (then_value, else_value) = if base == candidate {
                (then_value, else_value)
            } else if crate::normalize(b::not(candidate.clone())) == *base {
                raise(
                    Unexpected,
                    "coverage blind spot: math/src/domains/composite.rs:273:23",
                    None,
                    None,
                )
            } else {
                return None;
            };
            varying += 1;
            yes.push(then_value.clone());
            no.push(else_value.clone());
        } else {
            // A nested conditional decision would be replicated across arms.
            if item.has_case_when() || !proof.number(item, path) {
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
    let pure = |_: &Expr, _: &Expr| false;
    let proof = VectorProof(pure);
    let path = b::lit_bool(true);
    if !yes
        .as_array_lit()?
        .iter()
        .chain(no.as_array_lit()?)
        .all(|item| proof.number(item, &path))
    {
        return None;
    }
    let value = b::case_when(vec![(guard.clone(), yes.clone())], no.clone());
    settled_number_vector_choice(&value, pure)
}

/// Reuse one decision for multiple slots, or keep a decision inside the only
/// varying slot. The engine certifies observations on their execution paths.
pub fn settled_number_vector_choice(
    value: &Expr,
    acquired: impl Fn(&Expr, &Expr) -> bool,
) -> Option<Expr> {
    let proof = VectorProof(acquired);
    let path = b::lit_bool(true);
    let candidate = if let Some(items) = value.as_array_lit() {
        shared_vector_choice(items, &proof, &path)?
    } else {
        let ([(guard, yes)], no) = value.as_total_case_when()? else {
            return None;
        };
        if !proof.guard(guard, &path) {
            return None;
        }
        factor_one_vector_slot(guard, yes.as_array_lit()?, no.as_array_lit()?, |item| {
            proof.number(item, &path)
        })?
    };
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
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/composite.rs:513:42", None, None)
            }
        } else if changed.replace((index, left, right)).is_some() {
            return None;
        }
    }
    let (index, then_value, else_value) = changed?;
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

pub fn lifted_ordered_text_map(
    entries: &[(Expr, Expr, Option<Expr>)],
) -> Result<Expr, &'static str> {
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
                // Move a replacement to the original slot only across
                // entries that cannot write the same key.
                let replaceable = ordered
                    .iter()
                    .rposition(|(existing, _)| *existing == key)
                    .filter(|index| {
                        ordered[index + 1..].iter().all(|(other, _)| {
                            let (Some(left), Some(right)) = (key.as_lit(), other.as_lit()) else {
                                return false;
                            };
                            // rposition found the last equal key. These later literal
                            // keys are therefore distinct once both are proven text.
                            if !(left.is_text() & right.is_text()) {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "ordered text Map contains a non-text literal key",
                                    None,
                                    None,
                                );
                            }
                            true
                        })
                    });
                if let Some(index) = replaceable {
                    ordered[index].1 = value;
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
