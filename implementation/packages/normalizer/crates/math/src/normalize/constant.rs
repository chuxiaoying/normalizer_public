//! 常量折叠规则。

use crate::builder;
use crate::expr::{BinOpKind, Expr, ExprKind, IntegerRingOperator, Lit, UnaryOpKind};

/// 常量折叠和已认证 Vector 的自然域边界事实。
pub(crate) fn fold(expr: &Expr) -> Expr {
    if let Some(length) = crate::domains::composite::fold_vector_length_predicate(expr) {
        return length;
    }
    let folded = match expr.kind() {
        ExprKind::BinOp { op, left, right } => left
            .as_lit()
            .zip(right.as_lit())
            .and_then(|(a, b)| fold_binop(*op, a, b)),
        ExprKind::UnaryOp { op, operand } => fold_unary(*op, operand),
        ExprKind::Call { key, args } => fold_call(*key, args),
        _ => None,
    };
    // An inapplicable literal rule is not a second admission check. All
    // non-applicable operators, including symbolic forms, keep the same node
    // for the other normalization rules to inspect.
    folded.unwrap_or_else(|| expr.clone())
}

/// Fold calls whose pure registry contract provides a result. An actual
/// null trigger uses the same declaration as the symbolic Boolean rules.
/// Ordinary evaluators need literal operands and run before symbolic rules.
fn fold_call(
    func_key: crate::domains::primitive::registry::FuncKey,
    args: &[Expr],
) -> Option<Expr> {
    let sem = crate::domains::primitive::registry::func_semantics(func_key);
    if let Some(null_behavior) = &sem.null_behavior {
        if null_behavior
            .trigger_positions
            .iter()
            .any(|&position| args.get(position).is_some_and(Expr::is_null))
        {
            return Some(builder::lit(null_behavior.result.clone()));
        }
    }
    if let Some(evaluator) = &sem.evaluator {
        let literals = args
            .iter()
            .map(|arg| arg.as_lit().cloned())
            .collect::<Option<Vec<_>>>();
        if let Some(value) = literals.and_then(|values| evaluator(&values)) {
            return Some(builder::lit(value));
        }
    }
    crate::domains::text::repeat_trim(func_key, args)
        .or_else(|| crate::domains::text::fold_default_if_blank(func_key, args))
}

fn fold_binop(op: BinOpKind, a: &Lit, b: &Lit) -> Option<Expr> {
    use BinOpKind::*;
    use Lit::*;
    if let (Some(x), Some(y)) = (a.as_integer(), b.as_integer()) {
        return match op.integer_ring_operator() {
            Some(IntegerRingOperator::Add) => Some(builder::lit_integer(x + y)),
            Some(IntegerRingOperator::Sub) => Some(builder::lit_integer(x - y)),
            Some(IntegerRingOperator::Mul) => Some(builder::lit_integer(x * y)),
            None => op
                .comparison_test()
                .map(|compare| builder::lit_bool(compare(&x, &y))),
        };
    }
    let text_pair = a.is_text() && b.is_text();
    match (op, a, b) {
        (Add, _, _) if text_pair => {
            let mut joined = a.text_units()?;
            joined.extend(b.text_units()?);
            Some(builder::lit(Lit::from_text_units(joined)))
        }
        (Eq | Ne, _, _)
            if text_pair || matches!((a, b), (Null, _) | (_, Null) | (Bool(_), Bool(_))) =>
        {
            Some(builder::lit_bool((a == b) == (op == Eq)))
        }
        (And, Bool(x), Bool(y)) => Some(builder::lit_bool(*x && *y)),
        (Or, Bool(x), Bool(y)) => Some(builder::lit_bool(*x || *y)),

        _ => None,
    }
}

fn fold_unary(op: UnaryOpKind, operand: &Expr) -> Option<Expr> {
    match op {
        UnaryOpKind::Neg => Some(builder::lit_integer(-operand.as_lit()?.as_integer()?)),
        UnaryOpKind::Not => operand.as_bool().map(|value| builder::lit_bool(!value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_literal_comparisons_remain_unfolded() {
        let cases = [
            builder::eq(builder::lit_str("ready"), builder::lit_bool(true)),
            builder::eq(builder::lit_int(1), builder::lit_bool(true)),
            builder::ne(builder::lit_bool(true), builder::lit_int(1)),
            builder::ne(builder::lit_str("ready"), builder::lit_bool(false)),
        ];
        for expression in cases {
            assert_eq!(fold(&expression), expression);
            let (op, left, right) = expression.as_binop().unwrap();
            let normalized = crate::normalize(expression.clone());
            let (actual_op, a, b) = normalized.as_binop().expect("comparison must remain");
            assert_eq!(actual_op, op);
            assert!((a == left && b == right) || (a == right && b == left));
        }

        let text_order = builder::lt(builder::lit_str("a"), builder::lit_str("b"));
        assert_eq!(fold(&text_order), text_order);

        assert_eq!(
            fold(&builder::eq(
                builder::lit_str("ready"),
                builder::lit_str("ready")
            )),
            builder::lit_bool(true)
        );
        assert_eq!(
            fold(&builder::lt(builder::lit_int(2), builder::lit_int(3))),
            builder::lit_bool(true)
        );
        assert_eq!(
            fold(&builder::ne(builder::lit_bool(true), builder::lit_bool(false))),
            builder::lit_bool(true)
        );
        assert_eq!(
            fold(&builder::eq(builder::lit_null(), builder::lit_bool(false))),
            builder::lit_bool(false)
        );
    }
}
