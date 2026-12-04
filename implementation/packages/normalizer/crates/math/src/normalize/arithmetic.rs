//! 算术代数化简规则。
//!
//! 本模块放置 **非纯常量折叠** 的算术等价变换，例如
//! `(x - y) op 0 → x op y`。它不同于 `constant.rs`（两侧均为 Lit
//! 时直接求值），也不同于 `boolean.rs`（And/Or/Not 布尔代数）。
//!
//! ## 运算域
//!
//! 普通整数 Add/Sub/Mul 使用精确数学整数。源语言的位宽、回绕和窄化
//! 由显式 word 算子表达，不能混用其代数规则。普通差值与零的比较
//! 可比较两端，同一 subject 的精确偏移比较可消去共同项。

use crate::expr::{BinOpKind, Expr, ExprKind, Lit};

/// 算术代数化简入口。
///
/// 执行顺序：
/// 1. 先做幺元/零元化简（`simplify_identity`）——简化结构后再做后续规则。
/// 2. 再做 `(x - y) op 0 → x op y` 形变（`simplify_sub_compare_zero`）。
///
/// 幺元先行的理由：`x - 0` 先被规约为 `x`，避免后续 `(x - 0) op 0` 绕路；
/// simplify_once 的不动点迭代保证整体收敛。
pub(crate) fn simplify(expr: &Expr, ctx: &dyn crate::SortContext) -> Expr {
    if let Some(r) = simplify_identity(expr, ctx) {
        return r;
    }
    if let Some(r) = simplify_reflexive_equality(expr) {
        return r;
    }
    if let Some(r) = simplify_reference_comparison(expr) {
        return r;
    }
    if let Some(r) = simplify_same_subject_offset_comparison(expr, ctx) {
        return r;
    }
    if let Some(r) = simplify_sub_compare_zero(expr) {
        return r;
    }
    if let Some((op, left, right)) = expr.as_binop() {
        if let Some(r) = crate::domains::text::compare_length_with_zero(op, left, right) {
            return r;
        }
    }
    expr.clone()
}

/// 算术幺元/零元化简。
///
/// 规则清单：
/// - 加法幺元：`0 + x → x`、`x + 0 → x`
/// - 减法：`x - 0 → x`；同一个全域精确整数 `x - x → 0`
/// - 乘法幺元：`1 * x → x`、`x * 1 → x`
/// - 乘法零元：`0 * x → 0`、`x * 0 → 0`
///
/// 这里仅化简纯值。原调用、状态写入和异常由独立的边界／完成信息
/// 保留；该规则不授权删除这些可观察行为，也不改变输入的运算域。
fn simplify_identity(expr: &Expr, ctx: &dyn crate::SortContext) -> Option<Expr> {
    let ExprKind::BinOp { op, left, right } = expr.kind() else {
        return None;
    };
    match op {
        BinOpKind::Add => {
            if is_lit_int_zero(left) {
                return Some(right.clone());
            }
            if is_lit_int_zero(right) {
                return Some(left.clone());
            }
            if let Some(value) = restore_subtracted_term(left, right)
                .or_else(|| restore_subtracted_term(right, left))
            {
                if super::integer_ac::total_with_temporals(expr, ctx) {
                    return Some(value);
                }
            }
        }
        BinOpKind::Sub => {
            if is_lit_int_zero(right) {
                return Some(left.clone());
            }
            if super::integer_ac::total_with_temporals(expr, ctx) {
                if left == right {
                    return Some(crate::builder::lit_int(0));
                }
                if let Some(value) = remove_additive_term(left, right)
                    .or_else(|| combine_acquired_row_literals(left, right))
                {
                    return Some(value);
                }
            }
            // 0 - x 不处理：需引入 UnaryOp::Neg push-down，本模块不扩展
        }
        BinOpKind::Mul => {
            if is_lit_int_one(left) {
                return Some(right.clone());
            }
        }
        _ => {}
    }
    None
}

/// Remove one exact summand from a normalized sum. A negative literal
/// offset can wrap that sum. The caller has proved totality and exact integers.
fn remove_additive_term(sum: &Expr, term: &Expr) -> Option<Expr> {
    let (operator, left, right) = sum.as_binop()?;
    if operator == BinOpKind::Sub {
        let offset = right.as_lit()?.as_integer()?;
        return if left == term {
            Some(crate::builder::lit_integer(-offset))
        } else {
            remove_additive_term(left, term).map(|rest| crate::builder::sub(rest, right.clone()))
        };
    }
    if operator != BinOpKind::Add {
        return None;
    }
    if left == term {
        return Some(right.clone());
    }
    if right == term {
        return Some(left.clone());
    }
    if let Some(rest) = remove_additive_term(left, term) {
        return Some(crate::builder::add(rest, right.clone()));
    }
    remove_additive_term(right, term).map(|rest| crate::builder::add(left.clone(), rest))
}

