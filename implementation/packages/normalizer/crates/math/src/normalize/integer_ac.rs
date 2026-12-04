//! Canonical AC trees for proven total exact integers. Type and definedness
//! evidence precedes sorting; Add also represents Java text concatenation.
//! No source names, fixture names or rendered expressions choose rewrite rules.
use crate::{builder as b, expr::ExprKind, BinOpKind as B, Expr, Lit, SortContext, SymVarOrigin};
use normalizer_feedback::Invariant as _;
use num_bigint::BigInt;
use num_traits::{One, Zero};

pub(super) fn total_integer(value: &Expr) -> bool {
    total_with_temporals(value, &crate::DefaultSortContext)
}

pub(super) fn total_with_temporals(value: &Expr, ctx: &dyn SortContext) -> bool {
    match value.kind() {
        ExprKind::SymVar {
            origin: origin @ SymVarOrigin::Temporal { .. },
        } => origin.integer_temporal_id().is_some_and(|binding_id| {
            ctx.choice_slots()
                .is_some_and(|slots| slots.contains_key(&binding_id))
                || (ctx.temporal_is_total(binding_id)
                    && crate::canonical_order::comparison_operands_are_bound(value, ctx))
        }),
        ExprKind::SymVar {
            origin:
                SymVarOrigin::External {
                    binding_id,
                    path,
                    primitive_type,
                },
        } => {
            primitive_type == "integer"
                && path.is_empty()
                && ctx
                    .observation_identities()
                    .and_then(|identities| identities.get(binding_id))
                    .is_some_and(|identity| {
                        matches!(identity, crate::ObservationIdentity::EntrySnapshot(_))
                    })
        }
        ExprKind::Lit(Lit::Int(_) | Lit::BigInt(_))
        | ExprKind::RowValue {
            acquired_number: Some(crate::expr::AcquiredRowNumber::Integer),
            ..
        } => true,
        ExprKind::RowValue {
            sql: Some(column), ..
        } => column.scalar_type == "number",
        ExprKind::SymVar {
            // The typed origin, not its display spelling, establishes input
            // availability. Actual E and temporal values have other origins.
            origin: SymVarOrigin::Parameter { primitive_type, .. },
        } => primitive_type == "integer",
        ExprKind::BinOp {
            op: B::Add | B::Sub | B::Mul,
            left,
            right,
        } => total_with_temporals(left, ctx) && total_with_temporals(right, ctx),
        ExprKind::Call { .. } => {
            crate::domains::integer_quotient::dividend_with_nonzero_literal_divisor(value)
                .is_some_and(|dividend| total_with_temporals(dividend, ctx))
        }
        // A numeric result annotation does not prove totality. In particular,
        // E/T and CASE values may exist only on an acquisition/completion domain.
        // Word and IEEE operations retain their own explicit operator contracts.
        _ => false,
    }
}

