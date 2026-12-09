//! Relation Calculus domain.
//!
//! This module is intentionally Java-free.  Relation Calculus is not a second scalar/boolean
//! IR: there is only one scalar expression IR in math, [`crate::Expr`].
//! Relation algebra is modelled here as relation-valued structure whose
//! predicates, projections, event payloads, and query results use the existing
//! `Expr` API.
//!
//! Current boundary:
//! - `RelationExpr` is still a relation-valued AST local to this module;
//! - scalar/boolean/count results are existing `Expr` values;
//! - no `BoolExpr`, `CountExpr`, `Predicate`, or scalar `Value` parallel world
//!   is admitted here.

mod order_by;
pub mod positional;
pub use order_by::{order_by, order_components, order_value_components};

use crate::{
    builder,
    expr::{ExprKind, RelationAggregateKind},
    Expr,
};
use crate::{canonical_order_key, DefaultSortContext};

/// Physical table provenance, optionally refined to one acquired snapshot.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TableSource {
    pub name: String,
    pub snapshot: Option<u64>,
}

/// A relation reads one acquired table; a SQL write-column reference need not.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AcquiredTable {
    pub name: String,
    pub snapshot: u64,
}

/// Sources of join rows whose acquisitions have already occurred.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JoinInput {
    Table(AcquiredTable),
    Sequence(String),
    Vector(Expr),
}

/// A projection preserves both its acquired source and the source's domain.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProjectedColumn {
    pub name: String,
    pub alias: String,
    pub origin: BaseOrigin,
    pub value: Expr,
    pub filters: Vec<Expr>,
}

/// Nonempty canonical set of projected source columns with their filters.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProjectedColumns(Vec<ProjectedColumn>);

impl ProjectedColumns {
    pub fn iter(&self) -> impl Iterator<Item = &ProjectedColumn> + ExactSizeIterator {
        self.0.iter()
    }

    pub(crate) fn new(mut columns: Vec<ProjectedColumn>) -> Self {
        for branch in &mut columns {
            branch
                .filters
                .retain(|predicate| predicate.as_bool() != Some(true));
            branch.filters.sort_by_cached_key(|predicate| {
                canonical_order_key(predicate, &DefaultSortContext)
            });
            branch.filters.dedup();
        }
        columns.sort_by_cached_key(|branch| {
            (
                branch.name.clone(),
                branch.origin,
                canonical_order_key(&branch.value, &DefaultSortContext),
                branch
                    .filters
                    .iter()
                    .map(|predicate| canonical_order_key(predicate, &DefaultSortContext))
                    .collect::<Vec<_>>(),
            )
        });
        columns.dedup();
        Self(columns)
    }
}

/// An ordered, nonempty tuple of columns bound to one physical table.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GroupedColumns {
    table: AcquiredTable,
    first: String,
    remaining: Vec<String>,
}

impl GroupedColumns {
    pub fn table(&self) -> &AcquiredTable {
        &self.table
    }

    pub fn columns(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.first.as_str()).chain(self.remaining.iter().map(String::as_str))
    }
}

/// A base relation binds either positions in an acquired sequence or rows
/// from one physical table read, whose identity exists even when rendered inline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BaseOrigin {
    Table(u64),
    Sequence,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RelationExpr {
    Empty,
    Base {
        name: String,
        alias: String,
        origin: BaseOrigin,
    },
    /// A finite ordered relation backed by an immutable vector expression.
    ///
    /// This keeps a materialized vector in the same relation algebra as a
    /// source sequence. Its element expression is evaluated once as the
    /// vector value, while `alias` names the current row item for predicates
    /// and projections.
    Vector {
        value: Expr,
        alias: String,
    },
    Select {
        predicate: Expr,
        input: Box<RelationExpr>,
    },
    Project {
        value: Expr,
        alias: String,
        input: Box<RelationExpr>,
    },
    Distinct(Box<RelationExpr>),
    ProjectedUnion(ProjectedColumns),
    Grouped(GroupedColumns),
    /// Eager projection of a validated integer field path from an ordered record array.
    RecordProjection {
        source: String,
        field: String,
    },
    /// Inner join of two bound relation aliases. Predicates remain separate
    /// so a generic nested SUM cannot masquerade as an authored join.
    Join {
        left: (JoinInput, String),
        right: (JoinInput, String),
        on: Expr,
        filters: Vec<Expr>,
    },
}

const BORROWED_SEQUENCE_BINDER: &str = "value";