/// Add back one term from a chain of exact subtractions.
fn restore_subtracted_term(difference: &Expr, term: &Expr) -> Option<Expr> {
    let (BinOpKind::Sub, left, right) = difference.as_binop()? else {
        return None;
    };
    if right == term {
        return Some(left.clone());
    }
    if let Some(rest) = remove_additive_term(right, term) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/arithmetic.rs:138:59", None, None) }
    restore_subtracted_term(left, term).map(|rest| crate::builder::sub(rest, right.clone()))
}

// The exact row subject stays inside the same ordered query. Combine
// acquired literal offsets without lifting the row out of its scope.
fn combine_acquired_row_literals(left: &Expr, right: &Expr) -> Option<Expr> {
    let (BinOpKind::Add, base, left_literal) = left.as_binop()? else {
        return None;
    };
    let right = right.as_lit()?.as_integer()?;
    let left = left_literal.as_lit()?.as_integer()?;
    let mut has_acquired_row = false;
    base.walk(&mut |node| {
        has_acquired_row |= matches!(
            node.kind(),
            ExprKind::RowValue {
                acquired_number: Some(_),
                ..
            }
        );
    });
    if !has_acquired_row {
        return None;
    }
    let rest = left - right;
    Some(crate::builder::add(
        base.clone(),
        crate::builder::lit_integer(rest),
    ))
}

fn is_lit_int_one(expr: &Expr) -> bool {
    matches!(expr.kind(), ExprKind::Lit(Lit::Int(1)))
}

/// 自反等式/不等式化简。
///
/// 规则：
/// - `x == x -> true`
/// - `x != x -> false`
///
/// 这是纯数学/Java 引用自反性定律：同一个表达式值与自身比较恒等；当前 math
/// 不建模 NaN 浮点语义，且 Java reference self equality 也恒为 true。把该规则放在
/// math normalize 层，而不是 executor 的某个 JavaBinOp 局部 fast path，能让 inline
/// helper / CaseWhen / path condition 中已经形成的比较表达式统一受益，防止布尔条件
/// 在 caller 侧继续膨胀。
fn simplify_reflexive_equality(expr: &Expr) -> Option<Expr> {
    let ExprKind::BinOp { op, left, right } = expr.kind() else {
        return None;
    };
    if left != right || expr.may_observe_sql_unknown() {
        return None;
    }
    match op {
        BinOpKind::Eq => Some(crate::builder::lit_bool(true)),
        BinOpKind::Ne => Some(crate::builder::lit_bool(false)),
        BinOpKind::Le | BinOpKind::Ge | BinOpKind::Lt | BinOpKind::Gt => { normalizer_feedback::expect_condition((left.has_exact_numeric_order()), true, "unobserved condition R180"); {
            Some(crate::builder::lit_bool(matches!(
                op,
                BinOpKind::Le | BinOpKind::Ge
            )))
        } },
        _ => None,
    }
}

/// Resolve identity only for two proven allocations or a proven allocation
/// and null. The runtime may supply stronger allocation evidence than a raw
/// expression carries. An acquired reference is never inferred fresh.
pub fn fold_allocated_reference_comparison(
    left: &Expr,
    right: &Expr,
    different: bool,
    is_allocation: impl Fn(&Expr) -> bool,
) -> Option<Expr> {
    let (subject, other) = if left.is_null() {
        (right, left)
    } else {
        (left, right)
    };
    if is_allocation(subject) && (other.is_null() || is_allocation(other)) {
        return Some(crate::builder::lit_bool((subject != other) == different));
    }
    None
}

/// Bare positive HeapRefs certify fresh allocation. Keep possibly nullable
/// heap references, but put their null test in one direction. Other
/// operands use the shared comparison order once their bindings are known.
fn simplify_reference_comparison(expr: &Expr) -> Option<Expr> {
    let (op, left, right) = expr.as_binop()?;
    if !matches!(op, BinOpKind::Eq | BinOpKind::Ne) {
        return None;
    }
    let positive = |value: &Expr| value.as_heap_ref().is_some_and(|id| id > 0);
    fold_allocated_reference_comparison(left, right, op == BinOpKind::Ne, positive).or_else(|| {
        (left.is_null() && right.as_heap_ref().is_some())
            .then(|| crate::builder::binop_public(op, right.clone(), left.clone()))
    })
}