/// Strict numeric operators preserve the domain of both operands when swapped;
/// a guarded external result does not justify eliminating or duplicating it.
pub(super) fn exact_business_integer(value: &Expr, ctx: &dyn SortContext) -> bool {
    if value.as_lit().and_then(Lit::as_integer).is_some() {
        return true;
    }
    match value.kind() {
        ExprKind::SymVar {
            origin:
                SymVarOrigin::Parameter { primitive_type, .. }
                | SymVarOrigin::External { primitive_type, .. },
        } => primitive_type == "integer",
        ExprKind::SymVar {
            origin: origin @ SymVarOrigin::Temporal { .. },
        } => origin.integer_temporal_id().is_some_and(|binding_id| {
            ctx.temporal_aliases()
                .is_some_and(|names| names.contains_key(&binding_id))
        }),
        ExprKind::BinOp {
            op: B::Add | B::Sub | B::Mul,
            left,
            right,
        } => exact_business_integer(left, ctx) && exact_business_integer(right, ctx),
        ExprKind::RowValue {
            acquired_number: Some(crate::expr::AcquiredRowNumber::Integer),
            ..
        } => true,
        // The current physical SQL number binding is constructed only
        // for a declared exact integer column, not an unchecked number.
        ExprKind::RowValue {
            sql: Some(column), ..
        } => column.scalar_type == "number",
        ExprKind::Call { key, .. }
            if crate::domains::completion::output_name(&crate::func_name(*key))
                == "completion.value" =>
        {
            crate::domains::primitive::registry::func_return_type(*key)
                == Some(crate::Primitive::Number)
        }
        // A quotient produces an exact integer wherever it is defined.
        // This is not totality: the strict branch below retains both
        // operands and never replaces an unavailable quotient by zero.
        ExprKind::Call { args, .. } if crate::domains::integer_quotient::is_quotient(value) => {
            args.iter().all(|arg| exact_business_integer(arg, ctx))
        }
        ExprKind::Call { .. } => crate::domains::composite::field_projection(value)
            .is_some_and(|(_, _, ty)| ty == Some(crate::Primitive::Number)),
        // Strict addition/multiplication require both operands on the
        // same live path regardless of their display order. This type
        // evidence does not authorize dropping an operand or its guard.
        ExprKind::CaseWhen { .. } => value.as_total_case_when().is_some_and(|(arms, fallback)| {
            exact_business_integer(fallback, ctx)
                && arms
                    .iter()
                    .all(|(_, result)| exact_business_integer(result, ctx))
        }),
        ExprKind::RelationAggregate {
            kind: crate::RelationAggregateKind::Count,
            ..
        } => true,
        ExprKind::RelationAggregate {
            kind: crate::RelationAggregateKind::Sum | crate::RelationAggregateKind::FirstValue,
            select_expr: Some(selected),
            default_expr,
            ..
        } => {
            exact_business_integer(selected, ctx)
                && default_expr.as_ref().is_none_or(|value| {
                    value.as_lit() == Some(&Lit::Null) || exact_business_integer(value, ctx)
                })
        }
        _ => false,
    }
}