impl RelationExpr {
    /// The base form minted for a borrowed sequence, not a physical snapshot.
    pub fn borrowed_sequence(name: impl Into<String>) -> Self {
        Self::base(name, BORROWED_SEQUENCE_BINDER)
    }

    /// Check the whole base form before reusing a borrowed sequence's rows.
    pub fn as_borrowed_sequence(&self) -> Option<(&str, &str)> {
        match self {
            Self::Base {
                name,
                alias,
                origin: BaseOrigin::Sequence,
            } if ({
                normalizer_feedback::expect_condition(alias == BORROWED_SEQUENCE_BINDER, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:161:73");
                true
            }) =>
            {
                Some((name, alias))
            }
            _ => None,
        }
    }

    pub fn base<S1: Into<String>, S2: Into<String>>(name: S1, alias: S2) -> Self {
        Self::Base {
            name: name.into(),
            alias: alias.into(),
            origin: BaseOrigin::Sequence,
        }
    }

    pub fn vector<S: Into<String>>(value: Expr, alias: S) -> Self {
        Self::Vector {
            value,
            alias: alias.into(),
        }
    }

    pub fn select(predicate: Expr, input: RelationExpr) -> Self {
        if predicate.as_bool() == Some(true) {
            return input;
        }
        Self::Select {
            predicate,
            input: Box::new(input),
        }
    }

    pub fn project<S: Into<String>>(value: Expr, alias: S, input: RelationExpr) -> Self {
        Self::Project {
            value,
            alias: alias.into(),
            input: Box::new(input),
        }
    }

    pub fn projected_union(
        first: ProjectedColumn,
        remaining: impl IntoIterator<Item = ProjectedColumn>,
    ) -> Self {
        Self::ProjectedUnion(ProjectedColumns::new(
            std::iter::once(first).chain(remaining).collect(),
        ))
    }

    pub fn grouped(table: AcquiredTable, first: String, remaining: Vec<String>) -> Self {
        Self::Grouped(GroupedColumns {
            table,
            first,
            remaining,
        })
    }

    /// Visit the identities of concrete table reads carried by this relation.
    /// Child scalar expressions are visited separately by Expr's walker.
    pub fn visit_acquisitions(&self, visit: &mut impl FnMut(u64)) {
        match self {
            Self::Base {
                origin: BaseOrigin::Table(id),
                ..
            } => visit(*id),
            Self::Select { input, .. } | Self::Project { input, .. } | Self::Distinct(input) => {
                input.visit_acquisitions(visit)
            }
            Self::ProjectedUnion(columns) => columns.iter().for_each(|branch| {
                if let BaseOrigin::Table(id) = branch.origin {
                    visit(id);
                }
            }),
            Self::Grouped(group) => visit(group.table().snapshot),
            Self::Join { left, right, .. } => {
                for (table, _) in [left, right] {
                    if let JoinInput::Table(table) = table {
                        visit(table.snapshot);
                    }
                }
            }
            _ => {}
        }
    }

    pub fn distinct(input: RelationExpr) -> Self {
        Self::Distinct(Box::new(input))
    }
}

fn rewrite_relation(expr: &RelationExpr) -> Option<RelationExpr> {
    match expr {
        RelationExpr::Select { predicate, input } => {
            // Both predicates are pure and refer to the same row binding.
            if let RelationExpr::Select {
                predicate: inner,
                input: source,
            } = input.as_ref()
            {
                return Some(RelationExpr::Select {
                    predicate: builder::and(inner.clone(), predicate.clone()),
                    input: source.clone(),
                });
            }
            match (predicate.as_bool(), input.as_ref()) {
                (Some(false), _) | (_, RelationExpr::Empty) => Some(RelationExpr::Empty),
                _ => None,
            }
        }
        // Sorting changes only the order of extant rows. Its typed
        // key expressions are not evaluated for an empty row domain.
        RelationExpr::Vector { .. }
            if order_components(expr)
                .is_some_and(|(source, _)| matches!(source, RelationExpr::Empty)) =>
        {
            Some(RelationExpr::Empty)
        }
        // Duplicate elimination cannot add a row.
        RelationExpr::Distinct(input) if matches!(input.as_ref(), RelationExpr::Empty) => {
            Some(RelationExpr::Empty)
        }
        _ => None,
    }
}

pub fn normalize_relation(expr: RelationExpr) -> RelationExpr {
    let mut current = normalize_relation_children(expr);
    while let Some(next) = rewrite_relation(&current) {
        current = normalize_relation_children(next);
    }
    current
}

fn normalize_relation_children(expr: RelationExpr) -> RelationExpr {
    match expr {
        RelationExpr::Select { predicate, input } => RelationExpr::Select {
            predicate: crate::normalize(predicate),
            input: Box::new(normalize_relation(*input)),
        },
        RelationExpr::Project {
            value,
            alias,
            input,
        } => RelationExpr::Project {
            value,
            alias,
            input: Box::new(normalize_relation(*input)),
        },
        RelationExpr::Distinct(input) => {
            RelationExpr::Distinct(Box::new(normalize_relation(*input)))
        }
        RelationExpr::Vector { value, alias } => RelationExpr::Vector {
            value: crate::normalize(value),
            alias,
        },
        RelationExpr::Join {
            left,
            right,
            on,
            filters,
        } => {
            let on = crate::normalize(on);
            let where_all = crate::normalize(
                filters
                    .into_iter()
                    .fold(builder::lit_bool(true), builder::and),
            );
            if crate::normalize(builder::and(on.clone(), where_all.clone())).as_bool()
                == Some(false)
            {
                return RelationExpr::Empty;
            }
            let mut on_terms = std::collections::HashSet::new();
            on.for_each_conjunct(|term| {
                on_terms.insert(term);
            });
            let mut filters = Vec::new();
            where_all.for_each_conjunct(|term| {
                if term.as_bool() != Some(true) && !on_terms.contains(term) {
                    filters.push(term.clone());
                }
            });
            RelationExpr::Join {
                left,
                right,
                on,
                filters,
            }
        }
        leaf @ (RelationExpr::Empty
        | RelationExpr::Base { .. }
        | RelationExpr::ProjectedUnion(_)
        | RelationExpr::Grouped(_)
        | RelationExpr::RecordProjection { .. }) => leaf,
    }
}

fn closed_table_aggregate(value: &Expr) -> bool {
    let Some((_, mut input, select, None)) = value.as_relation_aggregate() else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:362:81", None, None)
    };
    let mut expressions: Vec<_> = select.into_iter().collect();
    loop {
        match input {
            RelationExpr::Select { predicate, input: source } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:368:66", None, None) }
            RelationExpr::Distinct(source) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:372:47", None, None),
            _ => break,
        }
    }
    let RelationExpr::Base {
        name,
        alias,
        origin: BaseOrigin::Table(snapshot),
    } = input
    else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:381:10", None, None)
    };

    expressions.into_iter().all(|expression| {
        let mut closed = true;
        expression.walk_pruned(&mut |operand| {
            match operand.kind() {
                ExprKind::RowValue { alias: path, sql, .. } => {
                    closed &= sql.as_ref().is_some_and(|column| {
                        ({ normalizer_feedback::expect_condition(column.table.name == *name, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:391:25"); true })
                            && ({ if column.table.snapshot == Some(*snapshot) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:392:32", None, None) } })
                            && ({ normalizer_feedback::expect_condition(column.row_slot == 0, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:393:32"); true })
                            && path.strip_prefix(alias)
                                .and_then(|suffix| suffix.strip_prefix('.'))
                                == Some(column.column.as_str())
                    });
                }
                ExprKind::RelationAggregate { .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:399:55", None, None) }
                ExprKind::Relation(_) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:403:42", None, None),
                _ => {}
            }
            closed
        });
        closed
    })
}

/// Rebind the input row of a scalar expression to its inner-join slot.
/// Each closed aggregate retains its own row binding and snapshot.
pub fn rebind_join_predicate(
    value: &Expr,
    table: Option<&TableSource>,
    original_alias: &str,
    row_slot: usize,
    alias: &str,
) -> Option<Expr> {
    Some(match value.kind() {
        ExprKind::RowValue {
            sql: Some(column), ..
        } if table == Some(&column.table) && column.row_slot == 0 => builder::sql_column(
            alias,
            column.table.clone(),
            row_slot,
            &column.column,
            column.scalar_type,
        ),
        ExprKind::RowValue {
            alias: original,
            acquired_number,
            acquired_text_nullable,
            sql: None,
        } if table.is_none() => {
            let suffix = original.strip_prefix(original_alias)?;
            if !suffix.is_empty() && !suffix.starts_with('.') {
                return None;
            }
            Expr::new(ExprKind::RowValue {
                alias: format!("{alias}{suffix}"),
                acquired_number: *acquired_number,
                acquired_text_nullable: *acquired_text_nullable,
                sql: None,
            })
        }
        ExprKind::Lit(_) | ExprKind::SymVar { .. } => value.clone(),
        ExprKind::RelationAggregate { .. }
            if ({
                normalizer_feedback::expect_condition(closed_table_aggregate(value), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/relation/mod.rs:427:47");
                true
            }) =>
        {
            value.clone()
        }
        ExprKind::BinOp { op, left, right } => builder::binop_public(
            *op,
            rebind_join_predicate(left, table, original_alias, row_slot, alias)?,
            rebind_join_predicate(right, table, original_alias, row_slot, alias)?,
        ),
        _ => return None,
    })
}

/// Wrap a relation-valued Relation Calculus expression into the single math Expr IR.
pub fn relation_expr(relation: RelationExpr) -> Expr {
    Expr::new(ExprKind::Relation(Box::new(relation)))
}

/// Construct Exists(relation) as a structured aggregate inside the existing
/// math `Expr` IR.
///
/// The `select_expr = true` payload is part of the aggregate representation; it
/// is not a resurrected BoolExpr side language.
pub fn relation_exists(relation: RelationExpr) -> Expr {
    Expr::new(ExprKind::RelationAggregate {
        kind: RelationAggregateKind::Exists,
        relation: Box::new(relation),
        select_expr: Some(builder::lit_bool(true)),
        default_expr: None,
    })
}

/// Construct Count(relation) as a structured aggregate inside the existing
/// math `Expr` IR.
pub fn relation_count(relation: RelationExpr) -> Expr {
    Expr::new(ExprKind::RelationAggregate {
        kind: RelationAggregateKind::Count,
        relation: Box::new(relation),
        select_expr: None,
        default_expr: None,
    })
}

/// Count the values of a total non-null projection; callers certify this
/// domain rather than assuming SQL COUNT(expr) equals cardinality on nulls.
pub fn relation_count_nonnull(relation: RelationExpr, value: Expr) -> Expr {
    Expr::new(ExprKind::RelationAggregate {
        kind: RelationAggregateKind::Count,
        relation: Box::new(relation),
        select_expr: Some(value),
        default_expr: None,
    })
}

/// Construct projected Count(Distinct(...)) as a structured aggregate.
///
/// `distinct_expr` is an ordinary math `Expr` projection.  This helper denotes
/// projected distinct count, rather than distinctness of complete rows.
pub fn relation_count_distinct(relation: RelationExpr, distinct_expr: Expr) -> Expr {
    Expr::new(ExprKind::RelationAggregate {
        kind: RelationAggregateKind::Count,
        relation: Box::new(RelationExpr::distinct(relation)),
        select_expr: Some(distinct_expr),
        default_expr: None,
    })
}

/// Construct FirstValue(value) over a structured relation.
///
/// The selected value and default are ordinary math Expr nodes;
/// no string SQL side language is introduced here.
pub fn relation_first_value(relation: RelationExpr, value: Expr, default: Expr) -> Expr {
    Expr::new(ExprKind::RelationAggregate {
        kind: RelationAggregateKind::FirstValue,
        relation: Box::new(relation),
        select_expr: Some(value),
        default_expr: Some(default),
    })
}

/// Construct NthValue(index) over an ordered-list relation, with implicit
/// null for an absent row. An explicit default belongs to FirstValue.
///
/// `index` is an ordinary math Expr.  The relation must denote OrderedList
/// semantics at the executor/runtime boundary; math keeps this Java-free and
/// only provides the ordered-list query form.
pub fn relation_nth_value(relation: RelationExpr, index: Expr) -> Expr {
    Expr::new(ExprKind::RelationAggregate {
        kind: RelationAggregateKind::NthValue,
        relation: Box::new(relation),
        select_expr: Some(index),
        default_expr: None,
    })
}

/// Construct Sum(value) over a structured relation.
///
/// This is the Relation Calculus query form used when row-scope loop execution proves that
/// each matching row contributes a scalar value to an accumulator.  The selected
/// value is an ordinary math Expr over the relation row; no Java loop-shape
/// pattern language is introduced here.
pub fn relation_sum(relation: RelationExpr, value: Expr) -> Expr {
    Expr::new(ExprKind::RelationAggregate {
        kind: RelationAggregateKind::Sum,
        relation: Box::new(relation),
        select_expr: Some(value),
        default_expr: None,
    })
}
