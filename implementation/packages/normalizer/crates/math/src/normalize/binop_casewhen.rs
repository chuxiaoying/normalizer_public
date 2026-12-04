//! Keep arithmetic around CASE unless bounded arm-local reduction makes the
//! entire value smaller. Two independent CASEs never form a cross product.

use crate::{
    builder as b,
    domains::decimal,
    expr::{Expr, ExprKind},
    BinOpKind, SortContext, SymVarOrigin, UnaryOpKind,
};
use normalizer_feedback::{raise, PanicKind::Unexpected};

pub(crate) fn simplify(expr: &Expr, ctx: &dyn SortContext) -> Expr {
    try_simplify(expr, ctx).unwrap_or_else(|| expr.clone())
}

fn try_simplify(expr: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
    let ExprKind::BinOp { op, left, right } = expr.kind() else {
        return None;
    };

    let left_case = left.as_case_when();
    let right_case = right.as_case_when();
    if left_case.is_some() && right_case.is_some() {
        // Identity cancellation is not a cross product. Check the whole
        // acquired value, including every guard and a real fallback: two
        // identical partial CASEs still have an unobserved domain.
        if *op == BinOpKind::Sub
            && left == right
            && ({
                normalizer_feedback::expect_condition(acquired_integer(left, ctx), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:27:54");
                true
            })
        {
            return Some(b::lit_int(0));
        }
        let operator = match op {
            BinOpKind::Add => decimal::Operator::Add,
            BinOpKind::Sub => decimal::Operator::Sub,
            BinOpKind::Mul => decimal::Operator::Mul,
            _ => return None,
        };
        return reduce_same_partition(expr, operator, left, right, ctx);
    }

    if matches!(op, BinOpKind::Eq | BinOpKind::Ne) {
        if let Some(candidate) = reduce_text_comparison(expr, *op, left, right, ctx) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:40:86", None, None)
        }
    }

    if *op == BinOpKind::Add {
        if let Some(candidate) = reduce_text_concatenation(expr, left, right, ctx) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:46:84", None, None)
        }
    }

    if matches!(op, BinOpKind::Add | BinOpKind::Sub | BinOpKind::Mul) || op.comparison().is_some() {
        return reduce_integer_case(expr, *op, left, right, ctx);
    }
    None
}

