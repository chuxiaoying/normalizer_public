//! Relation-valued Expr local simplification.
//!
//! RCL lives inside the single math `Expr` IR.  This module only simplifies
//! relation aggregate queries that are already represented as `ExprKind` nodes;
//! it must not introduce parallel Bool/Count expression systems.

use crate::builder;
use crate::domains::relation::RelationExpr;
use crate::expr::{Expr, RelationAggregateKind};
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

/// An existence test and a sum of one per row observe the same cardinality
/// only when they refer to the same relation, including its snapshot and filters.
fn opposite_presence_tests(existence: &Expr, comparison: &Expr) -> bool {
    use crate::BinOpKind::{Eq, Ge, Gt, Le, Lt, Ne};
    let negated = existence.as_not();
    let Some((RelationAggregateKind::Exists, rows, Some(test), None)) =
        negated.unwrap_or(existence).as_relation_aggregate()
    else {
        return false;
    };
    let Some((op, sum, bound)) = comparison.as_binop().and_then(|parts| {
        super::constraint::comparison_literal_rhs(parts, super::constraint::integer_literal)
    }) else {
        return false;
    };
    let Some((RelationAggregateKind::Sum, counted, Some(one), None)) = sum.as_relation_aggregate()
    else {
        return false;
    };
    if rows != counted
        || test.as_bool() != Some(true)
        || one.as_lit() != Some(&crate::Lit::Int(1))
    {
        return false;
    }
    if negated.is_some() {
        (bound == 0.into() && matches!(op, Gt | Ne)) || (bound == 1.into() && op == Ge)
    } else {
        (bound == 0.into() && matches!(op, Eq | Le)) || (bound == 1.into() && op == Lt)
    }
}

fn simplify_presence_pair(expr: &Expr) -> Option<Expr> {
    use crate::BinOpKind::{And, Or};
    let (op @ (And | Or), left, right) = expr.as_binop()? else {
        return None;
    };
    (opposite_presence_tests(left, right) || opposite_presence_tests(right, left))
        .then(|| builder::lit_bool(op == Or))
}

/// Exact cardinality is nonnegative and is zero exactly for an empty relation.
fn rewrite_count_zero_comparison(expr: &Expr) -> Option<Expr> {
    use crate::BinOpKind::*;
    let (op, relation, bound) = relation_count_bound(expr)?;
    if bound != 0.into() {
        return None;
    }
    let exists = || crate::domains::relation::relation_exists(relation.clone());
    Some(match op {
        Eq | Le => builder::not(exists()),
        _ => return None,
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
    let position = builder::row_value(alias);
    if index != &position
        && index
            != &crate::normalize(builder::sub(
                builder::sub(length.clone(), builder::lit_int(1)),
                position,
            ))
    {
        return None;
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
    let output = simplify_presence_pair(expr)
        .or_else(|| rewrite_count_zero_comparison(expr))
        .or_else(|| rewrite_empty_aggregate(expr))
        .or_else(|| rewrite_zero_sum(expr))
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
        RelationExpr::Vector { value, .. } => 1 + value.size(),
        RelationExpr::Select {
            predicate: value,
            input,
        }
        | RelationExpr::Project { value, input, .. } => {
            1 + value.size() + relation_profile_size(input)
        }
        RelationExpr::Distinct(input) => 1 + relation_profile_size(input),
        RelationExpr::ProjectedUnion(columns) => 1 + columns.iter().len(),
        RelationExpr::Grouped(group) => 1 + group.columns().count(),
        RelationExpr::Join { on, filters, .. } => {
            1 + on.size() + filters.iter().map(Expr::size).sum::<usize>()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::relation::{positional, relation_count, relation_nth_value, relation_sum};

    #[test]
    fn presence_complements_require_matching_snapshots_and_unit_weights() {
        use crate::domains::relation::relation_exists;
        let snapshot = |id| RelationExpr::Base {
            name: "orders".into(),
            alias: "o".into(),
            snapshot: Some(id),
        };
        let any = relation_exists(snapshot(1));
        let count_is_zero = |rows, weight| {
            builder::eq(relation_sum(rows, weight), builder::lit_int(0))
        };
        let empty = count_is_zero(snapshot(1), builder::lit_int(1));
        assert_eq!(simplify(&builder::or(empty, any.clone())), builder::lit_bool(true));
        for other in [
            count_is_zero(snapshot(2), builder::lit_int(1)),
            count_is_zero(snapshot(1), builder::row_value("o.amount")),
        ] {
            let predicate = builder::and(any.clone(), other);
            assert_eq!(simplify(&predicate), predicate);
        }
    }

    fn projected_sum(count_source: &str, count_binding: &str) -> Expr {
        let length = relation_count(RelationExpr::base(count_source, count_binding));
        let positions = RelationExpr::vector(positional::indices(length), "i");
        let projection = RelationExpr::RecordProjection {
            source: "orders".into(),
            field: "amount".into(),
        };
        relation_sum(
            positions,
            relation_nth_value(projection, builder::row_value("i")),
        )
    }

    #[test]
    fn projected_sum_requires_matching_source_and_sequence_binding() {
        let input = projected_sum("orders", "value");
        assert_eq!(
            simplify(&input),
            relation_sum(
                RelationExpr::base("orders", "r"),
                builder::row_value("r.amount")
            )
        );

        let other_binding = projected_sum("orders", "other");
        assert_eq!(simplify(&other_binding), other_binding);
        let other_source = projected_sum("customers", "value");
        assert_eq!(simplify(&other_source), other_source);
    }
}
