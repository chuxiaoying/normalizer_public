//! Shared orientation of an exhaustive binary, lazy CASE.
//!
//! This only chooses between `(condition, yes, no)` and its complemented,
//! swapped form. It neither evaluates an arm nor expands CASE into AND/OR.
use crate::{expr::BinOpKind, sort_context::SortContext, symvar::SymVarOrigin, Expr, Lit};
use normalizer_feedback::{raise, PanicKind::Unexpected};

fn direct_exact_number(value: &Expr) -> bool {
    matches!(value.as_sym_var(), Some(SymVarOrigin::Parameter { name, primitive_type })
        if matches!(primitive_type.as_str(), "integer" | crate::domains::decimal::VALUE_TAG)
            && !name.contains(['.', '[', ']']))
}

/// Equality of already-acquired input numbers can establish an effective
/// arm domain without admitting arbitrary observations as proof atoms.
pub(crate) fn is_exact_input_equality(expression: &Expr) -> bool {
    matches!(expression.as_binop(), Some((BinOpKind::Eq, left, right))
        if direct_exact_number(left) && direct_exact_number(right))
}

/// Comparison with the THEN value on the left. Both arms must be exactly
/// the operands. This swaps comparison operands only and preserves ties.
fn selection_comparison(condition: &Expr, yes: &Expr, no: &Expr) -> Option<BinOpKind> {
    use BinOpKind::{Ge, Gt, Le, Lt};
    let (op, left, right) = condition.as_binop()?;
    if !matches!(op, Lt | Le | Gt | Ge) {
        return None;
    }
    if yes == left && no == right {
        return Some(op);
    }
    if yes != right || no != left {
        return None;
    }
    op.swapped_comparison()
}

/// Build the minimum or maximum of two already acquired exact integers.
pub fn integer_extremum(left: Expr, right: Expr, minimum: bool) -> Expr {
    use crate::builder as b;
    use BinOpKind::{Le, Lt};

    for (value, bound) in [(&left, &right), (&right, &left)] {
        let Some(([(guard, selected)], fallback)) = value.as_total_case_when() else {
            continue;
        };
        if bound != selected && bound != fallback {
            continue;
        }
        if let Some(op) = selection_comparison(guard, selected, fallback) {
            // Repeating a proved bound preserves the extremum. Switching
            // directions selects the shared bound on both partitions.
            let nested_is_minimum = matches!(op, Le | Lt);
            return if minimum == nested_is_minimum {
                value
            } else {
                bound
            }
            .clone();
        }
    }
    let compare = if minimum { b::lt } else { b::gt };
    b::case_when(vec![(compare(left.clone(), right.clone()), left)], right)
}

/// CF-04: choose the common binding only on the equality domain of
/// these same two acquired, direct exact inputs. The caller must already
/// have evaluated the comparison and must not execute an unselected arm.
pub fn equal_input_extremum_binding(
    condition: &Expr,
    yes: &Expr,
    no: &Expr,
    parent: &Expr,
    context: &dyn SortContext,
) -> Option<Expr> {
    if !direct_exact_number(yes) || !direct_exact_number(no) {
        return None;
    }
    selection_comparison(condition, yes, no)?;
    let (BinOpKind::Eq, left, right) = parent.as_binop()? else {
        return None;
    };
    if !((left == yes && right == no) || (left == no && right == yes)) {
        return None;
    }
    Some(
        if crate::canonical_order_compare(yes, no, context).is_gt() {
            no
        } else {
            yes
        }
        .clone(),
    )
}

/// For two values certified by the caller to have a total numeric order,
/// equality makes both arms indistinguishable. Choose one strict guard for
/// all four equivalent spellings of a minimum (or a maximum). A row, a
/// comparison token, or a default on an untyped SUM is no such certificate.
pub fn ordered_number_selection(
    condition: &Expr,
    yes: &Expr,
    no: &Expr,
    context: &dyn SortContext,
) -> Option<Expr> {
    let op = selection_comparison(condition, yes, no)?;
    Some(order_selection(op, yes, no, context)?.into_case())
}