/// Zip two complete selections only when their acquired Boolean partition is
/// the same. No guard is added, and no operand leaves its original domain.
fn reduce_same_partition(
    original: &Expr,
    op: decimal::Operator,
    left: &Expr,
    right: &Expr,
    ctx: &dyn SortContext,
) -> Option<Expr> {
    let ([(guard, left_yes)], left_no) = left.as_total_case_when()? else {
        return None;
    };
    let ([(right_guard, right_yes)], right_no) = right.as_total_case_when()? else {
        return None;
    };
    if guard != right_guard
        || ({
            normalizer_feedback::expect_condition([left, right]
            .into_iter()
            .any(|expr| ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(expr.size() > 2048, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:75:25"); false }), false, "coverage blind spot: eb29e503a:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:71:25"); false }), false, "coverage blind spot: ab564fb99:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:71:25"); false }) || expr.depth() > 48), false, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:69:12");
            false
        })
        || !acquired_guard(guard, ctx)
        || ({
            normalizer_feedback::expect_condition([left_yes, left_no, right_yes, right_no]
            .into_iter()
            .any(|expr| {
                !acquired_integer(expr, ctx)
                    && !(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(expr.has_dense_number_type(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:81:26"); true }), true, "coverage blind spot: eb29e503a:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:77:26"); true }), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:77:26"); true }) && super::exact_acquired_arithmetic(expr, ctx))
            }), false, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:73:12");
            false
        })
    {
        return None;
    }
    let nodes = left.size().saturating_add(right.size()).saturating_add(2);
    if !super::consume_candidate_budget(nodes, nodes) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:87:55", None, None)
    }
    let run = |a: &Expr, b: &Expr| {
        let applied = decimal::binary(op, a.clone(), b.clone());
        let folded = super::constant::fold(&applied);
        let reduced = super::arithmetic::simplify(&folded, ctx);
        super::integer_ac::simplify(&reduced, ctx)
    };
    let candidate = b::case_when(
        vec![(guard.clone(), run(left_yes, right_yes))],
        run(left_no, right_no),
    );
    crate::canonical_order::canonical_cost_compare(&candidate, original, ctx)
        .is_lt()
        .then_some(candidate)
}

/// A constant suffix or prefix can be folded with each literal of a total,
/// acquired text choice. Keep the original concatenation operand order.
fn reduce_text_concatenation(
    original: &Expr,
    left: &Expr,
    right: &Expr,
    ctx: &dyn SortContext,
) -> Option<Expr> {
    let (choice, fixed, choice_on_left) = if left.as_case_when().is_some() {
        (left, right, true)
    } else {
        (right, left, false)
    };
    let (arms, fallback) = choice.as_total_case_when()?;
    if choice.size() <= 2048
        && choice.depth() <= 48
        && fixed.as_lit().is_some_and(crate::Lit::is_text)
        && fallback.as_lit().is_some_and(crate::Lit::is_text)
    {
        normalizer_feedback::expect_condition(
            !arms.iter().all(|(guard, value)| {
                acquired_guard(guard, ctx) && value.as_lit().is_some_and(crate::Lit::is_text)
            }),
            true,
            "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:123:12",
        );
    }
    None
}

/// Compare a fully acquired, total selection of text literals with one text
/// constant. Only the Boolean partition remains; no effect is re-evaluated.
fn reduce_text_comparison(
    original: &Expr,
    op: BinOpKind,
    left: &Expr,
    right: &Expr,
    ctx: &dyn SortContext,
) -> Option<Expr> {
    let (choice, fixed) = if left.as_case_when().is_some() {
        (left, right)
    } else {
        (right, left)
    };
    let (arms, fallback) = choice.as_total_case_when()?;
    if choice.size() > 2048
        || ({
            normalizer_feedback::expect_condition(choice.depth() > 48, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:165:32");
            false
        })
        || ({
            normalizer_feedback::expect_condition(!arms.iter().all(|(g, _)| acquired_guard(g, ctx)), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:165:55");
            false
        })
    {
        return None;
    }
    let fixed = fixed.as_lit()?.text_units()?;
    let compared = |value: &Expr| {
        let equal = value.as_lit()?.text_units()? == fixed;
        Some(if op == BinOpKind::Eq { equal } else { !equal })
    };
    let fallback = compared(fallback)?;
    let branches = arms
        .iter()
        .map(|(guard, value)| Some((guard.clone(), b::lit_bool(compared(value)?))))
        .collect::<Option<Vec<_>>>()?;
    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:178:5", None, None);
}

/// A rejected candidate never escapes this local phase. Its guards and first-match
/// order are identical to the original CASE, even when the latter is partial.
fn reduce_integer_case(
    expr: &Expr,
    op: BinOpKind,
    left: &Expr,
    right: &Expr,
    ctx: &dyn SortContext,
) -> Option<Expr> {
    let (case, fixed, case_on_left) = match (left.as_case_when(), right.as_case_when()) {
        (Some(_), None) => (left, right, true),
        (None, Some(_)) => (right, left, false),
        _ => return None,
    };
    let branches = case.as_case_when()?;
    if [case, fixed]
        .into_iter()
        .any(|value| value.size() > 2048 || value.depth() > 48)
        || !acquired_integer(fixed, ctx)
        || !branches
            .iter()
            .all(|(guard, value)| acquired_guard(guard, ctx) && acquired_integer(value, ctx))
    {
        return None;
    }
    let projected_nodes = case.size().saturating_add(
        branches
            .len()
            .saturating_mul(1usize.saturating_add(fixed.size())),
    );
    if !super::consume_candidate_budget(projected_nodes, projected_nodes) {
        return None;
    }
    let mut result = branches
        .iter()
        .map(|(guard, value)| {
            let (a, b) = if case_on_left {
                (value, fixed)
            } else {
                (fixed, value)
            };
            let operation = b::binop_public(op, a.clone(), b.clone());
            // These are local, terminating rules, not a new normalization scope.
            let folded = super::constant::fold(&operation);
            let reduced = super::arithmetic::simplify(&folded, ctx);
            let reduced = if op.comparison().is_some() {
                super::integer_ranges::strict_endpoint(&reduced).unwrap_or(reduced)
            } else {
                super::integer_ac::simplify(&reduced, ctx)
            };
            (guard.clone(), reduced)
        })
        .collect::<Vec<_>>();
    let last = result.pop()?;
    let candidate = b::normal_return_case_when(result, last);
    crate::canonical_order::canonical_cost_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
}

fn acquired_parameter(name: &str) -> bool {
    // Checked source fields use P paths (e.g. request.value) after their
    // evaluation; internal state, staged host observations and position
    // witnesses are not proof that another path may read the value.
    !name.starts_with('$') && !name.contains(['[', ']'])
}

fn acquired_integer(value: &Expr, ctx: &dyn SortContext) -> bool {
    if let Some((arms, fallback)) = value.as_total_case_when() {
        return ({ normalizer_feedback::expect_condition(acquired_integer(fallback, ctx), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:259:16"); true })
            && arms
                .iter()
                .all(|(guard, value)| ({ normalizer_feedback::expect_condition(acquired_guard(guard, ctx), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:262:39"); true }) && acquired_integer(value, ctx));
    }
    if !super::integer_ac::total_integer(value) {
        return false;
    }
    // The host uses Parameter storage for staged reads too.
    let mut acquired = true;
    value.walk(&mut |expr| {
        if let Some(SymVarOrigin::Parameter { name, .. }) = expr.as_sym_var() {
            acquired &= acquired_parameter(name);
        }
    });
    acquired
}

fn acquired_text(value: &Expr) -> bool {
    if value.as_lit().is_some_and(crate::Lit::is_text) {
        return true;
    }
    if let Some(SymVarOrigin::Parameter {
        name,
        primitive_type,
    }) = value.as_sym_var()
    {
        return primitive_type == "text" && acquired_parameter(name);
    }
    // Registered trim is total for acquired non-null text. Other calls
    // may depend on a completion guard and need separate evidence.
    if let Some((key, [input])) = value.as_call() {
        return ({
            normalizer_feedback::expect_condition(crate::func_name(key) == crate::domains::text::TRIM_KEY, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:287:16");
            true
        }) && acquired_text(input);
    }
    false
}

fn acquired_guard(value: &Expr, ctx: &dyn SortContext) -> bool {
    if value.as_bool().is_some() {
        return true;
    }
    if let Some(SymVarOrigin::Parameter {
        name,
        primitive_type,
    }) = value.as_sym_var()
    {
        return {
            normalizer_feedback::expect_condition(
                (primitive_type == "boolean"),
                true,
                "unobserved condition R186",
            );
            acquired_parameter(name)
        };
    }
    if let Some(SymVarOrigin::External {
        binding_id,
        path,
        primitive_type,
    }) = value.as_sym_var()
    {
        return ({
            normalizer_feedback::expect_condition(primitive_type == "boolean", true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:309:16");
            true
        }) && ({
            normalizer_feedback::expect_condition(path.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:310:16");
            true
        }) && ctx
            .observation_identities()
            .and_then(|identities| identities.get(binding_id))
            .is_some_and(|identity| {
                matches!(identity, crate::ObservationIdentity::EntrySnapshot(_))
            });
    }
    if let Some((UnaryOpKind::Not, operand)) = value.as_unary_op() {
        return acquired_guard(operand, ctx);
    }
    match value.as_binop() {
        Some((BinOpKind::And | BinOpKind::Or, left, right)) => {
            ({
                normalizer_feedback::expect_condition(acquired_guard(left, ctx), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:321:13");
                true
            }) && acquired_guard(right, ctx)
        }
        Some((op, left, right)) => {
            normalizer_feedback::expect_condition(
                (op.swapped_comparison().is_some()),
                true,
                "unobserved condition R188",
            );
            {
                acquired_integer(left, ctx)
                    && ({
                        normalizer_feedback::expect_condition(acquired_integer(right, ctx), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/binop_casewhen.rs:324:44");
                        true
                    })
                    || (matches!(op, BinOpKind::Eq | BinOpKind::Ne)
                        && acquired_text(left)
                        && acquired_text(right))
            }
        }
        _ => false,
    }
}
