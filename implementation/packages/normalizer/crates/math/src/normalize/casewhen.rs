//! CaseWhen 化简规则。
//!
//! - 默认分支提前（第一个 condition 为 true 的分支即结果）
//! - 单分支退化：CaseWhen [(true, v)] → v
//! - 后续死分支消除：condition=false 的分支剔除
//! - 相邻互补 else 归一：CaseWhen [(c, v1), (NOT(c), v2)] / [(NOT(c), v1), (c, v2)] → [(first, v1), (true, v2)]
//! - 路径守卫冗余消除：branch[k].cond 里 AND 项匹配 NOT(branch[j].cond) (j<k) 剥除

use super::logical_chain::{flatten_and, flatten_or, rebuild_and, rebuild_or};
use crate::expr::{Expr, ExprKind, Lit, UnaryOpKind};
use normalizer_feedback::{raise, PanicKind::Unexpected};
use std::collections::HashSet;

pub(crate) fn simplify(
    expr: &Expr,
    ctx: &dyn crate::sort_context::SortContext,
    parent: Option<&Expr>,
) -> Expr {
    let Some(branches) = expr.as_case_when() else {
        return expr.clone();
    };
    // A WHEN that returns SQL UNKNOWN does not select its arm, but its
    // negation is UNKNOWN as well. A two-valued first-match proof cannot
    // invent either an exhaustive complement or facts for following arms.
    if branches
        .iter()
        .any(|(guard, _)| guard.may_observe_sql_unknown())
    {
        raise(
            Unexpected,
            "coverage blind spot: math/src/normalize/casewhen.rs:24:8",
            None,
            None,
        )
    }
    if let Some(value) =
        crate::case_orientation::canonicalize_terminal_completion(expr, ctx, parent)
    {
        return value;
    }
    if let Some(value) = crate::case_orientation::canonicalize_terminal_extremum(expr, ctx) {
        return value;
    }
    if let Some(value) = select_first_default(expr) {
        return value;
    }
    let start = (branches.len() > 1 && crate::profile::enabled()).then(std::time::Instant::now);
    let output = simplify_impl(expr, branches, ctx, parent);
    if let Some(start) = start {
        let skip_reason = (output == *expr).then_some("no_rewrite");
        crate::profile::rule_event(
            "math.casewhen.group",
            expr.size(),
            output.size(),
            start.elapsed().as_micros(),
            skip_reason,
        );
    }
    output
}

/// The protected arm already evaluates the acquired reference's non-null
/// comparison first. Move the adjacent null arm ahead to express that
/// partition once; the protected guard and value still run only when nonnull.
/// Do not move a nullable field observation or a preceding guard.
fn factor_leading_null_test(branches: &[(Expr, Expr)]) -> Option<Vec<(Expr, Expr)>> {
    use crate::BinOpKind::{Eq, Ne};
    for (index, ((protected, selected), (null, on_null))) in
        branches.iter().zip(branches.iter().skip(1)).enumerate()
    {
        let Some((Eq, subject, nil)) = null.as_binop() else {
            continue;
        };
        if subject.as_heap_ref().is_none() || !nil.is_null() {
            continue;
        }
        if !matches!(protected.as_binop(), Some((crate::BinOpKind::And, ..))) {
            continue;
        }
        // A binary conjunction contributes at least two leaves.
        let parts = flatten_and(protected);
        let (first, rest) = (&parts[0], &parts[1..]);
        if !matches!(first.as_binop(), Some((Ne, other, rhs)) if other == subject && rhs == nil) {
            continue;
        }
        let mut result = branches.to_vec();
        result[index] = (null.clone(), on_null.clone());
        result[index + 1] = (rebuild_and(rest), selected.clone());
        return Some(result);
    }
    None
}

/// Match the Boolean value of a complete test on either side of one
/// already acquired reference's null partition.
fn null_boolean_arms<'a>(condition: &'a Expr, is_null: &Expr) -> Option<(&'a Expr, &'a Expr)> {
    let ([(test, yes)], no) = condition.as_total_case_when()? else {
        return None;
    };
    if test == is_null {
        Some((yes, no))
    } else if test.is_comparison_complement(is_null) {
        raise(
            Unexpected,
            "coverage blind spot: math/src/normalize/casewhen.rs:111:15",
            None,
            None,
        )
    } else {
        None
    }
}

fn restrict_null_partition(guard: &Expr, is_null: &Expr, on_null: bool) -> Expr {
    use crate::{
        builder as b,
        BinOpKind::{And, Or},
    };
    if guard == is_null {
        return b::lit_bool(on_null);
    }
    if guard.is_comparison_complement(is_null) {
        return b::lit_bool(!on_null);
    }
    let restrict = |expr| restrict_null_partition(expr, is_null, on_null);
    if let Some((branches, mut fallback)) = guard.as_total_case_when() {
        let mut selected = Vec::new();
        for (condition, value) in branches {
            let condition = restrict(condition);
            match condition.as_bool() {
                Some(false) => continue,
                Some(true) => {
                    fallback = value;
                    break;
                }
                None => selected.push((condition, restrict(value))),
            }
        }
        let fallback = restrict(fallback);
        return if selected.is_empty() {
            fallback
        } else {
            b::case_when(selected, fallback)
        };
    }
    if let Some((op @ (And | Or), left, right)) = guard.as_binop() {
        let left = restrict(left);
        if (op == And && left.as_bool() == Some(false))
            || (op == Or && left.as_bool() == Some(true))
        {
            return left;
        }
        return b::binop_public(op, left, restrict(right));
    }
    if let Some(operand) = guard.as_not() {
        return b::not(restrict(operand));
    }
    guard.clone()
}

/// A short-circuit CASE that is false on null cannot preempt the next
/// unconditional null arm. Make that null arm first, then specialize
/// only the remaining guards, where the reference is already non-null.
fn factor_short_circuit_null_test(branches: &[(Expr, Expr)]) -> Option<Vec<(Expr, Expr)>> {
    use crate::BinOpKind::Eq;
    for (index, ((protected, selected), (nullable, on_null))) in
        branches.iter().zip(branches.iter().skip(1)).enumerate()
    {
        let clauses = flatten_and(nullable);
        let Some(is_null) = clauses.iter().find(|term| matches!(term.as_binop(), Some((Eq, a, z))
            if (a.as_heap_ref().is_some() && z.is_null()) || (z.as_heap_ref().is_some() && a.is_null())))
        else { continue; };
        let Some((when_null, when_nonnull)) = null_boolean_arms(protected, is_null) else {
            continue;
        };
        if when_null.as_bool() != Some(false)
            || !clauses.iter().all(|term| {
                term == is_null
                    || null_boolean_arms(term, is_null)
                        .is_some_and(|(arm, _)| arm.as_bool() == Some(true))
            })
        {
            continue;
        }
        let mut result = branches[..index].to_vec();
        result.push((is_null.clone(), on_null.clone()));
        result.push((
            restrict_null_partition(when_nonnull, is_null, false),
            selected.clone(),
        ));
        result.extend(branches[index + 2..].iter().map(|(guard, value)| {
            (
                crate::normalize(restrict_null_partition(guard, is_null, false)),
                value.clone(),
            )
        }));
        return Some(result);
    }
    None
}

/// Project a CASE of already computed results onto one acquired reference's
/// null partition. A conditional null-side result may depend only on
/// already acquired, total guards without inspecting the protected value.
/// On the non-null side prove an unconditional fallback before publishing a
/// total CASE. Neither proof changes the executor's observation order.
fn factor_acquired_null_partition(
    expr: &Expr,
    branches: &[(Expr, Expr)],
    ctx: &dyn crate::SortContext,
) -> Option<Expr> {
    use crate::{
        builder as b,
        BinOpKind::{And, Eq, Ne, Or},
    };

    fn observed_null_test(guard: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
        let (op, lhs, rhs) = guard.as_binop()?;
        if matches!(op, Eq | Ne)
            && ((lhs.as_heap_ref().is_some()
                && rhs.is_null()
                && super::boolean_casewhen::total_value_with_context(lhs, ctx))
                || ({
                    let condition = rhs.as_heap_ref().is_some() && lhs.is_null();
                    if condition {
                        normalizer_feedback::expect_condition(
                            (super::boolean_casewhen::total_value_with_context(rhs, ctx)),
                            true,
                            "unobserved condition R197",
                        );
                    }
                    condition
                }))
        {
            return Some(b::binop_public(Eq, lhs.clone(), rhs.clone()));
        }
        matches!(op, And | Or)
            .then(|| find_test(lhs, ctx).or_else(|| find_test(rhs, ctx)))
            .flatten()
    }

    fn find_test(guard: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
        if let Some(([(test, _), ..], _)) = guard.as_total_case_when() {
            return observed_null_test(test, ctx);
        }
        if let Some(inner) = guard.as_not() {
            return find_test(inner, ctx);
        }
        observed_null_test(guard, ctx)
    }

    if branches.len() < 3
        || branches.first()?.0.size() > 24
        || !branches.iter().all(|(_, result)| result.as_lit().is_some())
    {
        return None;
    }
    let is_null = find_test(&branches.first()?.0, ctx)?;
    // Already exposed as the first arm: the generic first-match rules
    // normalize the suffix without introducing the same partition again.
    if branches.first()?.0 == is_null {
        return None;
    }

    let mut on_null = Vec::new();
    let mut null_is_closed = false;
    let mut on_present = Vec::new();
    let mut present_is_closed = false;
    for (guard, value) in branches {
        if !null_is_closed {
            let guard = crate::normalize_with(restrict_null_partition(guard, &is_null, true), ctx);
            if !super::boolean_casewhen::total_value_with_context(&guard, ctx) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:249:80", None, None)
            }
            null_is_closed = guard.as_bool() == Some(true);
            if guard.as_bool() != Some(false) {
                on_null.push((guard, value.clone()));
            }
        }
        if !present_is_closed {
            let guard = crate::normalize_with(restrict_null_partition(guard, &is_null, false), ctx);
            present_is_closed = guard.as_bool() == Some(true);
            if guard.as_bool() != Some(false) {
                on_present.push((guard, value.clone()));
            }
        }
        if present_is_closed && null_is_closed {
            break;
        }
    }
    let (last_null, earlier_null) = on_null.split_last()?;
    if !null_is_closed
        && ({
            normalizer_feedback::expect_condition(!b::conditions_cover_all(
            &on_null.iter().map(|(guard, _)| guard.clone()).collect::<Vec<_>>(),
        ), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:270:12");
            false
        })
    {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:273:5", None, None)
    }
    let (last, earlier) = on_present.split_last()?;
    let present = if last.0.as_bool() == Some(true) {
        b::case_when(earlier.to_vec(), last.1.clone())
    } else if let Some(total) = orient_complete_suffix(&on_present, ctx) {
        raise(
            Unexpected,
            "coverage blind spot: math/src/normalize/casewhen.rs:292:19",
            None,
            None,
        )
    } else if {
        let condition = b::conditions_cover_all(
            &on_present
                .iter()
                .map(|(g, _)| g.clone())
                .collect::<Vec<_>>(),
        );
        if !condition {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:284:22", None, None)
        }
        condition
    } {
        b::case_when(earlier.to_vec(), last.1.clone())
    } else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:287:12", None, None)
    };
    let present = crate::normalize_with(present, ctx);
    let candidate = if earlier_null.is_empty() {
        b::case_when(vec![(is_null, last_null.1.clone())], present)
    } else {
        // All null outcomes precede the non-null cell. Its guards still
        // cannot read the field when the reference is null.
        let mut arms = earlier_null
            .iter()
            .map(|(guard, value)| (b::and(is_null.clone(), guard.clone()), value.clone()))
            .collect::<Vec<_>>();
        arms.push((is_null, last_null.1.clone()));
        if let Some((present_arms, default)) = present.as_total_case_when() {
            arms.extend_from_slice(present_arms);
            b::case_when(arms, default.clone())
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:305:16", None, None)
        }
    };
    crate::canonical_order_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
}

