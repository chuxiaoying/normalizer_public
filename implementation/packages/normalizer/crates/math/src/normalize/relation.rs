//! Relation-valued Expr local simplification.
//!
//! RCL lives inside the single math `Expr` IR.  This module only simplifies
//! relation aggregate queries that are already represented as `ExprKind` nodes;
//! it must not introduce parallel Bool/Count expression systems.

use crate::builder;
use crate::domains::relation::RelationExpr;
use crate::expr::{Expr, RelationAggregateKind};
use normalizer_feedback::{raise, PanicKind::Unexpected};
use std::time::Instant;

/// Admit only a bare Count with an exact integer bound. Both source
/// orientations share the comparison owner and cannot certify projections.
pub(super) fn relation_count_bound(
    expr: &Expr,
) -> Option<(crate::BinOpKind, &RelationExpr, crate::Integer)> {
    let (op, count, bound) = super::constraint::comparison_literal_rhs(
        expr.as_binop()?,
        super::constraint::integer_literal,
    )?;
    let (RelationAggregateKind::Count, relation, None, None) = count.as_relation_aggregate()?
    else {
        return None;
    };
    Some((op, relation, bound))
}

pub(super) fn sum_comparison(
    expr: &Expr,
) -> Option<(
    crate::expr::Comparison,
    &RelationExpr,
    &Expr,
    crate::Integer,
)> {
    let (op, left, right) = expr.as_binop()?;
    let (op, subject, bound) = super::constraint::align_comparison_literal(
        op.comparison()?,
        left,
        right,
        super::constraint::integer_literal,
    )?;
    let (RelationAggregateKind::Sum, rows, Some(term), None) = subject.as_relation_aggregate()?
    else {
        return None;
    };
    Some((op, rows, term, bound))
}

/// SUM(1) counts rows. Its nonnegative integer range separates zero
/// from every positive count only at these exact comparison boundaries.
pub(super) fn sum_one_presence(expr: &Expr) -> Option<(&RelationExpr, bool)> {
    use crate::expr::Comparison::{Ge, Lt};
    let (op, rows, term, bound) = sum_comparison(expr)?;
    let boundary = if matches!(op, Lt | Ge) { 1 } else { 0 };
    (term.as_lit() == Some(&crate::Lit::Int(1)) && bound == boundary.into())
        .then(|| (rows, op.test()(&1.into(), &bound)))
}

/// Exact cardinality is nonnegative and is zero exactly for an empty relation.
fn rewrite_count_zero_comparison(expr: &Expr) -> Option<Expr> {
    use crate::BinOpKind::*;
    let (op, relation, bound) = relation_count_bound(expr)?;
    if bound != 0.into() {
        return None;
    }
    if matches!(
        relation,
        RelationExpr::Base {
            origin: crate::domains::relation::BaseOrigin::Sequence,
            ..
        }
    ) {
        let count = crate::domains::relation::relation_count(relation.clone());
        let zero = builder::lit_int(0);
        let canonical = match op {
            Eq | Le => builder::eq(zero, count),
            Ne | Gt => builder::lt(zero, count),
            _ => return None,
        };
        return (canonical != *expr).then_some(canonical);
    }
    let exists = || crate::domains::relation::relation_exists(relation.clone());
    Some(match op {
        Eq | Le => builder::not(exists()),
        _ => return None,
    })
}

/// A bare acquired sequence needs no predicate to establish its length.
/// Make existence use the same actual IR as its explicit length comparison
/// before selecting a CASE form, never while building a comparison key.
fn rewrite_bare_sequence_existence(expr: &Expr) -> Option<Expr> {
    let negated = expr.as_not();
    let (RelationAggregateKind::Exists, relation, _, _) =
        negated.unwrap_or(expr).as_relation_aggregate()?
    else {
        return None;
    };
    if !matches!(
        relation,
        RelationExpr::Base {
            origin: crate::domains::relation::BaseOrigin::Sequence,
            ..
        }
    ) {
        return None;
    }
    let count = crate::domains::relation::relation_count(relation.clone());
    let zero = builder::lit_int(0);
    Some(if negated.is_some() {
        builder::eq(zero, count)
    } else {
        builder::lt(zero, count)
    })
}

