//! Canonical sum and product of exact dense numbers.
//! A strict expression retains its value dependencies; a total proof allows
//! additional contraction. Host floating-point values do not use these laws.
use crate::domains::decimal::{self, Operator, View, VALUE_TAG};
use crate::{builder as b, BinOpKind as B, Expr, Lit, SortContext, SymVarOrigin};
use normalizer_feedback::Invariant as _;

fn shape(value: &Expr, ctx: &dyn SortContext) -> Option<bool> {
    if matches!(decimal::view(value), Some(View::Literal(..))) {
        return Some(true);
    }
    if value.as_lit().and_then(Lit::as_integer).is_some() {
        return Some(false);
    }
    if let Some(SymVarOrigin::Parameter { primitive_type, .. }) = value.as_sym_var() {
        return match primitive_type.as_str() {
            "integer" => Some(false),
            VALUE_TAG => Some(true),
            _ => None,
        };
    }
    if let Some(SymVarOrigin::External {
        binding_id,
        primitive_type,
        ..
    }) = value.as_sym_var()
    {
        if ctx
            .observation_identities()
            .and_then(|identities| identities.get(binding_id))
            .is_some_and(|identity| {
                matches!(identity, crate::ObservationIdentity::EntrySnapshot(_))
            })
        {
            return match primitive_type.as_str() {
                "integer" => Some(false),
                VALUE_TAG => Some(true),
                _ => None,
            };
        }
    }
    if let crate::expr::ExprKind::RowValue {
        acquired_number: Some(kind),
        ..
    } = value.kind()
    {
        return Some(*kind == crate::expr::AcquiredRowNumber::Decimal);
    }
    if let Some((B::Add | B::Sub | B::Mul, left, right)) = value.as_binop() {
        return Some(shape(left, ctx)? | shape(right, ctx)?);
    }
    if let Some((crate::UnaryOpKind::Neg, operand)) = value.as_unary_op() {
        return shape(operand, ctx);
    }
    None
}

pub(super) fn is_total_dense_value(value: &Expr, ctx: &dyn SortContext) -> bool {
    shape(value, ctx) == Some(true)
}

pub(super) fn is_exact_literal(value: &Expr) -> bool {
    value.as_lit().and_then(Lit::as_integer).is_some()
        || matches!(decimal::view(value), Some(View::Literal(..)))
}

fn combine_repeated_terms(terms: Vec<Expr>) -> Vec<Expr> {
    let mut slots = std::collections::HashMap::<Expr, usize>::new();
    let mut groups: Vec<(Expr, Expr, Vec<Expr>, bool)> = Vec::new();
    let unit = b::lit_int(1);
    for term in terms {
        let scaled = term.as_binop().and_then(|(op, left, right)| {
            if op != B::Mul {
                return None;
            }
            if is_exact_literal(left) {
                Some((right, left))
            } else if is_exact_literal(right) {
                Some((left, right))
            } else {
                None
            }
        });
        let (base, coefficient) = scaled.unwrap_or((&term, &unit));
        let slot = *slots.entry(base.clone()).or_insert_with(|| {
            groups.push((base.clone(), b::lit_int(0), Vec::new(), false));
            groups.len() - 1
        });
        let (_, accumulated, originals, has_scale) = &mut groups[slot];
        *accumulated = decimal::binary(Operator::Add, accumulated.clone(), coefficient.clone());
        *has_scale |= scaled.is_some();
        originals.push(term);
    }
    let mut output = Vec::new();
    for (base, coefficient, originals, has_scale) in groups {
        if originals.len() > 2 || originals.len() == 2 && (has_scale || base.size() > 1) {
            if coefficient == unit {
                output.push(base);
            } else if coefficient != b::lit_int(0) {
                output.push(b::mul(base, coefficient));
            }
        } else {
            output.extend(originals);
        }
    }
    output
}

fn acquired_decimal_field(value: &Expr) -> bool {
    crate::domains::composite::is_decimal_field(value)
        || match value.as_sym_var() {
            Some(SymVarOrigin::Parameter {
                name,
                primitive_type,
            }) => primitive_type == VALUE_TAG && name.contains('.'),
            Some(SymVarOrigin::External {
                path,
                primitive_type,
                ..
            }) => primitive_type == VALUE_TAG && !path.is_empty(),
            _ => false,
        }
}

pub(super) fn simplify(expr: &Expr, ctx: &dyn SortContext) -> Expr {
    let Some((op @ (B::Add | B::Mul), left, right)) = expr.as_binop() else {
        return expr.clone();
    };
    let total = match shape(expr, ctx) {
        Some(dense) if !dense => return expr.clone(),
        Some(_) => true,
        None => false,
    };
    // Strict typed operations can associate and fold constants while still
    // requiring every nonconstant operand. Only the total fragment below
    // may absorb an operand with zero or merge repeated terms.
    if !total
        && !(super::admits_strict_dense_arithmetic(expr)
            && crate::canonical_order::comparison_operands_are_bound(expr, ctx))
    {
        return expr.clone();
    }
    // Reusing one immutable field of the same acquired record is not a
    // second observation. The field stays required, unlike absorption by
    // zero, and different receipt identities cannot compare equal here.
    if op == B::Add && left == right && acquired_decimal_field(left) {
        let candidate = b::mul(b::lit_int(2), left.clone());
        if crate::canonical_order::canonical_cost_compare(&candidate, expr, ctx).is_lt() {
            return candidate;
        }
    }
    fn collect<'a>(value: &'a Expr, op: B, out: &mut Vec<&'a Expr>) {
        if let Some((inner, left, right)) = value.as_binop() {
            if inner == op {
                collect(left, op, out);
                collect(right, op, out);
                return;
            }
        }
        out.push(value);
    }
    let mut leaves = Vec::new();
    collect(expr, op, &mut leaves);
    let (operator, identity) = if op == B::Add {
        (Operator::Add, 0)
    } else {
        (Operator::Mul, 1)
    };
    let mut constant = b::lit_int(identity);
    let mut terms = Vec::new();
    for leaf in leaves {
        if is_exact_literal(leaf) {
            constant = decimal::binary(operator, constant, leaf.clone());
        } else {
            terms.push(leaf.clone());
        }
    }
    if total && op == B::Add {
        terms = combine_repeated_terms(terms);
    }
    if total && op == B::Mul && constant == b::lit_int(0) {
        return constant;
    }
    if constant != b::lit_int(identity) || terms.is_empty() {
        terms.push(constant);
    }
    terms.sort_by_cached_key(|value| crate::canonical_order_key(value, ctx));
    terms
        .into_iter()
        .reduce(|left, right| b::binop_public(op, left, right))
        .expect_invariant("sum or product has at least one term")
}