/// A shared final non-null guard is a partition of the whole CASE when
/// every preceding total predicate already requires that same non-null
/// reference. Only then may the null branch become the first test.
fn factor_total_nonnull_tail(expr: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
    use crate::BinOpKind::{Eq, Ne};
    let (branches, on_null) = expr.as_total_case_when()?;
    let ((nonnull, when_nonnull), earlier) = branches.split_last()?;
    if earlier.is_empty() {
        return None;
    }
    let (Ne, lhs, rhs) = nonnull.as_binop()? else {
        return None;
    };
    let reference = if lhs.is_null() {
        rhs
    } else if rhs.is_null() {
        lhs
    } else {
        return None;
    };
    if !super::boolean_casewhen::total_value_with_context(reference, ctx)
        || reference.as_heap_ref().is_none()
    {
        return None;
    }
    let null = crate::builder::binop_public(Eq, lhs.clone(), rhs.clone());
    let mut parts = vec![(null, on_null.clone())];
    for (guard, value) in earlier {
        if !super::boolean_casewhen::total_value_with_context(guard, ctx) {
            return None;
        }
        let conjunction = flatten_and(guard);
        if !conjunction.contains(nonnull) {
            return None;
        }
        let remaining: Vec<_> = conjunction
            .into_iter()
            .filter(|term| term != nonnull)
            .collect();
        parts.push((rebuild_and(&remaining), value.clone()));
    }
    let candidate = crate::builder::case_when(parts, when_nonnull.clone());
    crate::canonical_order_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
}