pub(crate) struct OrderedSelection {
    pub(crate) guard: Expr,
    pub(crate) selected: Expr,
    pub(crate) fallback: Expr,
}

impl OrderedSelection {
    fn into_case(self) -> Expr {
        crate::builder::case_when(vec![(self.guard, self.selected)], self.fallback)
    }

    fn case_expression(&self) -> Expr {
        crate::builder::case_when(
            vec![(self.guard.clone(), self.selected.clone())],
            self.fallback.clone(),
        )
    }
}

fn order_selection(
    op: BinOpKind,
    yes: &Expr,
    no: &Expr,
    context: &dyn SortContext,
) -> Option<OrderedSelection> {
    if !crate::canonical_order::comparison_operands_are_bound(yes, context)
        || !crate::canonical_order::comparison_operands_are_bound(no, context)
    {
        return None;
    }
    // CF-04: fix the operand order before generating strict comparison
    // candidates. Both have the same slots and cost, so > wins over <.
    let (left, right) = if crate::canonical_order_compare(yes, no, context).is_gt() {
        (no, yes)
    } else {
        (yes, no)
    };
    let guard = crate::normalize_with(crate::builder::gt(left.clone(), right.clone()), context);
    let (when_greater, otherwise) = if matches!(op, BinOpKind::Le | BinOpKind::Lt) {
        (right, left)
    } else {
        (left, right)
    };
    Some(OrderedSelection {
        guard,
        selected: when_greater.clone(),
        fallback: otherwise.clone(),
    })
}

fn has_total_number_selection_evidence(value: &Expr, context: &dyn SortContext) -> bool {
    // A native comparison of the two exact, bound operands already
    // acquires both values before selecting either. Arithmetic over those
    // values contributes no new binding or observation to the selection.
    if (value.as_call().is_some()
        || matches!(
            value.as_relation_aggregate(),
            Some((
                crate::RelationAggregateKind::Count | crate::RelationAggregateKind::Sum,
                ..
            ))
        ))
        && crate::normalize::exact_acquired_arithmetic(value, context)
    {
        return true;
    }
    if let Some(SymVarOrigin::Temporal {
        binding_id,
        primitive_type,
    }) = value.as_sym_var()
    {
        return {
            normalizer_feedback::expect_condition(
                (primitive_type == "integer"),
                true,
                "unobserved condition R154",
            );
            (context.temporal_is_total(*binding_id)
                || context
                    .choice_slots()
                    .is_some_and(|slots| slots.contains_key(binding_id)))
        };
    }
    if let Some(SymVarOrigin::External {
        binding_id,
        path,
        primitive_type,
    }) = value.as_sym_var()
    {
        return path.is_empty()
            && matches!(
                primitive_type.as_str(),
                "integer" | crate::domains::decimal::VALUE_TAG
            )
            && context
                .observation_identities()
                .and_then(|identities| identities.get(binding_id))
                .is_some_and(|identity| {
                    matches!(identity, crate::ObservationIdentity::EntrySnapshot(_))
                });
    }
    direct_exact_number(value) || matches!(value.as_lit(), Some(Lit::Int(_) | Lit::BigInt(_)))
}

/// A final min/max may use CF-04 in its remaining first-match domain.
/// Once lexical member slots are known, this also handles a complete
/// two-arm decision whose operand order was deferred during execution.
pub(crate) fn canonicalize_terminal_extremum(
    expression: &Expr,
    context: &dyn SortContext,
) -> Option<Expr> {
    let (arms, fallback) = expression.as_total_case_when()?;
    let ((condition, selected), earlier) = arms.split_last()?;
    if (earlier.is_empty() && context.choice_slots().is_none())
        || !has_total_number_selection_evidence(selected, context)
        || !has_total_number_selection_evidence(fallback, context)
    {
        return None;
    }
    let op = selection_comparison(condition, selected, fallback)?;
    let suffix = order_selection(op, selected, fallback, context)?;
    let mut rewritten = earlier.to_vec();
    rewritten.push((suffix.guard, suffix.selected));
    let result = crate::builder::case_when(rewritten, suffix.fallback);
    (result != *expression).then_some(result)
}

