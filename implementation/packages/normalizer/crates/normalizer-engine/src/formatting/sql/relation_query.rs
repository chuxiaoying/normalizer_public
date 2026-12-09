//! Business SELECT output for native relational aggregates.

use math::{
    domains::relation::{self as r, RelationExpr},
    BinOpKind, Expr,
};
use normalizer_feedback::{raise, PanicKind::Unexpected};

fn predicate_text(expr: &Expr, ctx: &mut crate::FormatCtx) -> String {
    // SQL NULL spelling is a rendering rule, not an operand priority.
    if let Some((op @ (BinOpKind::Eq | BinOpKind::Ne), left, right)) = expr.as_binop() {
        let row = if right.is_null() {
            left.as_row_value()
        } else if left.is_null() {
            right.as_row_value()
        } else {
            None
        };
        if let Some(row) = row {
            let test = if op == BinOpKind::Eq {
                "IS NULL"
            } else {
                "IS NOT NULL"
            };
            return format!("{} {test}", ctx.projected_column_label(row));
        }
    }
    let prior = std::mem::replace(&mut ctx.relation_predicate, true);
    let rendered = crate::format_expr_with_ctx(expr, ctx);
    ctx.relation_predicate = prior;
    rendered
}

fn sort_predicates(predicates: &mut Vec<&Expr>, ctx: &crate::FormatCtx) {
    let public = ctx.bound_order();
    predicates.sort_by_cached_key(|expr| math::canonical_order_key(expr, &public));
}

fn relation_name<'a>(
    physical: &'a str,
    snapshot: u64,
    ctx: &'a crate::FormatCtx,
) -> Option<&'a str> {
    if ctx.is_inline_table_acquisition(snapshot) {
        Some(physical)
    } else {
        ctx.acquisition_name(snapshot)
    }
}

fn table_reference(physical: &str, snapshot: u64, ctx: &crate::FormatCtx) -> Option<String> {
    let relation = relation_name(physical, snapshot, ctx)?;
    Some(if !ctx.is_inline_table_acquisition(snapshot) {
        if ctx.is_multi_table_acquisition(snapshot) {
            format!("{relation}.{physical}")
        } else {
            format!("{relation} AS {physical}")
        }
    } else {
        physical.into()
    })
}

#[derive(Clone, Copy)]
pub(super) enum QueryPosition {
    Root,
    ScalarOperand,
}

pub(super) fn render(
    expr: &Expr,
    ctx: &mut crate::FormatCtx,
    position: QueryPosition,
) -> Option<String> {
    render_aggregate(expr, ctx, false, position)
}

pub(super) fn render_empty_test(expr: &Expr, ctx: &mut crate::FormatCtx) -> Option<String> {
    let (kind, _, _, _) = expr.as_relation_aggregate()?;
    (kind == math::RelationAggregateKind::Exists)
        .then(|| render_aggregate(expr, ctx, true, QueryPosition::Root))?
}

// The PERS relation contract expresses presence by testing the exact
// count of the already acquired, filtered rows. The internal existence
// proof does not create a second output operator or another table read.
fn presence_test(clauses: &str, empty: bool) -> String {
    let comparison = if empty { "==" } else { "<" };
    format!("0 {comparison} COALESCE(SUM(SELECT 1 {clauses}), 0)")
}

