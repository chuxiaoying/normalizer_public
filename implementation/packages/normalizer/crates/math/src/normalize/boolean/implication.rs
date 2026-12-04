//! 关系与区间蕴含证明规则。

use super::*;
use crate::domains::relation::{BaseOrigin, RelationExpr};
use crate::normalize::relation::relation_count_bound;

pub(super) fn conjunction_implies(conjs_left: &[Expr], conjs_right: &[Expr]) -> bool {
    conjs_right
        .iter()
        .all(|right| expr_is_true_under_and_context(right, conjs_left))
}

pub(super) fn profile_pair_can_skip_proof_check(left: &Expr, right: &Expr) -> bool {
    if left == right || left.as_bool().is_some() || right.as_bool().is_some() {
        return false;
    }
    if left.vars().is_empty() || right.vars().is_empty() {
        return false;
    }
    left.vars().is_disjoint(right.vars()) && !(left.has_heap_ref() && right.has_heap_ref())
}

pub(super) fn relation_count_nonzero_implies_exists(left: &Expr, right: &Expr) -> bool {
    // Every SUM on empty rows is zero, also for a nonconstant projection.
    // A guard excluding zero therefore proves presence, in this direction only.
    if let Some((op, source, _, bound)) = crate::normalize::relation::sum_comparison(left) {
        return !op.test()(&0.into(), &bound)
            && relation_exists_true_relation(right) == Some(source);
    }
    let Some((op, left_relation, bound)) = relation_count_bound(left) else {
        return false;
    };
    if op != BinOpKind::Gt
        || ({
            normalizer_feedback::expect_condition(bound < 0.into(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean/implication.rs:32:31");
            false
        })
    {
        return false;
    }
    let Some(right_relation) = relation_exists_true_relation(right) else {
        return false;
    };
    left_relation == right_relation || same_borrowed_sequence(left_relation, right_relation)
}

// Alias spelling contributes no value to an unfiltered borrowed sequence's
// cardinality or its existence test. Distinct acquired roots remain distinct.
fn same_borrowed_sequence(left: &RelationExpr, right: &RelationExpr) -> bool {
    matches!((left, right), (
        RelationExpr::Base { name: left, origin: BaseOrigin::Sequence, .. },
        RelationExpr::Base { name: right, origin: BaseOrigin::Sequence, .. },
    ) if left == right)
}

pub(super) fn borrowed_empty_and_positive_cover(empty: &Expr, positive: &Expr) -> bool {
    let empty = empty.as_not().and_then(relation_exists_true_relation);
    let positive = relation_exists_true_relation(positive).or_else(|| {
        let (op, relation, lower) = relation_count_bound(positive)?;
        (op == BinOpKind::Gt && lower == 0.into()).then_some(relation)
    });
    empty
        .zip(positive)
        .is_some_and(|(empty, positive)| same_borrowed_sequence(empty, positive))
}

/// The empty member of an exact cardinality interval is the length-zero
/// observation of the same acquired relation, not an independent failure.
pub(super) fn empty_relation_is_within_count(empty: &Expr, count: &Expr) -> bool {
    let empty = empty
        .as_not()
        .and_then(|present| {
            relation_exists_true_relation(present).or_else(|| {
                let (op, relation, bound) = relation_count_bound(present)?;
                (matches!(op, BinOpKind::Gt | BinOpKind::Ne) && bound == 0.into())
                    .then_some(relation)
            })
        })
        .or_else(|| {
            let (op, relation, bound) = relation_count_bound(empty)?;
            (matches!(op, BinOpKind::Eq | BinOpKind::Le) && bound == 0.into()).then_some(relation)
        });
    let (Some(empty), Some((op, relation, bound))) = (empty, relation_count_bound(count)) else {
        return false;
    };
    empty == relation
        && match op {
            BinOpKind::Lt => bound > 0.into(),
            BinOpKind::Le => bound >= 0.into(),
            _ => false,
        }
}

/// A selection of an empty input is empty.
pub(super) fn empty_input_implies_empty_selection(left: &Expr, right: &Expr) -> bool {
    fn empty_relation(expr: &Expr) -> Option<&RelationExpr> {
        let exists = expr.as_not()?;
        let (RelationAggregateKind::Exists, input, Some(value), None) =
            exists.as_relation_aggregate()?
        else {
            return None;
        };
        (value.as_bool() == Some(true)).then_some(input)
    }

    let (Some(source), Some(candidate)) = (empty_relation(left), empty_relation(right)) else {
        return false;
    };
    matches!(candidate, RelationExpr::Select { input, .. } if input.as_ref() == source)
}

pub(super) fn relation_exists_true_relation(expr: &Expr) -> Option<&RelationExpr> {
    let (RelationAggregateKind::Exists, relation, Some(value), None) =
        expr.as_relation_aggregate()?
    else {
        return None;
    };
    (value.as_bool() == Some(true)).then_some(relation)
}