/// An empty relation has no rows to count, sum, test, or select.
fn rewrite_empty_aggregate(expr: &Expr) -> Option<Expr> {
    use RelationAggregateKind::*;
    let (kind, RelationExpr::Empty, _, default) = expr.as_relation_aggregate()? else {
        return None;
    };
    match kind {
        Count | Sum => Some(builder::lit_int(0)),
        Exists => Some(builder::lit_bool(false)),
        // A positional read has no explicit fallback; FIRST carries its declared default.
        FirstValue | NthValue => default.cloned(),
    }
}

/// Each contributing row is exactly zero, and the sum's empty identity is
/// zero too. Acquisitions remain owned by the execution layer, not the sum.
fn rewrite_zero_sum(expr: &Expr) -> Option<Expr> {
    let (RelationAggregateKind::Sum, _, Some(value), None) = expr.as_relation_aggregate()? else {
        return None;
    };
    (value.as_lit() == Some(&crate::Lit::Int(0))).then(|| builder::lit_int(0))
}

/// A full, proved ordered projection reads each source position once.
/// SUM over that footprint may use its original row binder, even if the
/// source used reverse positions. Reject predicates that still observe a
/// position (rather than its acquired scalar value).
fn rewrite_full_projected_sum(expr: &Expr) -> Option<Expr> {
    use crate::domains::relation::{positional::range_bounds, relation_sum};
    use crate::expr::RelationAggregateKind::{Count, NthValue, Sum};
    let (Sum, domain, Some(selected), None) = expr.as_relation_aggregate()? else {
        return None;
    };
    let (NthValue, RelationExpr::RecordProjection { source, field }, Some(index), None) =
        selected.as_relation_aggregate()?
    else {
        return None;
    };
    let mut filters = Vec::new();
    let mut positions = domain;
    while let RelationExpr::Select { input, predicate } = positions {
        filters.push(predicate);
        positions = input;
    }
    let RelationExpr::Vector { value, alias } = positions else {
        return None;
    };
    let (None, length) = range_bounds(value)? else {
        return None;
    };
    let (Count, counted, None, None) = length.as_relation_aggregate()? else {
        return None;
    };
    let (name, _) = counted.as_borrowed_sequence()?;
    if name != source {
        return None;
    }
    // Compare with the actual bound index, retaining its acquired numeric domain.
    let mut position = None;
    index.walk(&mut |part| {
        if part.as_row_value() == Some(alias) {
            position = Some(part.clone());
        }
    });
    let position = position?;
    if index != &position
        && ({
            normalizer_feedback::expect_condition(index
            != &crate::normalize(builder::sub(
                builder::sub(length.clone(), builder::lit_int(1)),
                position,
            )), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/relation.rs:132:12");
            false
        })
    {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/relation.rs:137:5", None, None)
    }

    fn rebind(predicate: &Expr, index_read: &Expr, row_read: &Expr) -> Option<Expr> {
        if predicate == index_read {
            return Some(row_read.clone());
        }
        if predicate.as_lit().is_some()
            || matches!(
                predicate.as_sym_var(),
                Some(crate::SymVarOrigin::Parameter { .. })
            )
        {
            return Some(predicate.clone());
        }
        if let Some(test) = predicate.as_not() {
            return Some(builder::not(rebind(test, index_read, row_read)?));
        }
        let (op, left, right) = predicate.as_binop()?;
        Some(builder::binop_public(
            op,
            rebind(left, index_read, row_read)?,
            rebind(right, index_read, row_read)?,
        ))
    }

    let row = builder::row_value(format!("r.{field}"));
    let mut input = RelationExpr::base(source, "r");
    for predicate in filters.into_iter().rev() {
        input = RelationExpr::select(rebind(predicate, selected, &row)?, input);
    }
    Some(relation_sum(input, row))
}

/// FIRST returns the same already bound value on either cardinality.
fn rewrite_invariant_first(expr: &Expr) -> Option<Expr> {
    let (RelationAggregateKind::FirstValue, _, Some(value), Some(fallback)) =
        expr.as_relation_aggregate()?
    else {
        return None;
    };
    (value == fallback && (({ normalizer_feedback::expect_condition(value.as_lit().is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/relation.rs:179:28"); false }) || value.as_sym_var().is_some()))
        .then(|| value.clone())
}

/// The zero/null ordered-row observation has one representative: FIRST of
/// that same row. NthValue's constructor requires OrderedList semantics at
/// its host; this rewrite neither invents order nor changes the relation.
/// Only layouts with a certified single output binder are admitted here.
fn rewrite_index_zero_as_first(expr: &Expr) -> Option<Expr> {
    // A bare base is the only admitted layout with a certified output binder.
    let (
        RelationAggregateKind::NthValue,
        relation @ RelationExpr::Base { alias, .. },
        Some(index),
        _,
    ) = expr.as_relation_aggregate()?
    else {
        return None;
    };
    if !matches!(index.as_lit(), Some(crate::Lit::Int(0))) {
        return None;
    }
    Some(crate::domains::relation::relation_first_value(
        relation.clone(),
        builder::row_value(alias),
        builder::lit_null(),
    ))
}

/// Apply local relation-query rewrite rules at the Expr layer.
///
/// These rules operate over structured `RelationExpr` aggregate nodes; the
/// surrounding arithmetic/boolean structure remains the existing math `Expr`
/// language.
pub(crate) fn simplify(expr: &Expr) -> Expr {
    let profile = if crate::profile::enabled() {
        expr.as_relation_aggregate()
            .map(|(_, relation, _, _)| (relation_profile_size(relation), Instant::now()))
    } else {
        None
    };
    let output = rewrite_bare_sequence_existence(expr)
        .or_else(|| rewrite_count_zero_comparison(expr))
        .or_else(|| rewrite_empty_aggregate(expr))
        .or_else(|| rewrite_zero_sum(expr))
        .or_else(|| rewrite_invariant_first(expr))
        .or_else(|| rewrite_full_projected_sum(expr))
        .or_else(|| rewrite_index_zero_as_first(expr))
        .unwrap_or_else(|| expr.clone());
    if let Some((input_size, start)) = profile {
        let output_size = output
            .as_relation_aggregate()
            .map_or(0, |(_, relation, _, _)| relation_profile_size(relation));
        let skip_reason = (output == *expr).then_some("no_rewrite");
        crate::profile::rule_event(
            "math.relation.scope",
            input_size,
            output_size,
            start.elapsed().as_micros(),
            skip_reason,
        );
    }
    output
}

fn relation_profile_size(relation: &RelationExpr) -> usize {
    match relation {
        RelationExpr::Empty | RelationExpr::Base { .. } | RelationExpr::RecordProjection { .. } => {
            1
        }
        RelationExpr::Vector { value, .. } => raise(
            Unexpected,
            "coverage blind spot: math/src/normalize/relation.rs:205:1",
            None,
            None,
        ),
        RelationExpr::Project { value, input, .. } => raise(
            Unexpected,
            "coverage blind spot: math/src/normalize/relation.rs:210:1",
            None,
            None,
        ),
        RelationExpr::Select {
            predicate: value,
            input,
        } => raise(
            Unexpected,
            "coverage blind spot: math/src/normalize/relation.rs:211:1",
            None,
            None,
        ),
        RelationExpr::Distinct(input) => 1 + relation_profile_size(input),
        RelationExpr::ProjectedUnion(columns) => 1 + columns.iter().len(),
        RelationExpr::Grouped(group) => 1 + group.columns().count(),
        RelationExpr::Join {
            left,
            right,
            on,
            filters,
        } => {
            use crate::domains::relation::JoinInput;
            let inputs = [left, right]
                .into_iter()
                .map(|(source, _)| match source {
                    JoinInput::Vector(value) => value.size(),
                    JoinInput::Table(_) | JoinInput::Sequence(_) => 0,
                })
                .sum::<usize>();
            1 + inputs + on.size() + filters.iter().map(Expr::size).sum::<usize>()
        }
    }
}