pub(super) fn simplify(expr: &Expr, ctx: &dyn SortContext) -> Expr {
    let ExprKind::BinOp {
        op: op @ (B::Add | B::Sub | B::Mul),
        left,
        right,
    } = expr.kind()
    else {
        return expr.clone();
    };
    let start = std::time::Instant::now();
    let total = total_with_temporals(expr, ctx);
    if *op == B::Sub && (!total || right.as_lit().and_then(Lit::as_integer).is_none()) {
        match (literal_offset(left), literal_offset(right)) {
            (Some((left_base, left_offset)), Some((right_base, right_offset)))
                if total_with_temporals(left_base, ctx)
                    && total_with_temporals(right_base, ctx) =>
            {
                let offset = left_offset - right_offset;
                if left_base == right_base {
                    return b::lit_integer(offset);
                }
                return apply_offset(&b::sub(left_base.clone(), right_base.clone()), offset);
            }
            (Some((base, offset)), _) if ({ normalizer_feedback::expect_condition(base == right, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_ac.rs:167:42"); false }) && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_ac.rs:167:59", None, None) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_ac.rs:167:94", None, None) }
            (_, Some((base, offset))) if left == base && ({ normalizer_feedback::expect_condition(total_with_temporals(base, ctx), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_ac.rs:170:58"); true }) => {
                return b::lit_integer(-offset)
            }
            (Some((base, offset)), _) if exact_business_integer(base, ctx) => {
                // The strict base is retained exactly once; only integer
                // literals are combined, even if that base is not total.
                if let Some(right) = right.as_lit().and_then(Lit::as_integer) {
                    return apply_offset(base, offset - right);
                }
            }
            _ => {}
        }
        return expr.clone();
    }
    let op = if *op == B::Sub { B::Add } else { *op };
    let output = simplify_admitted(expr, op, total, ctx);
    let skip_reason = if !total {
        Some("not_total_integer")
    } else if output == *expr {
        Some("no_rewrite")
    } else {
        None
    };
    if total || expr.size() >= 16 {
        crate::profile::rule_event(
            "math.integer.ac",
            expr.size(),
            output.size(),
            start.elapsed().as_micros(),
            skip_reason,
        );
    }
    output
}

fn simplify_admitted(
    expr: &Expr,
    op: B,
    total: bool,
    ctx: &dyn SortContext,
) -> Expr {
    if !total {
        if !exact_business_integer(expr, ctx)
            || !crate::canonical_order::comparison_operands_are_bound(expr, ctx)
        {
            return expr.clone();
        }
        // A strict AC expression still requires every acquired operand.
        // Canonicalize the whole chain but never erase an observation,
        // even if a multiplication by zero would hide its unavailability.
        let mut leaves = Vec::new();
        strict_leaves(expr, op, &mut leaves);
        leaves.sort_by_cached_key(|value| crate::canonical_order_key(value, ctx));
        return leaves
            .into_iter()
            .reduce(|left, right| b::binop_public(op, left, right))
            .expect_invariant("binary exact arithmetic has operands");
    }
    fn collect(expr: &Expr, op: B, out: &mut Vec<Expr>) {
        if let ExprKind::BinOp {
            op: inner,
            left,
            right,
        } = expr.kind()
        {
            if *inner == op {
                collect(left, op, out);
                collect(right, op, out);
                return;
            }
            // A child may already have chosen subtraction for its negative
            // offset. Recover that literal before folding the enclosing sum.
            if op == B::Add && *inner == B::Sub {
                if let Some(offset) = right.as_lit().and_then(Lit::as_integer) {
                    collect(left, op, out);
                    out.push(b::lit_integer(-offset));
                    return;
                }
            }
        }
        out.push(expr.clone());
    }
    let mut leaves = Vec::new();
    collect(expr, op, &mut leaves);
    let mut constant = if op == B::Add {
        BigInt::zero()
    } else {
        BigInt::one()
    };
    let mut terms = Vec::new();
    for leaf in leaves {
        if let Some(value) = leaf.as_lit().and_then(Lit::as_integer) {
            if op == B::Add {
                constant += value;
            } else {
                constant *= value;
            }
        } else {
            terms.push(leaf);
        }
    }
    if op == B::Add {
        // Combine repeated exact terms only when doing so reduces work.
        // Twice a bare reference may stay as addition; a third occurrence
        // or repeated coefficients admit a genuine contraction.
        let mut index = std::collections::HashMap::<Expr, usize>::new();
        let mut groups: Vec<(Expr, BigInt, Vec<Expr>, bool)> = Vec::new();
        for term in terms {
            let separated = term.as_binop().and_then(|(op, left, right)| {
                if op != B::Mul {
                    return None;
                }
                left.as_lit()
                    .and_then(Lit::as_integer)
                    .map(|coefficient| (right, coefficient))
                    .or_else(|| {
                        right
                            .as_lit()
                            .and_then(Lit::as_integer)
                            .map(|coefficient| (left, coefficient))
                    })
            });
            let scaled = separated.is_some();
            let (base, coefficient) = separated.unwrap_or((&term, BigInt::one()));
            let slot = *index.entry(base.clone()).or_insert_with(|| {
                groups.push((base.clone(), BigInt::zero(), Vec::new(), false));
                groups.len() - 1
            });
            let group = &mut groups[slot];
            group.1 += coefficient;
            group.3 |= scaled;
            group.2.push(term);
        }
        terms = Vec::new();
        for (base, coefficient, related, scaled) in groups {
            if related.len() > 2 || related.len() == 2 && (scaled || base.size() > 1) {
                if coefficient.is_one() {
                    terms.push(base);
                } else if !coefficient.is_zero() {
                    terms.push(b::mul(base, b::lit_integer(coefficient)));
                }
            } else {
                terms.extend(related);
            }
        }
    }
    // Only the total exact fragment reaches here. A zero factor can
    // absorb already acquired values, but not a partial observation.
    if op == B::Mul && constant.is_zero() {
        return b::lit_int(0);
    }
    let negative_offset = (op == B::Add && constant.sign() == num_bigint::Sign::Minus
        && !terms.is_empty()).then(|| std::mem::take(&mut constant));
    let identity = if op == B::Add {
        constant.is_zero()
    } else {
        constant.is_one()
    };
    if !identity || terms.is_empty() {
        terms.push(b::lit_integer(constant));
    }
    // This shared structural comparator is legal only after the proof above.
    terms.sort_by(|left, right| crate::canonical_order_compare(left, right, ctx));
    let combine: fn(Expr, Expr) -> Expr = if op == B::Add { b::add } else { b::mul };
    let base = terms.into_iter().reduce(combine).unwrap_invariant();
    match negative_offset {
        Some(offset) => apply_offset(&base, offset),
        None => base,
    }
}

pub(super) fn strict_leaves(value: &Expr, op: B, out: &mut Vec<Expr>) {
    if let Some((inner, left, right)) = value.as_binop() {
        if inner == op {
            strict_leaves(left, op, out);
            strict_leaves(right, op, out);
            return;
        }
    }
    out.push(value.clone());
}

fn literal_offset(value: &Expr) -> Option<(&Expr, BigInt)> {
    let (op, left, right) = value.as_binop()?;
    let integer = |value: &Expr| value.as_lit()?.as_integer();
    match op {
        B::Add => integer(right)
            .map(|offset| (left, offset))
            .or_else(|| integer(left).map(|offset| (right, offset))),
        B::Sub => integer(right).map(|offset| (left, -offset)),
        _ => None,
    }
}

/// Cancel a shared exact integer base once the caller proves it was acquired
/// on the current path. Literal offsets do not introduce new observations.
pub fn cancel_acquired_integer_difference(
    left: &Expr,
    right: &Expr,
    is_acquired: impl FnOnce(&Expr) -> bool,
) -> Option<Expr> {
    fn base_and_offset(mut value: &Expr) -> (&Expr, BigInt) {
        let mut offset = BigInt::zero();
        while let Some((base, amount)) = literal_offset(value) {
            value = base;
            offset += amount;
        }
        (value, offset)
    }

    let (left_base, left_offset) = base_and_offset(left);
    let (right_base, right_offset) = base_and_offset(right);
    (left_base == right_base && is_acquired(left_base))
        .then(|| b::lit_integer(left_offset - right_offset))
}

fn apply_offset(base: &Expr, offset: BigInt) -> Expr {
    match offset.cmp(&BigInt::zero()) {
        std::cmp::Ordering::Equal => base.clone(),
        std::cmp::Ordering::Less => b::sub(base.clone(), b::lit_integer(-offset)),
        std::cmp::Ordering::Greater => b::add(base.clone(), b::lit_integer(offset)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct BoundTemporal {
        slots: BTreeMap<u64, usize>,
    }

    impl SortContext for BoundTemporal {
        fn choice_slots(&self) -> Option<&BTreeMap<u64, usize>> {
            Some(&self.slots)
        }

        fn temporal_aliases(&self) -> Option<&BTreeMap<u64, usize>> {
            Some(&self.slots)
        }
    }

    #[test]
    fn exact_integer_offsets_converge_after_reassociating() {
        use crate::ScalarSymbolType::Integer;
        let x = b::param("x", Integer);
        let y = b::param("y", Integer);
        let expected = b::sub(b::add(x.clone(), y.clone()), b::lit_int(2));
        let negative_first = b::add(b::add(x.clone(), b::lit_int(-2)), y.clone());
        let combined = b::add(b::sub(b::add(x.clone(), y.clone()), b::lit_int(3)), b::lit_int(1));
        for expression in [negative_first, combined, expected.clone()] {
            assert_eq!(crate::normalize(expression), expected);
        }
        let positive = b::sub(x.clone(), b::lit_int(-2));
        assert_eq!(crate::normalize(positive), b::add(x.clone(), b::lit_int(2)));
        let zero = b::add(b::sub(x.clone(), b::lit_int(2)), b::lit_int(2));
        assert_eq!(crate::normalize(zero), x);
        let subtract_summand = b::sub(expected, y.clone());
        assert_eq!(crate::normalize(subtract_summand), b::sub(x.clone(), b::lit_int(2)));
        let restore_summand = b::add(b::sub(x.clone(), b::sub(y.clone(), b::lit_int(2))), y);
        assert_eq!(crate::normalize(restore_summand), b::add(x, b::lit_int(2)));
    }

    #[test]
    fn nonnumeric_temporal_bindings_do_not_become_integers() {
        let context = BoundTemporal {
            slots: BTreeMap::from([(7, 0)]),
        };
        let integer = b::integer_temporal_result(7);
        assert!(total_with_temporals(&integer, &context));
        assert!(exact_business_integer(&integer, &context));

        for nonnumeric in [b::record_temporal_result(7), b::pending_task_handle(7)] {
            assert!(!total_with_temporals(&nonnumeric, &context));
            assert!(!exact_business_integer(&nonnumeric, &context));
            let nested = b::add(nonnumeric, b::lit_int(1));
            assert!(!total_with_temporals(&nested, &context));
            assert!(!exact_business_integer(&nested, &context));
        }
        let unbound = b::integer_temporal_result(8);
        assert!(!total_with_temporals(&unbound, &context));
        assert!(!exact_business_integer(&unbound, &context));
    }
}