/// A final receipt decision is binary in its remaining domain. The same
/// closed-completion rule applies without moving any earlier CASE arm.
pub(crate) fn canonicalize_terminal_completion(
    expression: &Expr,
    context: &dyn SortContext,
    parent: Option<&Expr>,
) -> Option<Expr> {
    let (arms, fallback) = expression.as_total_case_when()?;
    let ((condition, result), earlier) = arms.split_last()?;
    if earlier.is_empty() {
        return None;
    }
    let partition =
        crate::domains::completion::failure_partition(condition.as_not().unwrap_or(condition))?;
    use crate::builder as b;
    let remaining = earlier.iter().fold(
        parent.cloned().unwrap_or_else(|| b::lit_bool(true)),
        |remaining, (guard, _)| b::and(remaining, b::not(guard.clone())),
    );
    if context
        .acquired_failure_classes(partition.binding_id, Some(&remaining))
        .as_deref()
        != Some(partition.classes.as_slice())
    {
        return None;
    }
    let selected = orient_binary_arms(condition, result, fallback, context, Some(&remaining))?;
    let mut arms = earlier.to_vec();
    arms.push((selected.guard, selected.selected));
    let new = crate::builder::case_when(arms, selected.fallback);
    (new != *expression).then_some(new)
}

fn preferred_complement_for_case(
    condition: &Expr,
    yes: &Expr,
    no: &Expr,
    context: &dyn SortContext,
) -> Option<Expr> {
    let complement = crate::normalize_with(crate::builder::not(condition.clone()), context);
    let original = crate::builder::case_when(vec![(condition.clone(), yes.clone())], no.clone());
    let swapped = crate::builder::case_when(vec![(complement.clone(), no.clone())], yes.clone());
    crate::canonical_order_compare(&swapped, &original, context)
        .is_lt()
        .then_some(complement)
}

/// Return the canonical representative when a total binary CASE should use
/// its complemented guard.  This is the single structural entry point for
/// callers that must preserve CASE laziness while sharing the published
/// predicate polarity and ordering key.
pub(crate) fn canonicalize_binary_case(
    expression: &Expr,
    context: &dyn SortContext,
    parent: Option<&Expr>,
) -> Option<Expr> {
    let ([(condition, yes)], no) = expression.as_total_case_when()? else {
        return None;
    };
    let numeric = selection_comparison(condition, yes, no);
    // The shortcut certifies two direct exact inputs, so it is disjoint
    // from completion guards, nested results, and unacquired values.
    if numeric.is_some() {
        if let Some(selected) = parent
            .and_then(|domain| equal_input_extremum_binding(condition, yes, no, domain, context))
        {
            return Some(selected);
        }
    }
    orient_binary_arms_against(expression, (condition, yes, no), numeric, context, parent)
        .map(OrderedSelection::into_case)
}

/// Orient one complete arm and its fallback without changing the result shape.
pub(crate) fn orient_binary_arms(
    condition: &Expr,
    yes: &Expr,
    no: &Expr,
    context: &dyn SortContext,
    parent: Option<&Expr>,
) -> Option<OrderedSelection> {
    let expression = crate::builder::case_when(vec![(condition.clone(), yes.clone())], no.clone());
    orient_binary_arms_against(
        &expression,
        (condition, yes, no),
        selection_comparison(condition, yes, no),
        context,
        parent,
    )
}