fn render_aggregate(
    expr: &Expr,
    ctx: &mut crate::FormatCtx,
    empty: bool,
    position: QueryPosition,
) -> Option<String> {
    use math::domains::relation::BaseOrigin;
    let (kind, mut relation, mut value, default) = expr.as_relation_aggregate()?;
    let mut nth = None;
    if kind == math::RelationAggregateKind::NthValue {
        let index = crate::format_expr_with_ctx(value?, ctx);
        match relation {
            RelationExpr::RecordProjection { source, field } => {
                return Some(format!("(SELECT r.{field} FROM {source} AS r)[{index}]"))
            }
            RelationExpr::Project {
                value: projection,
                input,
                alias,
            } => {
                {
                    normalizer_feedback::expect_condition(
                        alias == "value",
                        true,
                        "unobserved condition R233",
                    );
                    normalizer_feedback::expect_condition(
                        r::order_components(input).is_some(),
                        true,
                        "unobserved condition R234",
                    );
                };
                relation = input;
                value = Some(projection);
                nth = Some(index);
            }
            _ => raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/formatting/sql/relation_query.rs:98:1",
                None,
                None,
            ),
        }
    }
    if let RelationExpr::ProjectedUnion(branches) = relation {
        let distinct = if branches.iter().len() == 1 {
            "DISTINCT "
        } else {
            ""
        };
        let selection = branches
            .iter()
            .map(|branch| {
                let from = match branch.origin {
                    BaseOrigin::Table(snapshot) => table_reference(&branch.name, snapshot, ctx)?,
                    BaseOrigin::Sequence => {
                        let name = super::array_name(&branch.name, ctx);
                        if branches.iter().any(|peer| {
                            peer.name == branch.name && peer.origin != BaseOrigin::Sequence
                        }) && ({
                            if !name.starts_with("P.") {
                                true
                            } else {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFB relation_query:162:31:162:54:F",
                                    None,
                                    None,
                                )
                            }
                        }) {
                            format!("P.{name}")
                        } else {
                            name
                        }
                    }
                };
                let previous = ctx.projected_table.replace(branch.alias.clone());
                let alias = format!("{}.", branch.alias);
                let column = branch
                    .value
                    .as_row_value()
                    .and_then(|path| path.strip_prefix(&alias));
                let projection = column
                    .map(str::to_owned)
                    .unwrap_or_else(|| crate::format_expr_with_ctx(&branch.value, ctx));
                let mut filters: Vec<_> = branch.filters.iter().collect();
                sort_predicates(&mut filters, ctx);
                let mut qualifier_needed = false;
                for value in filters
                    .iter()
                    .copied()
                    .chain(column.is_none().then_some(&branch.value))
                {
                    value.walk(&mut |node| {
                        qualifier_needed |= node.as_row_value().is_some_and(|path| {
                            path.starts_with(&alias) && ctx.projected_column_label(path) == path
                        });
                    });
                }
                let predicates: Vec<_> = filters
                    .into_iter()
                    .map(|filter| predicate_text(filter, ctx))
                    .collect();
                ctx.projected_table = previous;
                let from = if branch.origin == BaseOrigin::Sequence && qualifier_needed {
                    format!("{from} AS {}", branch.alias)
                } else {
                    from
                };
                let mut sql = format!("  SELECT {distinct}{projection} FROM {from}");
                if !predicates.is_empty() {
                    sql.push_str(" WHERE ");
                    sql.push_str(&predicates.join(" AND "));
                }
                Some(sql)
            })
            .collect::<Option<Vec<_>>>()?
            .join("\n  UNION\n");
        // The union has already removed duplicate projection values. Count
        // its surviving rows regardless of the projected value's type.
        let count = format!("COALESCE(SUM(SELECT 1 FROM (\n{selection}\n) AS u), 0)");
        return Some(if kind == math::RelationAggregateKind::Exists {
            let comparison = if empty { "==" } else { "<" };
            format!("0 {comparison} {count}")
        } else {
            count
        });
    }

    let one = math::builder::lit_int(1);
    let value = if kind == math::RelationAggregateKind::Exists {
        &one
    } else {
        value?
    };
    if kind == math::RelationAggregateKind::Sum {
        if value == &one {
            if let RelationExpr::Grouped(group) = relation {
                let source = group.table();
                let table = &source.name;
                let from = table_reference(table, source.snapshot, ctx)?;
                let keys = group
                    .columns()
                    .map(|column| format!("{table}.{column}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                return Some(format!("COALESCE(\n  SUM(\n    SELECT 1\n    FROM (\n      SELECT {keys}\n      FROM {from}\n      GROUP BY {keys}\n    ) AS groups\n  ),\n  0\n)"));
            }
        }
        if let RelationExpr::Join {
            left,
            right,
            on,
            filters,
        } = relation
        {
            let ((left, left_alias), (right, right_alias)) = (left, right);
            let render_side = |input: &r::JoinInput,
                               ctx: &mut crate::FormatCtx|
             -> Option<String> {
                match input {
                    r::JoinInput::Table(table) => {
                        relation_name(&table.name, table.snapshot, ctx).map(str::to_owned)
                    }
                    r::JoinInput::Sequence(name) => Some(super::array_name(name, ctx).to_owned()),
                    r::JoinInput::Vector(value) => Some(crate::format_expr_with_ctx(value, ctx)),
                }
            };
            let left = render_side(left, ctx)?;
            let right = render_side(right, ctx)?;
            let on = predicate_text(on, ctx);
            let mut filters = filters.iter().collect::<Vec<_>>();
            sort_predicates(&mut filters, ctx);
            let mut out = format!("COALESCE(\n  SUM(\n    SELECT 1\n    FROM {left} AS {left_alias}\n    JOIN {right} AS {right_alias} ON {on}");
            for (i, f) in filters.into_iter().enumerate() {
                out.push_str(if i == 0 {
                    "\n    WHERE "
                } else {
                    "\n      AND "
                });
                out.push_str(&predicate_text(f, ctx));
            }
            out.push_str("\n  ),\n  0\n)");
            return Some(out);
        }
    }
    let (mut input, keys) = r::order_components(relation).unwrap_or((relation, &[]));
    let distinct = match input {
        RelationExpr::Distinct(inner) => {
            normalizer_feedback::expect_condition(
                (kind == math::RelationAggregateKind::Count),
                true,
                "unobserved condition R235",
            );
            {
                input = inner;
                true
            }
        }
        _ => false,
    };
    let mut predicates = Vec::new();
    while let RelationExpr::Select {
        predicate,
        input: inner,
    } = input
    {
        predicate.for_each_conjunct(|term| predicates.push(term));
        input = inner;
    }
    let scalar_array = match input {
        RelationExpr::Base {
            name,
            origin: BaseOrigin::Sequence,
            ..
        } if ctx.scalar_arrays.contains(name) => Some(name),
        _ => None,
    };
    // Never convert the math layer's ordered first/null observation back
    // to an index. Explicit non-null fallbacks remain a separate contract.
    if let Some(name) = scalar_array.filter(|_| {
        kind == math::RelationAggregateKind::FirstValue
            && ({ normalizer_feedback::expect_condition(predicates.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/relation_query.rs:250:16"); true })
            && ({ normalizer_feedback::expect_condition(keys.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/relation_query.rs:251:16"); true })
            && value.as_row_value() == Some("value")
    }) {
        let array = super::array_name(name, ctx).to_owned();
        let default = default?;
        if default.is_null() {
            return Some(format!("FIRST(value FROM {array})"));
        }
        let empty = crate::format_expr_with_ctx(default, ctx);
        return Some(format!(
            "CASE WHEN 0 == N.length({array}) THEN {empty} ELSE FIRST(value FROM {array}) END"
        ));
    }
    let record_array = matches!(input, RelationExpr::Base { name, origin: BaseOrigin::Sequence, .. } if ctx.record_arrays.contains(name));
    let nested = matches!(input, RelationExpr::Base {name, origin: BaseOrigin::Sequence, ..} if ctx.nested_arrays.contains(name));
    let correlated =
        matches!(input, RelationExpr::Vector {value, ..} if value.as_row_value().is_some());
    // Direct scalar vectors use the same implicit element name as
    // parameter sequences. A correlated vector owns an explicit row slot.
    let scalar_vector = matches!(input, RelationExpr::Vector { value, alias }
        if value.as_row_value().is_none() && alias.trim_end_matches('_') == "value");
    let finite_indices = r::positional::integer_domain(input).map(|domain| domain.alias);
    let from = match input {
        RelationExpr::Base {
            name,
            alias,
            origin: BaseOrigin::Sequence,
        } if record_array || nested => format!("{name} AS {alias}"),
        RelationExpr::Base { name, .. } if scalar_array.is_some() => {
            super::array_name(name, ctx).to_owned()
        }
        RelationExpr::Base { name, origin: BaseOrigin::Table(snapshot), .. } => table_reference(name, *snapshot, ctx)?,
        RelationExpr::Vector { value, alias } if scalar_vector && ({ normalizer_feedback::expect_condition(alias == "value", true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/relation_query.rs:284:67"); true }) => {
            crate::format_expr_with_ctx(value, ctx)
        }
        RelationExpr::Vector { value, alias } => {
            format!("{} AS {alias}", crate::format_expr_with_ctx(value, ctx))
        }
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/relation_query.rs:290:14", None, None),
    };
    let fmt = |e: &Expr, ctx: &mut crate::FormatCtx| {
        if let Some(path) = e.as_row_value() {
            return path.to_owned();
        }
        crate::format_expr_with_ctx(e, ctx)
    };
    sort_predicates(&mut predicates, ctx);
    let projection = fmt(value, ctx);
    let mut clauses = vec![format!("FROM {from}")];
    let inline_body = |clauses: &[String]| {
        clauses
            .iter()
            .map(|part| part.trim_start())
            .collect::<Vec<_>>()
            .join(" ")
    };
    for (i, p) in predicates.iter().enumerate() {
        clauses.push(format!(
            "{} {}",
            if i == 0 { "WHERE" } else { "  AND" },
            predicate_text(p, ctx)
        ))
    }
    let nullable_first = kind == math::RelationAggregateKind::FirstValue
        && value.text_value_nullable() == Some(true)
        && default.is_some_and(|fallback| !fallback.is_null());
    let presence = nullable_first.then(|| presence_test(&inline_body(&clauses), false));
    if !keys.is_empty() {
        clauses.push(format!(
            "ORDER BY {}",
            keys.iter()
                .map(|k| fmt(k, ctx))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
    if kind == math::RelationAggregateKind::FirstValue && keys.is_empty() {
        if let Some(index) = finite_indices {
            clauses.push(format!("ORDER BY {index}"));
        }
    }
    if let Some(index) = nth {
        return Some(format!(
            "(SELECT {projection} {})[{index}]",
            inline_body(&clauses)
        ));
    }
    if (scalar_array.is_some() || record_array || matches!(input, RelationExpr::Vector { .. }))
        && kind == math::RelationAggregateKind::Count
    {
        let prefix = if distinct { "DISTINCT " } else { "" };
        return Some(format!(
            "COUNT({prefix}{projection} {})",
            inline_body(&clauses)
        ));
    }
    if kind == math::RelationAggregateKind::Count
        && matches!(input, RelationExpr::Base { .. })
        && ({
            normalizer_feedback::expect_condition(!nested, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/relation_query.rs:350:12");
            true
        })
    {
        let prefix = if distinct { "DISTINCT " } else { "" };
        let query = format!(
            "SELECT COUNT({prefix}{projection}) {}",
            inline_body(&clauses)
        );
        return Some(match position {
            QueryPosition::Root => query,
            QueryPosition::ScalarOperand => format!("({query})"),
        });
    }
    if kind == math::RelationAggregateKind::Exists {
        return Some(presence_test(&inline_body(&clauses), empty));
    }
    if kind == math::RelationAggregateKind::FirstValue
        && (default.is_some_and(Expr::is_null) || nullable_first)
    {
        let first = format!("FIRST({projection} {})", inline_body(&clauses));
        if let Some(presence) = presence {
            let fallback = fmt(default?, ctx);
            // CASE distinguishes a NULL on the selected row from absent rows.
            return Some(format!(
                "(CASE WHEN {presence} THEN {first} ELSE {fallback} END)"
            ));
        }
        return Some(first);
    }
    if kind == math::RelationAggregateKind::FirstValue {
        // With a certified non-null selected value, only absence can
        // trigger this fallback. Use the same FIRST observation as a
        // zero index; do not render a second SELECT/LIMIT convention.
        let fallback = fmt(default?, ctx);
        if ({
            let condition = ({
                normalizer_feedback::expect_condition(scalar_array.is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/relation_query.rs:379:31");
                false
            }) || record_array
                || nested;
            if !condition {
                normalizer_feedback::expect_condition(
                    (correlated),
                    false,
                    "unobserved condition R237",
                );
            }
            condition
        }) || finite_indices.is_some()
        {
            return Some(format!(
                "COALESCE(FIRST({projection} {}), {fallback})",
                inline_body(&clauses)
            ));
        }
        return Some(format!(
            "COALESCE(\n  FIRST({projection}\n    {}\n  ),\n  {fallback}\n)",
            clauses.join("\n    ")
        ));
    }
    if kind != math::RelationAggregateKind::Sum {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/relation_query.rs:394:49", None, None)
    }
    let (lead, default) = ("SUM(", "0");
    if scalar_array.is_some()
        || scalar_vector
        || record_array
        || nested
        || correlated
        || finite_indices.is_some()
    {
        return Some(format!(
            "COALESCE({lead}SELECT {projection} {}), {default})",
            inline_body(&clauses)
        ));
    }
    Some(format!(
        "COALESCE(\n  {lead}\n    SELECT {projection}\n    {}\n  ),\n  {default}\n)",
        clauses.join("\n    ")
    ))
}
