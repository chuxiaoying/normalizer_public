//! MA-04 / CF-10: expand a complete Boolean CASE only when every
//! inspected condition and result is a total value in the current scope.
//! A Boolean result type alone does not establish receipt availability.

use normalizer_feedback::{raise, PanicKind::Unexpected};
use super::logical_chain::{flatten_and, rebuild_and, rebuild_or};
use crate::expr::{BinOpKind, Expr, ExprKind, Lit, UnaryOpKind};

pub(super) fn total_value(expr: &Expr) -> bool {
    total_value_with_context(expr, &crate::DefaultSortContext)
}

pub(super) fn total_value_with_context(expr: &Expr, ctx: &dyn crate::SortContext) -> bool {
    match expr.kind() {
        ExprKind::Lit(_) => true,
        ExprKind::SymVar {
            origin:
                crate::SymVarOrigin::Parameter {
                    name,
                    primitive_type,
                },
        } => {
            (!name.starts_with('$')
                && !name.contains(['.', '[', ']'])
                && matches!(
                    primitive_type.as_str(),
                    "boolean" | "integer" | "text" | "text?" | crate::domains::decimal::VALUE_TAG
                ))
                || (primitive_type == "boolean" && ctx.is_total_boolean_parameter_projection(name))
        }
        ExprKind::SymVar {
            origin:
                crate::SymVarOrigin::External {
                    binding_id,
                    path,
                    primitive_type,
                },
        } => {
            path.is_empty()
                && matches!(primitive_type.as_str(), "boolean" | "integer")
                && ctx.is_total_receipt_value(*binding_id)
        }
        ExprKind::HeapRef(id) => ctx.heap_binding_identity(*id).is_some(),
        ExprKind::RelationAggregate { .. } => ctx.is_total_integer_relation_observation(expr),
        ExprKind::UnaryOp { operand, .. } => total_value_with_context(operand, ctx),
        ExprKind::BinOp { left, right, .. } => {
            total_value_with_context(left, ctx) && total_value_with_context(right, ctx)
        }
        ExprKind::CaseWhen { .. } => expr.as_total_case_when().is_some_and(|(arms, fallback)| {
            total_value_with_context(fallback, ctx)
                && arms.iter().all(|(guard, value)| {
                    total_value_with_context(guard, ctx) && total_value_with_context(value, ctx)
                })
        }),
        ExprKind::Call { .. } => {
            matches!(
                crate::domains::decimal::view(expr),
                Some(crate::domains::decimal::View::Literal(..))
            )
                || crate::domains::integer_quotient::dividend_with_nonzero_literal_divisor(expr)
                    .is_some_and(|dividend| {
                        ({ normalizer_feedback::expect_condition(super::integer_ac::exact_business_integer(dividend, ctx), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_casewhen.rs:62:25"); true })
                            && total_value_with_context(dividend, ctx)
                    })
        }
        // An acquisition, a lookup, or another partial expression must stay
        // within the source-selected arm unless the caller proves otherwise.
        _ => false,
    }
}

pub(crate) fn simplify(expr: &Expr, ctx: &dyn crate::SortContext) -> Expr {
    // Only a complete Boolean value can become a total OR expression. A
    // partial CASE must remain undefined outside its selected domain.
    let Some((arms, fallback)) = expr.as_total_case_when() else {
        return expr.clone();
    };
    if let [(guard, selected)] = arms {
        if is_boolean_expr_in(guard, ctx) && ({ normalizer_feedback::expect_condition(!guard.may_observe_sql_unknown(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_casewhen.rs:79:46"); true }) {
            // Both spellings evaluate the same guard once. Keeping the
            // guard as a subtree also keeps any inner receipt protection.
            match (selected.as_bool(), fallback.as_bool()) {
                (Some(true), Some(false)) => return guard.clone(),
                (Some(false), Some(true)) => return crate::builder::not(guard.clone()),
                _ => {}
            }
        }
    }
    if matches!(arms, [(_, selected)] if is_boolean_expr_in(selected, ctx))
        && fallback.as_bool() == Some(false)
        && ({ normalizer_feedback::expect_condition(!expr.may_observe_sql_unknown(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_casewhen.rs:91:12"); true })
        && ({ normalizer_feedback::expect_condition(crate::domains::completion::requires_disjoint_outcomes(expr), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_casewhen.rs:92:12"); false })
    { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_casewhen.rs:93:5", None, None) }
    if let Some(reduced) = remove_repeated_guard_facts(arms, fallback) {
        return reduced;
    }
    if !total_value_with_context(expr, ctx)
        || !arms.iter().all(|(_, value)| is_boolean_expr_in(value, ctx))
        || !is_boolean_expr_in(fallback, ctx)
    {
        return expr.clone();
    }

    // A literal fallback contributes only the complement of the one
    // selected guard (or contributes nothing). Compare the reduced
    // candidate, not an expanded expression with removable literal terms.
    if let [(guard, selected)] = arms {
        let candidate = match fallback.as_bool() {
            Some(true) => Some(crate::builder::or(crate::builder::not(guard.clone()), selected.clone())),
            Some(false) => Some(crate::builder::and(guard.clone(), selected.clone())),
            None => None,
        };
        if let Some(candidate) = candidate {
            if crate::canonical_order_compare(&candidate, expr, ctx).is_lt() {
                return candidate;
            } else { raise(Unexpected, "coverage blind spot: math/src/normalize/boolean_casewhen.rs:86:16", None, None) }
        }
    } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/math/src/normalize/boolean_casewhen.rs:107:5", None, None) }

    // 展开为 OR-of-AND：每个 branch 生成一个 AND 项 (path_cond AND value)
    // 其中 path_cond = 前面 branches.cond 全部 NOT 后 AND 当前 cond（若 cond 是 true，省略当前 cond）
    let mut or_terms: Vec<Expr> = Vec::with_capacity(arms.len() + 1);
    let mut accumulated_negation: Vec<Expr> = Vec::new();

    for (guard, value) in arms
        .iter()
        .map(|(guard, value)| (Some(guard), value))
        .chain(std::iter::once((None, fallback)))
    {
        let guard = guard.filter(|guard| guard.as_bool() != Some(true));
        let mut conjuncts: Vec<Expr> = accumulated_negation.clone();
        if let Some(guard) = guard {
            conjuncts.push(guard.clone());
        }
        conjuncts.push(value.clone());
        or_terms.push(rebuild_and(&conjuncts));

        // An earlier TRUE arm masks every later arm, including the fallback.
        let Some(guard) = guard else {
            break;
        };
        accumulated_negation.push(crate::builder::not(guard.clone()));
    }

    let candidate = rebuild_or(&or_terms);
    // Duplicated guards may themselves own CASE arms. Count the entire
    // rebuilt tree; removing the outer CASE alone does not prove progress.
    if crate::canonical_order_compare(&candidate, expr, ctx).is_lt() {
        candidate
    } else {
        expr.clone()
    }
}

// A previously tested predicate is still known in the effective arm.
// Remove only the matching Boolean factor, leaving every protected read
// and the controlling CASE in its original place.
fn remove_repeated_guard_facts(arms: &[(Expr, Expr)], fallback: &Expr) -> Option<Expr> {
    use crate::builder as b;

    let mut preceding = Vec::with_capacity(arms.len());
    let mut changed = false;
    let mut strip = |value: &Expr, previous: &[Expr], selected: Option<&Expr>| {
        let Some((BinOpKind::And, ..)) = value.as_binop() else {
            return value.clone();
        };
        let mut factors = flatten_and(value);
        let original = factors.len();
        factors.retain(|factor| !previous.contains(factor) && selected != Some(factor));
        changed |= factors.len() != original;
        rebuild_and(&factors)
    };
    let output = arms
        .iter()
        .map(|(guard, value)| {
            let selected = (!guard.may_observe_sql_unknown()).then_some(guard);
            let reduced = strip(value, &preceding, selected);
            if let Some(guard) = selected {
                preceding.push(
                    guard.as_not().cloned()
                        .or_else(|| crate::domains::completion::failure_domain_of_typed_return(guard))
                        .unwrap_or_else(|| b::not(guard.clone())),
                );
            } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/math/src/normalize/boolean_casewhen.rs:178:13", None, None) }
            (guard.clone(), reduced)
        })
        .collect();
    let fallback = strip(fallback, &preceding, None);
    changed.then(|| b::case_when(output, fallback))
}

#[cfg(test)]
mod tests {
    use crate::{builder as b, domains::completion, normalize, ScalarSymbolType};

    #[test]
    fn guard_protection_survives_removing_its_repeated_test() {
        let earlier = b::external_completion(4);
        let later = b::external_completion(5);
        let normal = completion::closed_return(earlier.clone(), &["FirstFailure"]);
        let failed = completion::is_throw(earlier, "FirstFailure");
        let after = completion::is_throw(later, "LaterFailure");
        let guarded = b::case_when(vec![(normal.clone(), b::lit_bool(false))], after.clone());
        let redundant = b::case_when(vec![(normal, b::lit_bool(false))], b::and(failed, after));
        let wrapped = b::case_when(vec![(redundant, b::lit_bool(true))], b::lit_bool(false));

        assert_eq!(normalize(wrapped), guarded);
        assert_eq!(normalize(guarded.clone()), guarded);

        let flag = b::param("enabled", ScalarSymbolType::Boolean);
        let inverse = b::case_when(vec![(flag.clone(), b::lit_bool(false))], b::lit_bool(true));
        assert_eq!(normalize(inverse), b::not(flag));
    }
}

pub(crate) fn is_boolean_expr(expr: &Expr) -> bool {
    is_boolean_expr_in(expr, &crate::DefaultSortContext)
}

fn is_boolean_expr_in(expr: &Expr, ctx: &dyn crate::SortContext) -> bool {
    if expr.contains_relation_aggregate() {
        let mut acquired = true;
        expr.walk_pruned(&mut |node| {
            if matches!(node.kind(), ExprKind::RelationAggregate { .. }) {
                acquired &= ctx.is_total_integer_relation_observation(node);
                return false;
            }
            acquired
        });
        if !acquired {
            return false;
        }
    }
    match expr.kind() {
        ExprKind::Lit(Lit::Bool(_)) => true,
        ExprKind::BinOp { op, .. } => {
            matches!(op, BinOpKind::And | BinOpKind::Or) || op.swapped_comparison().is_some()
        }
        ExprKind::UnaryOp {
            op: UnaryOpKind::Not,
            ..
        } => true,
        ExprKind::SymVar { origin } => origin.primitive_type() == "boolean",
        ExprKind::Call { key, .. } => {
            crate::domains::primitive::registry::func_return_type(*key)
                == Some(crate::Primitive::Boolean)
        }
        // Relation aggregates are lazy observations over a source domain. A
        // CASE selecting one of them must remain a CASE so branch selection
        // does not become eager AND/OR evaluation on an unselected relation.
        ExprKind::CaseWhen { .. } => expr.as_total_case_when().is_some_and(|(arms, fallback)| {
            arms.iter().all(|(_, value)| is_boolean_expr_in(value, ctx))
                && is_boolean_expr_in(fallback, ctx)
        }),
        _ => false,
    }
}