/// On a complete binary partition with a total guard, every result already
/// requires the common summands. Extract only identical exact integer
/// expressions. In particular, different table acquisitions are distinct
/// operands, even when their projections and physical table names agree.
fn factor_common_integer_summands(expr: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
    use super::integer_ac::{exact_business_integer, strict_leaves};
    use crate::{builder as b, BinOpKind::Add};

    let ([(guard, yes)], no) = expr.as_total_case_when()? else {
        return None;
    };
    if !(matches!(yes.as_binop(), Some((Add, _, _))) || matches!(no.as_binop(), Some((Add, _, _))))
        || !super::boolean_casewhen::total_value_with_context(guard, ctx)
        || !exact_business_integer(yes, ctx)
        || ({
            normalizer_feedback::expect_condition(!exact_business_integer(no, ctx), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:375:12");
            false
        })
    {
        return None;
    }
    let mut yes_terms = Vec::new();
    let mut no_terms = Vec::new();
    strict_leaves(yes, Add, &mut yes_terms);
    strict_leaves(no, Add, &mut no_terms);

    let mut shared = Vec::new();
    no_terms.retain(|term| {
        let Some(index) = yes_terms.iter().position(|candidate| candidate == term) else {
            return true;
        };
        if !crate::canonical_order::comparison_operands_are_bound(term, ctx) {
            return true;
        }
        shared.push(yes_terms.remove(index));
        false
    });
    let common = shared.into_iter().reduce(b::add)?;
    let sum = |terms: Vec<Expr>| {
        terms
            .into_iter()
            .reduce(b::add)
            .unwrap_or_else(|| b::lit_int(0))
    };
    let adjustment = b::case_when(vec![(guard.clone(), sum(yes_terms))], sum(no_terms));
    let candidate = b::add(common, adjustment);
    crate::canonical_order::canonical_cost_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
}

/// In a completed host CASE, an identical borrowed integer array total can
/// be shared by both returns. Keep every other operand inside its own arm.
pub fn factor_acquired_array_total(expression: &Expr) -> Option<Expr> {
    use crate::domains::relation::RelationExpr;
    use crate::{builder as b, BinOpKind, DefaultSortContext, RelationAggregateKind};

    fn collect_terms<'a>(
        value: &'a Expr,
        array: &RelationExpr,
        positive: &mut Vec<&'a Expr>,
        negative: &mut Vec<&'a Expr>,
    ) -> Option<()> {
        if let Some((op @ (BinOpKind::Add | BinOpKind::Sub), left, right)) = value.as_binop() {
            collect_terms(left, array, positive, negative)?;
            return if op == BinOpKind::Sub {
                collect_terms(right, array, negative, positive)
            } else {
                collect_terms(right, array, positive, negative)
            };
        }
        let exact = super::integer_ac::exact_business_integer(value, &DefaultSortContext)
            || matches!(
                value.as_relation_aggregate(),
                Some((RelationAggregateKind::NthValue, input, ..)) if ({ normalizer_feedback::expect_condition(input == array, true, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/normalize/casewhen.rs:423:71"); true })
            );
        if !exact {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:434:19", None, None)
        }
        positive.push(value);
        Some(())
    }

    let ([(guard, yes)], no) = expression.as_total_case_when()? else {
        return None;
    };
    let sum = |terms: Vec<&Expr>| {
        terms
            .into_iter()
            .cloned()
            .reduce(b::add)
            .map(|value| super::order_acquired_integer_sum(value, &DefaultSortContext))
    };
    [(no, yes, guard.clone()), (yes, no, b::not(guard.clone()))]
        .into_iter()
        .find_map(|(total, adjusted, enabled)| {
            let (RelationAggregateKind::Sum, input, Some(row), None) =
                total.as_relation_aggregate()?
            else {
                return None;
            };
            let (_, binder) = input.as_borrowed_sequence()?;
            if row.as_row_value() != Some(binder)
                || ({ normalizer_feedback::expect_condition(!super::integer_ac::exact_business_integer(row, &DefaultSortContext), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:461:20"); false })
            {
                return None;
            }
            let mut positive = Vec::new();
            let mut negative = Vec::new();
            collect_terms(adjusted, input, &mut positive, &mut negative)?;
            let shared = positive.iter().position(|term| *term == total)?;
            positive.remove(shared);
            let guard_delta = |delta| b::case_when(vec![(enabled.clone(), delta)], b::lit_int(0));
            let removed = sum(negative);
            let candidate = if let Some(added) = sum(positive) {
                let delta = match removed {
                    Some(removed) => b::sub(added, removed),
                    None => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:475:29", None, None),
                };
                b::add(total.clone(), guard_delta(delta))
            } else {
                b::sub(total.clone(), guard_delta(removed?))
            };
            let candidate = super::normalize(candidate);
            crate::canonical_order::canonical_cost_compare(&candidate, expression, &DefaultSortContext)
                .is_lt()
                .then_some(candidate)
        })
}

/// Recover the protected scope of a comparison of a present member with
/// undefined. Match the actual acquisition and key, not the field spelling.
fn protects_undefined_test(presence: &Expr, test: &Expr) -> bool {
    use crate::{
        BinOpKind::{Eq, Ne},
        SymVarOrigin,
    };
    let Some((record, key)) = crate::domains::composite::field_presence_operands(presence) else {
        return false;
    };
    let Some(Lit::Str(key)) = key.as_lit() else {
        normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] record presence proof has no literal field name",
            None,
            None,
        );
    };
    let Some((Eq | Ne, left, right)) = test.as_binop() else {
        return false;
    };
    let Some(member) = ([left, right]
        .into_iter()
        .find(|x| x.as_lit() != Some(&Lit::Undefined)))
    .filter(|_| left.as_lit() == Some(&Lit::Undefined) || right.as_lit() == Some(&Lit::Undefined)) else {
        return false;
    };
    match (record.as_sym_var(), member.as_sym_var()) {
        (
            Some(SymVarOrigin::External {
                binding_id: outer,
                path: parent,
                ..
            }),
            Some(SymVarOrigin::External {
                binding_id: inner,
                path,
                ..
            }),
        ) => {
            ({
                if outer == inner {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB casewhen:563:13:563:27:F",
                        None,
                        None,
                    )
                }
            }) && path.split_last().is_some_and(|(name, prefix)| {
                ({
                    if name == key {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB casewhen:566:51:566:62:F",
                            None,
                            None,
                        )
                    }
                }) && prefix == parent
            })
        }
        (
            Some(SymVarOrigin::Parameter { name: parent, .. }),
            Some(SymVarOrigin::Parameter { name, .. }),
        ) => name
            .rsplit_once('.')
            .is_some_and(|(scope, name)| scope == parent && name == key),
        _ => normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFN casewhen:600:14:600:19:L",
            None,
            None,
        ),
    }
}

fn factor_optional_field_guard(expr: &Expr) -> Option<Expr> {
    let ([(guard, when_undefined), (presence, when_defined)], when_absent) =
        expr.as_total_case_when()?
    else {
        return None;
    };
    // TypeScript short-circuiting can keep a protected field test as
    // a Boolean CASE instead of an AND. In either form the member is
    // evaluated only after the same acquired key has been found.
    let (first, next) = if let Some((crate::BinOpKind::And, first, next)) = guard.as_binop() {
        (first, next)
    } else {
        let ([(first, next)], fallback) = guard.as_total_case_when()? else {
            return None;
        };
        if fallback.as_bool() != Some(false) {
            return None;
        }
        (first, next)
    };
    if first != presence || !protects_undefined_test(presence, next) {
        return None;
    }
    let read = crate::builder::case_when(
        vec![(next.clone(), when_undefined.clone())],
        when_defined.clone(),
    );
    Some(crate::builder::case_when(
        vec![(presence.clone(), read)],
        when_absent.clone(),
    ))
}

// The same protected predicate was copied into two value arms when
// flattening a completed union assignment. The outer selector is an
// acquired total Boolean, so its matched first arm need not inspect the
// other arm's field. Under its failed prefix, the next guard can inspect
// the original field only after proving the exact matching key present.
fn factor_guarded_optional_partition(expr: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
    use crate::{builder as b, BinOpKind, SymVarOrigin};

    let ([(first, selected), (second, defined)], fallback) = expr.as_total_case_when()? else {
        return None;
    };
    let (BinOpKind::And, selector, protected) = first.as_binop()? else {
        return None;
    };
    let (BinOpKind::And, presence, same_protected) = second.as_binop()? else {
        return None;
    };
    if protected != same_protected {
        return None;
    }
    let ([(partition, known_defined)], test) = protected.as_total_case_when()? else {
        return None;
    };
    if partition != selector || known_defined.as_bool() != Some(true) {
        return None;
    }
    let (BinOpKind::Ne, left, right) = test.as_binop()? else {
        return None;
    };
    let (record, _) = crate::domains::composite::field_presence_operands(presence)?;
    let Some(SymVarOrigin::Parameter {
        name: record_name, ..
    }) = record.as_sym_var()
    else {
        return None;
    };
    let root_boolean = matches!(selector.as_sym_var(), Some(SymVarOrigin::Parameter { name, primitive_type })
        if primitive_type == "boolean" && !name.starts_with('$')
            && !name.contains(['.', '[', ']']));
    // Alias writes can produce the same partition from a real reference
    // equality. Admit only two registered top-level P object identities,
    // one of which owns the protected member. Numeric comparisons and E
    // receipts are not substitutes for that proof.
    let borrowed_identity =
        |operand: &Expr| match ctx.heap_binding_identity(operand.as_heap_ref()?)? {
            crate::HeapBindingIdentity::Parameter(path) => match path.as_slice() {
                [root] => Some(root.as_str()),
                _ => None,
            },
            _ => None,
        };
    let borrowed_equality = matches!(selector.as_binop(), Some((BinOpKind::Eq, a, z))
        if matches!((borrowed_identity(a), borrowed_identity(z)),
            (Some(a), Some(z)) if a == record_name || z == record_name));
    let parent_origin =
        |term: &Expr| matches!(term.as_sym_var(), Some(SymVarOrigin::Parameter { .. }));
    if !(root_boolean || borrowed_equality)
        || !(parent_origin(left) || parent_origin(right))
        || !protects_undefined_test(presence, test)
    {
        return None;
    }

    let present_value = b::case_when(
        vec![(b::eq(left.clone(), right.clone()), fallback.clone())],
        defined.clone(),
    );
    let candidate = b::case_when(
        vec![
            (selector.clone(), selected.clone()),
            (presence.clone(), present_value),
        ],
        fallback.clone(),
    );
    crate::canonical_order_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
}

fn simplify_impl(
    expr: &Expr,
    branches: &[(Expr, Expr)],
    ctx: &dyn crate::sort_context::SortContext,
    parent: Option<&Expr>,
) -> Expr {
    if let Some(value) = crate::domains::text::redundant_null_guard(expr) {
        return value;
    }
    if let Some(value) = redundant_integer_point_arm(branches) {
        return value;
    }
    if let Some(value) = redundant_cardinality_arm(expr, ctx) {
        return value;
    }
    // An exhaustive binary partition may be complemented only together
    // with swapping its values. Use the shared predicate ordering so source
    // branch order cannot choose two different normal forms.
    if let Some(oriented) = crate::case_orientation::canonicalize_binary_case(expr, ctx, parent) {
        return oriented;
    }
    if let Some(factored) = factor_common_integer_summands(expr, ctx) {
        return factored;
    }

    if let Some(candidate) = factor_optional_field_guard(expr) {
        return candidate;
    }
    if let Some(candidate) = factor_guarded_optional_partition(expr, ctx) {
        return candidate;
    }
    if let Some(candidate) = flatten_guarded_fallback(expr, ctx) {
        return candidate;
    }
    if let Some(candidate) = remove_tested_default_arm(expr) {
        return candidate;
    }

    // For an acquired Boolean selector, writing its complement first
    // also preserves the inner CASE's original lazy evaluation domain.
    // Consider this whole-tree candidate before repeating the selector in
    // every flattened arm.
    if let Some(candidate) = flatten_selected_case(expr, ctx) {
        return candidate;
    }
    if let Some(candidate) = factor_exhaustive_selector_tail(expr, ctx) {
        return candidate;
    }

    // A complete nested value CASE can remove one condition arm when
    // flattened. Keep each inner guard behind the original outer guard so
    // the flatten does not read values from an unselected branch.
    let (flattened_branches, flatten_changed) = flatten_nested_value_branches(branches);
    let branches_ref: &[(Expr, Expr)] = if flatten_changed {
        &flattened_branches
    } else {
        branches
    };

    if let Some(guarded) = factor_short_circuit_null_test(branches_ref)
        .or_else(|| factor_leading_null_test(branches_ref))
    {
        return Expr::new(ExprKind::CaseWhen { branches: guarded });
    }
    if let Some(guarded) = factor_total_nonnull_tail(expr, ctx) {
        return guarded;
    }
    if let Some(guarded) = factor_acquired_null_partition(expr, branches_ref, ctx) {
        return guarded;
    }

    if let Some((ranged, fallback)) = super::integer_ranges::case_ranges(branches_ref) {
        // Normalize guards before comparison to avoid commuting AND terms
        // forever between this rule and the normal boolean ordering.
        let mut remaining = parent.cloned();
        let arms: Vec<_> = ranged
            .into_iter()
            .map(|(guard, value)| {
                let guard = crate::normalize_with(guard, ctx);
                let representative =
                    super::integer_ranges::canonical_guard(&guard, remaining.as_ref(), ctx)
                        .map(|candidate| crate::normalize_with(candidate, ctx))
                        .unwrap_or_else(|| guard.clone());
                if representative.as_bool() != Some(false) {
                    let next = crate::builder::not(guard);
                    remaining = Some(match remaining.take() {
                        Some(previous) => crate::builder::and(previous, next),
                        None => next,
                    });
                } else {
                    raise(
                        Unexpected,
                        "coverage blind spot: math/src/normalize/casewhen.rs:427:20",
                        None,
                        None,
                    )
                }
                (representative, value)
            })
            .filter(|(guard, _)| guard.as_bool() != Some(false))
            .collect();
        // The range calculation proves each effective domain, but an
        // ordered CASE only needs to state what prior failures do not
        // already imply. Run the same projection inside this rule so a
        // later range pass cannot restore and publish the redundant bound.
        let (guards, _) = strip_redundant_path_guards(&arms);
        let ranged = crate::builder::case_when(guards, fallback);
        return ranged
            .as_case_when()
            .and_then(|branches| canonical_disjoint_literal_arms(branches, ctx))
            .unwrap_or(ranged);
    }

    // 0. 路径守卫冗余消除（新增规则）：
    //    switch-case 语义本身保证：branch[k] 被匹配时，branch[0..k] 的 cond
    //    全部为 false。因此 branch[k].cond 中任何 AND 项若形如
    //    NOT(branch[j].cond) (j<k)，都是冗余守卫，可剥除。
    //
    // 例：expected `WHEN StringUtil.isBlank(code) THEN "code required"`
    //    actual   `WHEN StringUtil.isBlank(code) && NOT (StringUtil.isBlank(name)) THEN "code required"`
    //    剥除 NOT (StringUtil.isBlank(name))，因为 name isBlank 的分支已经在前面被匹配过
    //
    // 实现：对每个 branch，把 cond 展平成 AND conjuncts，过滤掉匹配前面任意
    // branch cond 的 NOT 项，再从剩余 conjuncts 重建 And 链（空→true）。
    let (guard_stripped, guard_changed) = strip_redundant_path_guards(branches_ref);

    // 0a. OR 分支冗余消除：
    //    CaseWhen 按序匹配，branch[k] 被检查时所有前序 cond 已失败。
    //    因此 branch[k].cond 中 OR 项若等于某个前序 cond，该 disjunct 在当前语境下恒 false，
    //    可以剥除。
    //
    //    例：CASE WHEN A THEN v1 WHEN A || B THEN v2 WHEN true THEN v3
    //       → CASE WHEN A THEN v1 WHEN B THEN v2 WHEN true THEN v3
    let (or_stripped, or_changed) = strip_prev_disjuncts_from_or_guards(&guard_stripped);

    // 0b. first-match prior-failure 域下的精确互补 guard 剥离：
    //    CaseWhen 按序匹配，branch[k] 被检查时所有前序 cond 已失败。
    //    因此前序 `WHEN NOT(A)` 失败后，later branch 中 `A && B` 的
    //    `A` conjunct 是冗余 guard，可剥为 `B`。
    //
    //    注意：这里只做 syntactic exact-complement conjunct stripping，
    //    不做全域 SAT/implication 化简；否则会把正常返回 guard 过宽吞掉。
    //    更强的代数律必须单独证明后沉淀到 math，而不是复刻 formatter 兜底。
    let (domain_simplified, domain_simplified_changed) =
        simplify_branch_conditions_under_prior_failures(&or_stripped);

    // 0c. 死分支消除（相同 cond 的后续 branch 不可达）：
    //    若 branch[k].cond 与某 branch[j].cond (j<k) 完全相等，
    //    则 branch[k] 永远不会被匹配（前面的必先命中），剔除。
    //
    //    这是 strip_redundant_path_guards 的自然推广：path-guard 剥的是
    //    NOT(prev_cond) AND 项；这里剥的是 cond 整体等于某 prev_cond。
    //
    //    例：CaseWhen [(c, v1), (c, v2), (true, v3)] → [(c, v1), (true, v3)]
    //    场景：Map.get 的两分支 return 路径在 merge 时产生 cond 相同但 value
    //    不同的 branch 序列（CaseWhen flatten 后更常见）。
    let (same_value_merged, same_value_merged_changed) =
        merge_adjacent_same_value_branches(&domain_simplified);

    let (same_value_grouped, same_value_grouped_changed) =
        group_same_value_effective_domains(&same_value_merged);

    // 0d. 覆盖死分支消除：
    //    CaseWhen 按序匹配，branch[k] 只有在所有前序 cond 都失败时才会被检查。
    //    若 `cond[k] && !cond[0] && ... && !cond[k-1]` 经 normalize 可证明为 false，
    //    则 branch[k] 已被前序分支全集覆盖，永远不可达。
    //
    //    典型场景：外层 guard 已证明 `value != null`，而 return value 是同一个
    //    `value` 的 CaseWhen。nested flatten 会生成默认 null 分支；该分支被前面
    //    非 null value 分支覆盖，应删除，而不是渲染成 `"found:" + null`。
    let (covered_stripped, covered_changed) =
        dead_branch_by_covered_prev_conds(&same_value_grouped);

    // Drop false guards and stop after the first explicit default.
    let mut filtered: Vec<(Expr, Expr)> = Vec::new();
    for (condition, value) in &covered_stripped {
        if condition.as_bool() == Some(false) {
            continue;
        }
        let is_default = condition.as_bool() == Some(true);
        filtered.push((condition.clone(), value.clone()));
        if is_default {
            break;
        }
    }

    // 3. 如果唯一分支是 (true, v)，退化为 v
    if filtered.len() == 1 {
        if let ExprKind::Lit(Lit::Bool(true)) = filtered[0].0.kind() {
            return filtered[0].1.clone();
        }
    }

    if let Some(rewritten) = orient_complete_suffix(&filtered, ctx) {
        return rewritten;
    }
    if let Some(rewritten) =
        orient_snapshot_integer_suffix(&filtered, ctx).filter(|rewritten| rewritten != expr)
    {
        return rewritten;
    }
    if let Some(((last_guard, fallback), prior)) = filtered.split_last() {
        if last_guard.as_bool() != Some(true)
            && super::integer_ranges::exhaustive_acquired_suffix(&filtered)
        {
            return crate::builder::case_when(prior.to_vec(), fallback.clone());
        }
    } else {
        raise(
            Unexpected,
            "coverage blind spot: math/src/normalize/casewhen.rs:533:12",
            None,
            None,
        )
    }

    // Try the two-value first-match form without splitting a disjunction
    // into several copies of the same result arm.
    if let Some(collapsed) = collapse_two_value_exhaustive_to_default(&filtered, ctx) {
        return collapsed;
    }

    if let Some(reordered) = canonical_disjoint_literal_arms(&filtered, ctx) {
        return reordered;
    }

    // 4. 如果 flatten / dedup / canonicalize / 过滤 / 截断 / 剥守卫 导致变化，返回新 CaseWhen
    if {
        let condition = {
            let condition = flatten_changed
                || guard_changed
                || or_changed
                || domain_simplified_changed
                || same_value_merged_changed
                || same_value_grouped_changed;
            if !condition {
                normalizer_feedback::expect_condition(
                    (covered_changed),
                    false,
                    "unobserved condition R201",
                );
            }
            condition
        };
        if !condition {
            normalizer_feedback::expect_condition(
                (filtered.len() != covered_stripped.len()),
                false,
                "unobserved condition R203",
            );
        }
        condition
    } {
        if filtered.is_empty() {
            raise(
                Unexpected,
                "coverage blind spot: math/src/normalize/casewhen.rs:563:12",
                None,
                None,
            )
        }
        return Expr::new(ExprKind::CaseWhen { branches: filtered });
    }
    expr.clone()
}

fn is_acquired_nonnull_text(subject: &Expr, ctx: &dyn crate::SortContext) -> bool {
    match subject.as_sym_var() {
        Some(crate::SymVarOrigin::Parameter { primitive_type, .. }) => primitive_type == "text",
        Some(crate::SymVarOrigin::External {
            binding_id,
            primitive_type,
            ..
        }) => {
            ({
                normalizer_feedback::expect_condition(primitive_type == "text", true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:731:13");
                true
            }) && ctx
                .observation_identities()
                .and_then(|identities| identities.get(binding_id))
                .is_some_and(|identity| {
                    matches!(identity, crate::ObservationIdentity::EntrySnapshot(_))
                })
        }
        _ => false,
    }
}

fn text_literal_test<'a>(
    guard: &'a Expr,
    ctx: &dyn crate::SortContext,
) -> Option<(crate::BinOpKind, &'a Expr, &'a crate::Lit)> {
    use crate::BinOpKind::{Eq, Ne};
    let (op @ (Eq | Ne), left, right) = guard.as_binop()? else {
        return None;
    };
    for (subject, literal) in [(left, right), (right, left)] {
        if is_acquired_nonnull_text(subject, ctx) {
            return literal
                .as_lit()
                .filter(|literal| literal.is_text())
                .map(|literal| (op, subject, literal));
        }
    }
    None
}

/// Distinct literal equalities against one total, bound value cannot
/// overlap within either of the checked exact domains below. The selector
/// is already acquired and evaluating these terms adds no observations.
fn canonical_disjoint_literal_arms(
    branches: &[(Expr, Expr)],
    ctx: &dyn crate::sort_context::SortContext,
) -> Option<Expr> {
    use crate::{BinOpKind::Eq, SymVarOrigin};
    let ((fallback_guard, fallback), arms) = branches.split_last()?;
    if arms.len() < 2 || fallback_guard.as_bool() != Some(true) || fallback.as_lit().is_none() {
        return None;
    }
    let mut selector: Option<&Expr> = None;
    #[derive(Eq, Hash, PartialEq)]
    enum Label {
        Text(Vec<u16>),
        Integer(num_bigint::BigInt),
    }

    let mut labels = HashSet::new();
    for (guard, result) in arms {
        result.as_lit()?;
        let (Eq, left, right) = guard.as_binop()? else {
            return None;
        };
        let (subject, literal) = if let Some(literal) = right.as_lit() {
            (left, literal)
        } else {
            (right, left.as_lit()?)
        };
        let label = if is_acquired_nonnull_text(subject, ctx) {
            Label::Text(literal.text_units()?)
        } else if matches!(subject.as_sym_var(),
            Some(SymVarOrigin::Parameter { primitive_type, .. }) if primitive_type == "integer")
        {
            Label::Integer(literal.as_integer()?)
        } else {
            return None;
        };
        if selector.is_some_and(|previous| previous != subject) {
            return None;
        }
        normalizer_feedback::expect_condition(
            labels.insert(label),
            true,
            "unobserved condition R205",
        );
        selector = Some(subject);
    }
    let mut sorted = arms.to_vec();
    sorted.sort_by(|(a, _), (b, _)| crate::canonical_order_compare(a, b, ctx));
    (sorted != arms).then(|| crate::builder::case_when(sorted, fallback.clone()))
}

/// Keep the complete binary choice behind every earlier arm. A mixed
/// conjunction/disjunction and its distributed complement can be compared
/// with an explicit default. Adjacent strict integer tests prove their
/// own complete partition.
fn orient_complete_suffix(
    branches: &[(Expr, Expr)],
    ctx: &dyn crate::sort_context::SortContext,
) -> Option<Expr> {
    let [prefix @ .., (yes_guard, yes), (no_guard, no)] = branches else {
        return None;
    };
    use super::integer_ranges::{acquired_integer_strict_bound, adjacent_acquired_integer_bounds};
    let explicit_default = no_guard.as_bool() == Some(true);
    let integer_partition = acquired_integer_strict_bound(yes_guard).is_some()
        && (explicit_default || adjacent_acquired_integer_bounds(yes_guard, no_guard));
    use crate::BinOpKind::{And, Or};
    let mixed_guard = || match yes_guard.as_binop() {
        Some((And, _, _)) => flatten_and(yes_guard)
            .into_iter()
            .any(|term| matches!(term.as_binop(), Some((Or, _, _)))),
        Some((Or, _, _)) => flatten_or(yes_guard)
            .into_iter()
            .any(|term| matches!(term.as_binop(), Some((And, _, _)))),
        _ => false,
    };
    let total_partition = explicit_default
        && !prefix.is_empty()
        && mixed_guard()
        && [yes_guard, yes, no]
            .into_iter()
            .all(super::boolean_casewhen::total_value);
    // Behind earlier disjoint tests on the same acquired text, the suffix
    // inequality can be complemented together with swapping its fallback.
    let text_partition = explicit_default
        && !prefix.is_empty()
        && text_literal_test(yes_guard, ctx).is_some_and(|(op, subject, literal)| {
            op == crate::BinOpKind::Ne
                && prefix.iter().all(|(guard, _)| text_literal_test(guard, ctx)
                    .is_some_and(|(earlier_op, earlier, point)| {
                        ({ normalizer_feedback::expect_condition(earlier_op == crate::BinOpKind::Eq, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:847:25"); true }) && ({ normalizer_feedback::expect_condition(earlier == subject, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:847:63"); true }) && point != literal
                    }))
        });
    if !integer_partition && !total_partition && !text_partition {
        return None;
    }
    let oriented = crate::case_orientation::orient_binary_arms(yes_guard, yes, no, ctx, None);
    // With an explicit default, only a changed orientation needs rebuilding.
    if explicit_default && oriented.is_none() {
        return None;
    }
    let (guard, selected, fallback) = oriented.map_or_else(
        || (yes_guard.clone(), yes.clone(), no.clone()),
        |pair| (pair.guard, pair.selected, pair.fallback),
    );
    let mut arms = prefix.to_vec();
    arms.push((guard, selected));
    Some(crate::builder::case_when(arms, fallback))
}

/// The field becomes available only in the first-match domain after its
/// enclosing snapshot reference tested unequal to null.
fn snapshot_field_is_present(
    subject: &Expr,
    earlier: &[(Expr, Expr)],
    ctx: &dyn crate::SortContext,
) -> bool {
    use crate::{BinOpKind::Eq, HeapBindingIdentity, ObservationIdentity, SymVarOrigin};
    let Some(SymVarOrigin::External {
        binding_id,
        path,
        primitive_type,
    }) = subject.as_sym_var()
    else {
        return false;
    };
    let Some((_, parent)) = path.split_last() else {
        return false;
    };
    let Some(ObservationIdentity::EntrySnapshot(root)) = ctx
        .observation_identities()
        .and_then(|ids| ids.get(binding_id))
    else {
        return false;
    };
    ({ normalizer_feedback::expect_condition(primitive_type == "integer", true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:892:5"); true })
        && earlier.iter().any(|(guard, _)| {
            let Some((Eq, reference, ())) = guard.as_binop().and_then(|comparison| {
                super::constraint::comparison_literal_rhs(comparison, |value| {
                    value.is_null().then_some(())
                })
            }) else {
                return false;
            };
            matches!(
                reference.as_heap_ref().and_then(|id| ctx.heap_binding_identity(id)),
                Some(HeapBindingIdentity::EntrySnapshot(fields))
                    if ({ normalizer_feedback::expect_condition(fields.iter().eq(root.iter().chain(parent)), true, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/normalize/casewhen.rs:893:24"); true })
            )
        })
}

/// Align the exact integer half-lines around the cut between k and k+1.
fn integer_halfline(guard: &Expr) -> Option<(&Expr, num_bigint::BigInt, bool)> {
    use super::constraint::{comparison_literal_rhs, integer_literal};
    use crate::BinOpKind::{Ge, Gt, Le, Lt};
    let (op, subject, end) = comparison_literal_rhs(guard.as_binop()?, integer_literal)?;
    let (cut, above) = match op {
        Gt => (end, true),
        Ge => (end - 1, true),
        Lt => (end - 1, false),
        Le => (end, false),
        _ => return None,
    };
    Some((subject, cut, above))
}

/// Select the same complete suffix whether Java supplied the complementary
/// bound or reached an explicit fallback. Both new guards test the same
/// acquired field in exactly the original non-null first-match domain.
fn orient_snapshot_integer_suffix(
    branches: &[(Expr, Expr)],
    ctx: &dyn crate::SortContext,
) -> Option<Expr> {
    use crate::{
        builder as b,
        canonical_order::{canonical_order_compare, orient_ordered_expression},
    };
    let candidate = |prefix: &[(Expr, Expr)],
                     field: &Expr,
                     cut: num_bigint::BigInt,
                     above: bool,
                     yes: &Expr,
                     no: &Expr| {
        let (upper, lower) = if above { (yes, no) } else { (no, yes) };
        [
            (
                b::gt(field.clone(), b::lit_integer(cut.clone())),
                upper,
                lower,
            ),
            (b::lt(field.clone(), b::lit_integer(cut + 1)), lower, upper),
        ]
        .into_iter()
        .map(|(guard, value, default)| {
            let mut arms = prefix.to_vec();
            arms.push((orient_ordered_expression(&guard, ctx), value.clone()));
            b::case_when(arms, default.clone())
        })
        .min_by(|left, right| canonical_order_compare(left, right, ctx))
    };
    let ((last_guard, fallback), prior) = branches.split_last()?;
    let explicit_default = last_guard.as_bool() == Some(true);
    let comparisons = if explicit_default { prior } else { branches };
    if let [earlier @ .., (guard, yes), (other, no)] = comparisons {
        if let (Some((field, cut, above)), Some((other_field, other_cut, other_above))) =
            (integer_halfline(guard), integer_halfline(other))
        {
            if field == other_field
                && cut == other_cut
                && above != other_above
                && snapshot_field_is_present(field, earlier, ctx)
            {
                return candidate(earlier, field, cut, above, yes, no);
            }
        }
    }
    if !explicit_default {
        return None;
    }
    let ((guard, selected), earlier) = prior.split_last()?;
    let (field, cut, above) = integer_halfline(guard)?;
    // A preceding bound on this field may narrow the remaining integer
    // domain. A complete two-way cut over the full domain would then miss
    // candidates specific to the narrowed domain, such as equality.
    if !snapshot_field_is_present(field, earlier, ctx)
        || ({
            normalizer_feedback::expect_condition(earlier.iter().any(|(guard, _)| {
            integer_halfline(guard).is_some_and(|(previous, _, _)| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:980:68", None, None))
        }), false, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/normalize/casewhen.rs:968:12");
            false
        })
    {
        return None;
    }
    candidate(earlier, field, cut, above, selected, fallback)
}

/// 嵌套 CaseWhen 展平：若 branch value 是 CaseWhen，展开为笛卡尔积。
///
/// `(outer_cond, CaseWhen[(ic1, v1), (ic2, v2), ..., (true, vn)])`
/// → `(outer_cond && ic1, v1), (outer_cond && ic2, v2), ..., (outer_cond, vn)`
///
/// 最后一个 inner branch 的 cond 一定是 `true`（builder::case_when 保证），
/// 所以 `outer_cond && true` 化简为 `outer_cond`，此处直接复用 outer_cond。
// At a certified exact integer point, a branch that matches the other
// total value is redundant. Do not substitute into partial operands,
// calls, relation bodies, floating point operations or word operators.
fn redundant_integer_point_arm(branches: &[(Expr, Expr)]) -> Option<Expr> {
    use crate::{builder as b, BinOpKind as B, Lit};
    let [(condition, yes), (always, no)] = branches else {
        return None;
    };
    if always.as_bool() != Some(true) {
        return None;
    }
    let (op, left, right) = condition.as_binop()?;
    let (point_value, generic_value) = match op {
        B::Eq => (yes, no),
        B::Ne => (no, yes),
        _ => return None,
    };
    let is_integer = |value: &Expr| value.as_lit().and_then(Lit::as_integer).is_some();
    let (subject, point) = if is_integer(right) {
        (left, right)
    } else {
        (right, left)
    };
    if subject.as_sym_var().is_none()
        || !is_integer(point)
        || !super::integer_ac::total_integer(subject)
        || !super::integer_ac::total_integer(generic_value)
        || !super::integer_ac::total_integer(point_value)
    {
        return None;
    }
    fn at(value: &Expr, subject: &Expr, point: &Expr) -> Expr {
        if value == subject {
            return point.clone();
        }
        // Both roots passed total_integer, which admits only Add, Sub and Mul
        // as binary nodes and checks both operands recursively.
        if let Some((op, left, right)) = value.as_binop() {
            return b::binop_public(op, at(left, subject, point), at(right, subject, point));
        }
        value.clone()
    }
    (crate::normalize(at(generic_value, subject, point))
        == crate::normalize(at(point_value, subject, point)))
    .then(|| generic_value.clone())
}

// A comparison of a bare Count is total on the same acquired snapshot
// used by its empty test. Reuse the OR absorption without moving any
// acquisition, filtered projection or unrelated nullable read.
fn redundant_cardinality_arm(expr: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
    use crate::RelationAggregateKind::{Count, Exists};

    let ([(guard, yes)], no) = expr.as_total_case_when()? else {
        return None;
    };
    let (presence, on_empty, on_present) = match guard.as_not() {
        Some(presence) => (presence, yes, no),
        None => (guard, no, yes),
    };
    // The acquired length is zero on the empty domain of the same snapshot.
    if matches!(
        (on_present.as_relation_aggregate(), presence.as_relation_aggregate()),
        (Some((Count, rows, None, None)), Some((Exists, tested, _, _)))
            if ({ normalizer_feedback::expect_condition(tested == rows, true, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/normalize/casewhen.rs:1048:16"); true })
    ) && on_empty.as_lit() == Some(&Lit::Int(0))
        && ctx.is_total_integer_relation_observation(on_present)
    {
        return Some(on_present.clone());
    }
    if let (Some(yes), Some(no)) = (yes.as_bool(), no.as_bool()) {
        if yes != no
            && (super::relation::relation_count_bound(guard).is_some()
                || matches!(
                    guard.as_relation_aggregate(),
                    Some((crate::RelationAggregateKind::Exists, _, _, _))
                ))
        {
            return Some(if yes {
                guard.clone()
            } else {
                crate::builder::not(guard.clone())
            });
        }
    }
    if yes.as_bool() == Some(true) {
        return super::boolean::absorbed_cardinality_disjunction(guard, no);
    }
    if no.as_bool() == Some(true) {
        let opposite = crate::builder::not(guard.clone());
        return super::boolean::absorbed_cardinality_disjunction(&opposite, yes);
    }
    None
}

fn collapse_two_value_exhaustive_to_default(
    branches: &[(Expr, Expr)],
    ctx: &dyn crate::sort_context::SortContext,
) -> Option<Expr> {
    if branches.len() < 3 {
        return None;
    }
    let (last_cond, default_value) = branches.last()?;
    if last_cond.as_bool() != Some(true)
        || !branches
            .iter()
            .all(|(guard, _)| super::boolean_casewhen::total_value(guard))
    {
        return None;
    }
    let mut values = branches.iter().map(|(_, value)| value);
    let distinct = values.find(|value| *value != default_value)?;
    if values.any(|value| value != default_value && value != distinct) {
        return None;
    }
    // This CASE is complete. Union the effective domains for the non-default
    // value; never use the raw guards across different earlier payloads.
    let effective = first_match_effective_domains(branches);
    let guard = branches
        .iter()
        .zip(effective)
        .filter_map(|((_, value), domain)| (value == distinct).then_some(domain))
        .reduce(crate::builder::or)?;
    let guard = crate::normalize_with(guard, ctx);
    let candidate =
        crate::builder::case_when(vec![(guard, distinct.clone())], default_value.clone());
    let original = Expr::new(ExprKind::CaseWhen {
        branches: branches.to_vec(),
    });
    crate::canonical_order_compare(&candidate, &original, ctx)
        .is_lt()
        .then_some(candidate)
}

fn first_match_effective_domains(branches: &[(Expr, Expr)]) -> Vec<Expr> {
    let mut remaining = crate::builder::lit_bool(true);
    let mut out = Vec::with_capacity(branches.len());
    for (cond, _) in branches {
        let (effective, later) = crate::builder::first_match_domains(remaining, cond);
        out.push(effective);
        remaining = later;
    }
    out
}

fn remove_tested_default_arm(expr: &Expr) -> Option<Expr> {
    let (arms, fallback) = expr.as_total_case_when()?;
    for (index, (guard, value)) in arms.iter().enumerate() {
        let later = &arms[index + 1..];
        if value != fallback
            || later.is_empty()
            || ({
                normalizer_feedback::expect_condition(guard.may_observe_sql_unknown(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:1143:53");
                false
            })
        {
            continue;
        }
        let facts = flatten_and(guard);
        let tested_false = later.iter().all(|(test, _)| {
            if test.may_observe_sql_unknown() { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:1148:47", None, None) }
            let mut false_factor = false;
            for factor in flatten_and(test) {
                if facts.contains(&factor) {
                    continue;
                }
                if !facts.iter().any(|fact| {
                    fact.as_not() == Some(&factor) || factor.as_not() == Some(fact)
                }) {
                    return false;
                }
                false_factor = true;
            }
            false_factor
        });
        // The removed arm returned the default and had already tested
        // every fact a later guard can read on that path.
        if tested_false {
            let mut retained = arms.to_vec();
            retained.remove(index);
            return Some(crate::builder::case_when(retained, fallback.clone()));
        }
    }
    None
}

fn flatten_guarded_fallback(expr: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
    let ([(condition, selected)], fallback) = expr.as_total_case_when()? else {
        return None;
    };
    let (earlier, test) = condition.as_total_case_when()?;
    if ({
        normalizer_feedback::expect_condition(earlier.is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:1181:8");
        false
    }) || !earlier
        .iter()
        .all(|(_, outcome)| outcome.as_bool() == Some(false))
    {
        return None;
    }
    // The early tests still run first. A failed early test is the
    // prerequisite for evaluating the next test or the final selected value.
    let mut arms = Vec::with_capacity(earlier.len() + 1);
    arms.extend(
        earlier
            .iter()
            .map(|(guard, _)| (guard.clone(), fallback.clone())),
    );
    arms.push((test.clone(), selected.clone()));
    let candidate = crate::builder::case_when(arms, fallback.clone());
    crate::canonical_order_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
}

fn flatten_selected_case(expr: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
    let ([(outer, selected)], skipped) = expr.as_total_case_when()? else {
        return None;
    };
    let selector = outer.as_not().unwrap_or(outer);
    if !(match selector.as_sym_var() {
        Some(crate::SymVarOrigin::Parameter {
            name,
            primitive_type,
        }) => {
            ({
                normalizer_feedback::expect_condition(
                    (primitive_type == "boolean"),
                    true,
                    "unobserved condition R207",
                );
                !name.starts_with('$')
            }) && (!name.contains(['.', '[', ']']))
        }
        _ => false,
    }) || skipped.as_case_when().is_some()
    {
        return None;
    }
    let (inside, fallback) = selected.as_total_case_when()?;
    let first = crate::normalize_with(crate::builder::not(outer.clone()), ctx);
    let mut parts = vec![(first, skipped.clone())];
    for (guard, value) in inside {
        // Only the actually proved outer selector can be removed; no
        // other nested observation is moved or removed.
        let remaining: Vec<_> = flatten_and(guard)
            .into_iter()
            .filter(|test| test != outer)
            .collect();
        let guard = rebuild_and(&remaining);
        parts.push((guard, value.clone()));
    }
    let candidate = crate::builder::case_when(parts, fallback.clone());
    crate::canonical_order_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
}

/// Recover the common selector before dropping the last proved guard.
/// The caller must already have proved these original outcome domains
/// collectively exhaustive. The candidate evaluates the inner guards
/// only after the original complementary selector missed.
pub fn covered_return_selector_candidate(
    earlier: &[(Expr, Expr)],
    last: &(Expr, Expr),
) -> Option<Expr> {
    let (guard, value) = last;
    let inner = selector_tail_parts(earlier, guard, true)?;
    Some(selector_tail_value(inner, guard, value))
}

fn selector_tail_parts(
    earlier: &[(Expr, Expr)],
    outside: &Expr,
    covered: bool,
) -> Option<Vec<(Expr, Expr)>> {
    fn closed_guard(guard: &Expr, covered: bool) -> bool {
        guard.as_bool().is_some()
            || super::boolean_domains::is_closed_boolean(guard)
            || super::integer_ranges::is_closed_integer_guard(guard)
            || (covered
                && match guard.as_binop() {
                    Some((crate::BinOpKind::And | crate::BinOpKind::Or, left, right)) => {
                        closed_guard(left, true) && closed_guard(right, true)
                    }
                    _ => guard
                        .as_not()
                        .is_some_and(|value| closed_guard(value, true)),
                })
    }
    if earlier.len() < 2 {
        return None;
    }
    let selector = outside.as_not()?;
    if !matches!(selector.as_sym_var(),
        Some(crate::SymVarOrigin::Parameter { name, primitive_type })
            if primitive_type == "boolean" && !name.starts_with('$')
                && !name.contains(['.', '[', ']']))
    {
        return None;
    }
    let mut inner = Vec::with_capacity(earlier.len());
    for (guard, value) in earlier {
        let terms = flatten_and(guard);
        if !terms.contains(selector) {
            return None;
        }
        let terms: Vec<_> = terms.into_iter().filter(|test| test != selector).collect();
        let remaining = rebuild_and(&terms);
        if !closed_guard(&remaining, covered) {
            return None;
        }
        inner.push((remaining, value.clone()));
    }
    Some(inner)
}

fn selector_tail_value(mut inner: Vec<(Expr, Expr)>, outside: &Expr, outside_value: &Expr) -> Expr {
    use normalizer_feedback::Invariant as _;
    let (_, fallback) = inner.pop().expect_invariant("selector tail has prior arms");
    let mut parts = vec![(outside.clone(), outside_value.clone())];
    parts.extend(inner);
    crate::builder::case_when(parts, fallback)
}

/// An unproved guarded value cannot borrow the complete-return witness.
/// Its own residual guards have to cover the selected domain.
fn factor_exhaustive_selector_tail(expr: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
    let ((outside, outside_value), earlier) = expr.as_case_when()?.split_last()?;
    let inner = selector_tail_parts(earlier, outside, false)?;
    let guards: Vec<_> = inner.iter().map(|(guard, _)| guard.clone()).collect();
    if !crate::builder::conditions_cover_all(&guards) {
        return None;
    }
    let candidate = selector_tail_value(inner, outside, outside_value);
    crate::canonical_order_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
}

fn flatten_nested_value_branches(branches: &[(Expr, Expr)]) -> (Vec<(Expr, Expr)>, bool) {
    let mut out: Vec<(Expr, Expr)> = Vec::with_capacity(branches.len());
    let mut changed = false;

    for (outer_cond, value) in branches.iter() {
        // If the inner CASE has no ELSE, exhausting its guards ends
        // in an undefined inner value; it does not resume the outer CASE.
        // Flatten only the explicit total form where no such fallthrough
        // can enter an outer sibling.
        let Some((inner_branches, fallback)) = value.as_total_case_when() else {
            out.push((outer_cond.clone(), value.clone()));
            continue;
        };
        // The member does not exist outside this guard. Keep the single
        // presence test outside the dependent comparisons.
        if inner_branches
            .iter()
            .any(|(test, _)| protects_undefined_test(outer_cond, test))
        {
            out.push((outer_cond.clone(), value.clone()));
            continue;
        }
        changed = true;
        for (inner_cond, inner_val) in inner_branches.iter() {
            out.push((
                crate::builder::and(outer_cond.clone(), inner_cond.clone()),
                inner_val.clone(),
            ));
        }
        out.push((outer_cond.clone(), fallback.clone()));
    }

    (out, changed)
}

/// OR 分支冗余消除：对每个 branch[k]，若 cond 是 OR 链，则剥除等于前序 cond 的 disjunct。
///
/// CaseWhen 按序匹配：进入 branch[k] 时，所有前序 branch cond 已经匹配失败。
/// 因此 `WHEN A THEN v1; WHEN A || B THEN v2` 的第二分支中 A 已知为 false，
/// 可化简为 `WHEN B THEN v2`。
fn map_prior_guards(
    branches: &[(Expr, Expr)],
    mut rewrite: impl FnMut(&Expr, &[&Expr]) -> Option<Expr>,
) -> (Vec<(Expr, Expr)>, bool) {
    let mut previous = Vec::with_capacity(branches.len());
    let mut out = Vec::with_capacity(branches.len());
    let mut changed = false;
    for (condition, value) in branches {
        let rewritten = rewrite(condition, &previous);
        changed |= rewritten.is_some();
        out.push((
            rewritten.unwrap_or_else(|| condition.clone()),
            value.clone(),
        ));
        previous.push(condition);
    }
    (out, changed)
}

fn strip_prev_disjuncts_from_or_guards(branches: &[(Expr, Expr)]) -> (Vec<(Expr, Expr)>, bool) {
    map_prior_guards(branches, |cond, prev_conds| {
        let previous_or = prev_conds
            .iter()
            .map(|prev_cond| (**prev_cond).clone())
            .reduce(crate::builder::or)
            .unwrap_or_else(|| crate::builder::lit_bool(false));
        let disjuncts = flatten_or(cond);
        let original_len = disjuncts.len();
        let filtered: Vec<Expr> = disjuncts
            .into_iter()
            .filter(|d| !prev_conds.iter().any(|prev| *prev == d))
            .filter(|d| !crate::builder::path_implies(d, &previous_or))
            .collect();
        (filtered.len() != original_len).then(|| rebuild_or(&filtered))
    })
}

fn merge_adjacent_same_value_branches(branches: &[(Expr, Expr)]) -> (Vec<(Expr, Expr)>, bool) {
    if branches.len() < 2 {
        return (branches.to_vec(), false);
    }

    let mut out: Vec<(Expr, Expr)> = Vec::with_capacity(branches.len());
    let mut changed = false;

    // Adjacent equal-payload arms preserve their first-match and short-circuit
    // order under an ordered OR: C1 ? V; C2 ? V; ... == (C1 || C2) ? V; ... .
    // Do not cross an intervening different payload; non-adjacent grouping is
    // handled separately using effective domains.
    // Children were already normalized in their effective domains. Do
    // not recompute payloads with the default, domain-free context.
    for (cond, value) in branches {
        if let Some((prev_cond, prev_value)) = out.last_mut() {
            if prev_value == value {
                *prev_cond = crate::builder::or(prev_cond.clone(), cond.clone());
                changed = true;
                continue;
            }
        }
        out.push((cond.clone(), value.clone()));
    }

    (out, changed)
}

fn group_same_value_effective_domains(branches: &[(Expr, Expr)]) -> (Vec<(Expr, Expr)>, bool) {
    if branches.len() < 3 {
        return (branches.to_vec(), false);
    }

    // An explicit default makes the union of all effective domains total.
    // Preserve that payload as the final default after grouping: all other
    // groups retain their exact first-match domains, so their complement is
    // precisely the original default-value domain (including earlier arms
    // with the same payload). Binary total partitions keep their established
    // orientation rule below; this extension introduces no value preference.
    let explicit_default = branches
        .last()
        .filter(|(cond, _)| cond.as_bool() == Some(true))
        .map(|(_, value)| value.clone());

    // Grouping can only remove an arm when at least one payload repeats.
    // In particular a total CASE already emitted by this rule has unique
    // payloads, so do not rebuild its effective domains on later iterations.
    if explicit_default.is_some() {
        let mut seen_values = HashSet::new();
        if branches.iter().all(|(_, value)| seen_values.insert(value)) {
            return (branches.to_vec(), false);
        }
    }

    let effective_domains = first_match_effective_domains(branches);

    // Let the complete two-value partition rule own this case. The
    // grouping pass does not insert a default into an implicit partition.
    let raw_conds: Vec<Expr> = branches.iter().map(|(cond, _)| cond.clone()).collect();
    let raw_covered = crate::builder::conditions_cover_all(&raw_conds);
    let effective_covered = crate::builder::conditions_cover_all(&effective_domains);
    if {
        let condition = raw_covered;
        if !condition {
            normalizer_feedback::expect_condition(
                (effective_covered),
                false,
                "unobserved condition R211",
            );
        }
        condition
    } {
        let values: HashSet<_> = branches.iter().map(|(_, value)| value).collect();
        if values.len() == 2 {
            return (branches.to_vec(), false);
        }
    }

    struct ValueGroup {
        value: Expr,
        first: Expr,
        later: Vec<Expr>,
    }
    let mut groups: Vec<ValueGroup> = Vec::new();
    for ((_, value), domain) in branches.iter().zip(effective_domains) {
        let domain = crate::normalize(domain);
        if domain.as_bool() == Some(false) {
            continue;
        }
        if let Some(group) = groups.iter_mut().find(|group| &group.value == value) {
            group.later.push(domain);
        } else {
            groups.push(ValueGroup {
                value: value.clone(),
                first: domain,
                later: Vec::new(),
            });
        }
    }

    // Each group already has its first effective domain. Without a
    // repeated payload, grouping cannot eliminate an arm.
    if groups.iter().all(|group| group.later.is_empty()) {
        return (branches.to_vec(), false);
    }

    let mut out: Vec<(Expr, Expr)> = groups
        .into_iter()
        .map(|group| {
            let condition = group
                .later
                .into_iter()
                .fold(group.first, crate::builder::or);
            (crate::normalize(condition), group.value)
        })
        .collect();

    if let Some(default) = explicit_default {
        // Do not OR raw branch guards: moving a later same-value arm before
        // intervening different values is valid only for effective domains.
        // Moving the default group last is safe for the same disjointness
        // reason. Preserve first occurrence among the non-default groups;
        // this is this rule's rewrite direction, not a claim that every
        // equivalent partition already has the same global normal form.
        // Each payload occurs once afterwards, and the arm count strictly
        // decreases, so this rule cannot regroup its own output.
        if let Some(index) = out.iter().position(|(_, value)| value == &default) {
            out.remove(index);
        } else {
            raise(
                Unexpected,
                "coverage blind spot: math/src/normalize/casewhen.rs:1038:16",
                None,
                None,
            )
        }
        out.push((crate::builder::lit_bool(true), default));
    }

    // A merged reachable group removes one arm. If the old default was
    // unreachable, losing that original arm pays for reattaching it.
    (out, true)
}

fn simplify_branch_conditions_under_prior_failures(
    branches: &[(Expr, Expr)],
) -> (Vec<(Expr, Expr)>, bool) {
    map_prior_guards(branches, |cond, prev_conds| {
        if cond.as_bool() == Some(true) {
            return None;
        }
        let conjuncts = flatten_and(cond);
        let original_len = conjuncts.len();
        let filtered: Vec<Expr> = conjuncts
            .into_iter()
            .filter(|conj| !prev_conds.iter().any(|prev| is_not_of(prev, conj)))
            .collect();
        (filtered.len() != original_len).then(|| rebuild_and(&filtered))
    })
}

fn dead_branch_by_covered_prev_conds(branches: &[(Expr, Expr)]) -> (Vec<(Expr, Expr)>, bool) {
    let mut out: Vec<(Expr, Expr)> = Vec::with_capacity(branches.len());
    let mut seen = HashSet::with_capacity(branches.len());
    for (cond, value) in branches {
        // Remember even earlier guards removed by the proof. An exact
        // duplicate never enters the semantic prover a second time.
        if seen.insert(cond) && !is_covered_by_previous(cond, &out) {
            out.push((cond.clone(), value.clone()));
        }
    }
    let changed = out.len() != branches.len();
    (out, changed)
}

fn is_covered_by_previous(cond: &Expr, previous: &[(Expr, Expr)]) -> bool {
    let Some(((first, _), rest)) = previous.split_first() else {
        return false;
    };

    if cond.as_bool() == Some(true) {
        let previous_conds: Vec<Expr> = previous.iter().map(|(guard, _)| guard.clone()).collect();
        return crate::builder::conditions_cover_all(&previous_conds);
    }

    let previous_or = rest.iter().fold(first.clone(), |prefix, (guard, _)| {
        crate::builder::or(prefix, guard.clone())
    });
    crate::builder::path_implies(cond, &previous_or)
}

/// 路径守卫冗余消除：对每个 branch[k]，剥除 cond 中形如 NOT(branch[j].cond) (j<k) 的 AND 项。
///
/// switch-case 按序匹配语义：branch[k] 被选中时，branch[0..k].cond 全部为 false。
/// 因此 branch[k].cond 显式包含 NOT(prev_cond) 作为 AND 项是冗余的。
fn strip_redundant_path_guards(branches: &[(Expr, Expr)]) -> (Vec<(Expr, Expr)>, bool) {
    map_prior_guards(branches, |cond, prev_conds| {
        let mut conjuncts = flatten_and(cond);
        let original_len = conjuncts.len();
        // Reprove each deletion against what remains. Two terms can use
        // each other as evidence; neither proof alone licenses dropping both.
        for index in (0..original_len).rev() {
            let term = &conjuncts[index];
            if is_not_of_any(term, prev_conds)
                || is_not_conj_implied_by_prev_failure(term, &conjuncts, prev_conds)
            {
                conjuncts.remove(index);
            }
        }
        (conjuncts.len() != original_len).then(|| rebuild_and(&conjuncts))
    })
}

/// 检查 cond 是否是 NOT(expected) 对任一 prev_cond 成立。
fn is_not_of_any(cond: &Expr, prev_conds: &[&Expr]) -> bool {
    for prev in prev_conds {
        if is_not_of(cond, prev)
            || flatten_or(prev)
                .iter()
                .any(|disjunct| {
                    use crate::BinOpKind::{And, Or};
                    // A normalized negation may already be distributed
                    // over the two-valued terms of the earlier guard.
                    is_not_of(cond, disjunct)
                        || (matches!(cond.as_binop(), Some((Or, _, _)))
                            && matches!(disjunct.as_binop(), Some((And, _, _)))
                            && super::boolean_casewhen::total_value(cond)
                            && ({ normalizer_feedback::expect_condition(super::boolean_casewhen::total_value(disjunct), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:1582:32"); true })
                            && *cond == crate::normalize(crate::builder::not(disjunct.clone())))
                })
        {
            return true;
        }
    }
    false
}

/// 检查当前分支中的 `NOT(x)` 是否可由“前序分支匹配失败 + 当前其它 conjuncts”推出。
///
/// CaseWhen 按序匹配：进入 branch[k] 时，所有 prev_cond 都为 false。
/// 若某个 prev_cond = `A && x`，而当前 cond = `A && NOT(x)`，
/// 则在当前其它条件 A 成立且 prev_cond 已失败的语境下，NOT(x) 是冗余守卫，可剥除。
///
/// 例：
///   CASE
///     WHEN A && B THEN v1
///     WHEN A && NOT(B) THEN v2
///     WHEN true THEN v3
///   END
/// →
///   CASE
///     WHEN A && B THEN v1
///     WHEN A THEN v2
///     WHEN true THEN v3
///   END
fn is_not_conj_implied_by_prev_failure(
    cond: &Expr,
    current_conjuncts: &[Expr],
    prev_conds: &[&Expr],
) -> bool {
    let current_without_cond: Vec<&Expr> =
        current_conjuncts.iter().filter(|c| *c != cond).collect();

    prev_conds.iter().any(|prev| {
        let prev_conjuncts = flatten_and(prev);

        // 找到 prev_cond 中被当前 cond 反向互补的那个 conjunct。
        //
        // 旧形态：cond = NOT(B)，prev_conjunct = B
        // 新形态：NOT(comparison) 会先归一为反比较，如 cond = a <= b，prev_conjunct = a > b
        // 二者语义一致，都表示 prev_conjunct=false。
        let Some(complemented_prev) = prev_conjuncts.iter().find(|pc| is_not_of(cond, pc)) else {
            return false;
        };

        // prev_cond 除了 complemented_prev 以外的所有 conjunct，都必须已由当前其它 conjunct 保证。
        // 这样 prev_cond=false 才能推出 complemented_prev=false，即当前 cond=true。
        prev_conjuncts
            .iter()
            .all(|pc| pc == complemented_prev || current_without_cond.iter().any(|cc| *cc == pc))
    })
}

fn is_not_of(cond: &Expr, expected_inner: &Expr) -> bool {
    match cond.kind() {
        ExprKind::UnaryOp {
            op: UnaryOpKind::Not,
            operand,
        } => operand == expected_inner || boolean_case_complement(operand, expected_inner),
        _ => {
            ({
                let condition = cond.is_comparison_complement(expected_inner)
                    || super::integer_ranges::adjacent_acquired_integer_bounds(
                        cond,
                        expected_inner,
                    );
                if !condition {
                    normalizer_feedback::expect_condition(
                        (adjacent_integer_complement(cond, expected_inner)),
                        false,
                        "unobserved condition R213",
                    );
                }
                condition
            }) || boolean_case_complement(cond, expected_inner)
        }
    }
}

/// Recognize the complement produced when Boolean CASE negation is
/// canonicalized arm-by-arm. boolean::simplify may turn
/// NOT(CASE ...) into another total CASE with identical guards and
/// inverted Boolean results, so structural NOT matching alone misses
/// the first-match domain proof.
fn boolean_case_complement(cond: &Expr, expected: &Expr) -> bool {
    {
        normalizer_feedback::expect_condition(
            (cond.may_observe_sql_unknown()),
            false,
            "unobserved condition R215",
        );
        normalizer_feedback::expect_condition(
            (expected.may_observe_sql_unknown()),
            false,
            "unobserved condition R217",
        );
    }
    let Some((cond_arms, cond_fallback)) = cond.as_total_case_when() else {
        return false;
    };
    let Some((expected_arms, expected_fallback)) = expected.as_total_case_when() else {
        return false;
    };
    cond_arms.len() == expected_arms.len()
        && cond_arms.iter().zip(expected_arms).all(
            |((cond_guard, cond_value), (expected_guard, expected_value))| {
                normalizer_feedback::expect_condition(
                    (cond_guard == expected_guard),
                    true,
                    "unobserved condition R219",
                );
                boolean_value_complement(cond_value, expected_value)
            },
        )
        && boolean_value_complement(cond_fallback, expected_fallback)
}

fn boolean_value_complement(left: &Expr, right: &Expr) -> bool {
    match (left.as_bool(), right.as_bool()) {
        (Some(left), Some(right)) => left != right,
        _ => is_not_of(left, right) || is_not_of(right, left),
    }
}

/// Two closed adjacent bounds cover the exact integer domain, but not the
/// wider number domain. Require an acquired total integer explicitly.
fn adjacent_integer_complement(a: &Expr, b: &Expr) -> bool {
    use crate::BinOpKind::{Ge, Le};
    fn closed_bound(expr: &Expr) -> Option<(crate::BinOpKind, &Expr, num_bigint::BigInt)> {
        let (op, lhs, rhs) = expr.as_binop()?;
        match op {
            Ge | Le => {
                if let Some(bound) = rhs.as_lit().and_then(crate::Lit::as_integer) {
                    Some((op, lhs, bound))
                } else {
                    lhs.as_lit()
                        .and_then(crate::Lit::as_integer)
                        .map(|bound| (if op == Ge { Le } else { Ge }, rhs, bound))
                }
            }
            _ => None,
        }
    }
    let Some((op_a, subject_a, bound_a)) = closed_bound(a) else {
        return false;
    };
    let Some((op_b, subject_b, bound_b)) = closed_bound(b) else {
        return false;
    };
    {
        {
            let condition = subject_a != subject_b;
            if !condition {
                normalizer_feedback::expect_condition(
                    (!super::integer_ac::total_integer(subject_a)),
                    true,
                    "unobserved condition R221",
                );
            }
        }
        {
            return false;
        }
    }
}

// Selecting a field of the first row under its existence guard, and a
// default on the empty path, is a single lazy FirstValue at the join.
fn first_with_default(guard: &Expr, value: &Expr, default: &Expr, empty: bool) -> Option<Expr> {
    use crate::domains::relation::{order_components, relation_exists, relation_first_value};
    let (crate::RelationAggregateKind::FirstValue, ordered, Some(select), Some(_)) =
        value.as_relation_aggregate()?
    else {
        return None;
    };
    let base = order_components(ordered).map_or(ordered, |(relation, _)| relation);
    let matches_presence = |rows| {
        let presence = relation_exists(rows);
        guard
            == &crate::normalize(if empty {
                crate::builder::not(presence)
            } else {
                presence
            })
    };
    // A dense sequence may be counted before the ordering query binds its
    // own row name. EXISTS on that same base has no row-dependent predicate.
    use crate::domains::relation::{BaseOrigin, RelationExpr};
    let dense_presence = if let RelationExpr::Base {
        name,
        origin: BaseOrigin::Sequence,
        ..
    } = base
    {
        matches_presence(RelationExpr::borrowed_sequence(name))
    } else {
        false
    };
    if matches_presence(base.clone())
        || dense_presence
        || super::relation::sum_one_presence(guard) == Some((base, !empty))
    {
        return Some(relation_first_value(
            ordered.clone(),
            select.clone(),
            default.clone(),
        ));
    }
    None
}

fn select_first_default(expr: &Expr) -> Option<Expr> {
    let (arms, otherwise) = expr.as_total_case_when()?;
    match arms {
        [(guard, yes)] => first_with_default(guard, yes, otherwise, false)
            .or_else(|| first_with_default(guard, otherwise, yes, true)),
        [(first_guard, first), (second_guard, second)] => {
            if let Some(([(pick, first_empty)], second_empty)) = first_guard.as_total_case_when() {
                if pick == second_guard {
                    let yes = first_with_default(first_empty, second, first, true)?;
                    let no = first_with_default(second_empty, otherwise, first, true)?;
                    return Some(crate::builder::case_when(vec![(pick.clone(), yes)], no));
                }
            }

            // The positive spelling returns the selected field in the first
            // two arms and puts the shared empty result last.
            let ([(pick, first_present)], second_present) = second_guard.as_total_case_when()?
            else {
                return None;
            };
            let (crate::BinOpKind::And, left, right) = first_guard.as_binop()? else {
                return None;
            };
            let same_selection = (({ normalizer_feedback::expect_condition(left == pick, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:1780:35"); true }) && ({ normalizer_feedback::expect_condition(right == second_guard, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:1780:51"); true }))
                || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:1781:20", None, None);
            if {
                normalizer_feedback::expect_condition(same_selection, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:1782:16");
                true
            } {
                let yes = first_with_default(first_present, first, otherwise, false)?;
                let no = first_with_default(second_present, second, otherwise, false)?;
                return Some(crate::builder::case_when(vec![(pick.clone(), yes)], no));
            }
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/casewhen.rs:1787:13", None, None)
        }
        _ => None,
    }
}