fn orient_binary_arms_against(
    expression: &Expr,
    (condition, yes, no): (&Expr, &Expr, &Expr),
    numeric: Option<BinOpKind>,
    context: &dyn SortContext,
    parent: Option<&Expr>,
) -> Option<OrderedSelection> {
    use crate::domains::completion;
    // Compare both polarities of an acquired receipt only if the observed
    // tag set is its entire closed failure partition, not a catch subset.
    let failed = condition.as_not().unwrap_or(condition);
    if let Some(partition) = completion::failure_partition(failed) {
        if context
            .acquired_failure_classes(partition.binding_id, parent)
            .as_deref()
            == Some(partition.classes.as_slice())
        {
            let (success, failure) = if condition.as_not().is_some() {
                (yes, no)
            } else {
                (no, yes)
            };
            let candidate = OrderedSelection {
                guard: completion::closed_return(partition.receipt.clone(), &partition.classes),
                selected: success.clone(),
                fallback: failure.clone(),
            };
            if crate::canonical_order_compare(&candidate.case_expression(), expression, context)
                .is_lt()
            {
                return Some(candidate);
            } else {
                raise(
                    Unexpected,
                    "coverage blind spot: math/src/case_orientation.rs:320:16",
                    None,
                    None,
                )
            }
        }
    }
    if yes.as_case_when().is_some() || no.as_case_when().is_some() {
        return None;
    }
    if let Some(op) = numeric {
        if !has_total_number_selection_evidence(yes, context)
            || !has_total_number_selection_evidence(no, context)
        {
            return None;
        }
        let canonical = order_selection(op, yes, no, context)?;
        return (canonical.case_expression() != *expression).then_some(canonical);
    }
    let literal_point = |value: &Expr| value.as_lit()?.as_integer();
    if let Some((source, literal, when_true_is_source)) =
        match (literal_point(yes), literal_point(no)) {
            (None, Some(point)) => Some((yes, (no, point), true)),
            (Some(point), None) => Some((no, (yes, point), false)),
            _ => None,
        }
    {
        let (literal, point) = literal;
        if let Some(op) = crate::normalize::integer_ranges::integer_selection(
            condition,
            source,
            &point,
            when_true_is_source,
            parent,
        ) {
            let candidate = order_selection(op, source, literal, context)?;
            return (candidate.case_expression() != *expression).then_some(candidate);
        }
    }
    if let Some(parent) = parent {
        if literal_point(yes).is_some() && literal_point(no).is_some() {
            if let Some(candidate) =
                orient_integer_literal_arms_in_domain(condition, yes, no, parent, context)
            {
                return (candidate.case_expression() != *expression).then_some(candidate);
            }
        }
    }
    let complement = preferred_complement_for_case(condition, yes, no, context)?;
    Some(OrderedSelection {
        guard: complement,
        selected: no.clone(),
        fallback: yes.clone(),
    })
}

/// The same acquired integer partition can have different guard spellings
/// inside a parent domain. Resolve both directions there before comparing
/// their complete CASEs. No partition proof is used outside that parent.
fn orient_integer_literal_arms_in_domain(
    condition: &Expr,
    yes: &Expr,
    no: &Expr,
    parent: &Expr,
    context: &dyn SortContext,
) -> Option<OrderedSelection> {
    use crate::{builder as b, normalize::integer_ranges::canonical_guard};
    let forward = OrderedSelection {
        guard: canonical_guard(condition, Some(parent), context)?,
        selected: yes.clone(),
        fallback: no.clone(),
    };
    let reverse = OrderedSelection {
        guard: canonical_guard(&b::not(condition.clone()), Some(parent), context)?,
        selected: no.clone(),
        fallback: yes.clone(),
    };
    Some(
        if crate::canonical_order_compare(
            &reverse.case_expression(),
            &forward.case_expression(),
            context,
        )
        .is_lt()
        {
            reverse
        } else {
            forward
        },
    )
}