/// Compare exact offsets after proving a common, fully acquired base.
/// Removing the base preserves the comparison in both exact numeric domains.
fn simplify_same_subject_offset_comparison(
    expr: &Expr,
    ctx: &dyn crate::SortContext,
) -> Option<Expr> {
    use std::cmp::Ordering;

    let (op, left, right) = expr.as_binop()?;
    let compare = op.comparison_test()?;
    fn decompose<'a>(expr: &'a Expr, zero: &'a Expr) -> (&'a Expr, &'a Expr) {
        if let Some((BinOpKind::Add, base, offset)) = expr.as_binop() {
            if super::decimal_ac::is_exact_literal(offset) {
                return (base, offset);
            }
        }
        (expr, zero)
    }
    let zero = crate::builder::lit_int(0);
    let (base_l, off_l) = decompose(left, &zero);
    let (base_r, off_r) = decompose(right, &zero);
    if base_l != base_r
        || !(super::integer_ac::total_integer(base_l)
            || super::decimal_ac::is_total_dense_value(base_l, ctx))
    {
        return None;
    }
    let order = crate::domains::decimal::compare_literals(off_l, off_r)?;
    Some(crate::builder::lit_bool(compare(&order, &Ordering::Equal)))
}

/// `(x - y) op 0 → x op y`。
///
/// 支持比较运算符：`> / < / >= / <= / == / !=`。
/// 对称形式先规范化方向：`0 < (x - y)` → `(x - y) > 0`。
fn simplify_sub_compare_zero(expr: &Expr) -> Option<Expr> {
    let (cmp_op, lhs, ()) = super::constraint::comparison_literal_rhs(expr.as_binop()?, |term| {
        is_lit_int_zero(term).then_some(())
    })?;
    let ExprKind::BinOp {
        op: BinOpKind::Sub,
        left: x,
        right: y,
    } = lhs.kind()
    else {
        return None;
    };

    if !x.has_exact_numeric_order() || ({ normalizer_feedback::expect_condition(!y.has_exact_numeric_order(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/arithmetic.rs:290:40"); false }) {
        return None;
    }
    Some(crate::builder::binop_public(cmp_op, x.clone(), y.clone()))
}

fn is_lit_int_zero(expr: &Expr) -> bool {
    matches!(expr.kind(), ExprKind::Lit(Lit::Int(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder as b;
    use crate::sort_context::DefaultSortContext;

    #[test]
    fn an_acquired_text_guard_keeps_its_shape_when_revisited_without_binding_names() {
        use crate::sort_context::{ObservationIdentity, SortContext};
        use std::collections::BTreeMap;

        struct StateOrder(BTreeMap<u64, ObservationIdentity>);
        impl SortContext for StateOrder {
            fn observation_identities(&self) -> Option<&BTreeMap<u64, ObservationIdentity>> {
                Some(&self.0)
            }
        }

        let context = StateOrder(BTreeMap::from([(
            1,
            ObservationIdentity::EntrySnapshot(vec!["state".into()]),
        )]));
        let state = b::sym_e_path(1, vec!["message".into()], crate::ScalarSymbolType::NullableText);
        let null_check = b::eq(b::lit_null(), state.clone());
        let empty_check = b::eq(b::lit_str(""), state.clone());
        let expected = b::or(null_check, empty_check);
        let source = b::or(b::eq(state.clone(), b::lit_str("")), b::eq(state, b::lit_null()));
        assert_eq!(crate::normalize_with(source, &context), expected);
        assert_eq!(crate::normalize(expected.clone()), expected);
    }

    #[test]
    fn fresh_reference_comparison_preserves_acquired_alias_uncertainty() {
        let fresh = b::heap_ref(1);
        let other_fresh = b::heap_ref(2);
        let acquired = b::heap_ref(-1);
        let null = b::lit_null();
        let ctx = DefaultSortContext;

        for (left, right) in [
            (fresh.clone(), null.clone()),
            (null.clone(), fresh.clone()),
            (fresh.clone(), other_fresh),
        ] {
            assert_eq!(
                simplify(&b::eq(left.clone(), right.clone()), &ctx),
                b::lit_bool(false)
            );
            assert_eq!(simplify(&b::ne(left, right), &ctx), b::lit_bool(true));
        }

        let uncertain = b::eq(fresh.clone(), acquired.clone());
        assert_eq!(simplify(&uncertain, &ctx), uncertain);
        let acquired_null = b::eq(acquired.clone(), null.clone());
        assert_eq!(simplify(&acquired_null, &ctx), acquired_null);
        assert_eq!(
            simplify(&b::eq(null, acquired.clone()), &ctx),
            acquired_null
        );
        assert_eq!(
            simplify(&b::eq(fresh.clone(), fresh), &ctx),
            b::lit_bool(true)
        );
        assert_eq!(
            simplify(&b::ne(acquired.clone(), acquired), &ctx),
            b::lit_bool(false)
        );
    }
}
