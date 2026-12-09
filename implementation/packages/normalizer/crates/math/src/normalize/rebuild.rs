//! rebuild-with-children 骨架 —— 递归化简子节点后重建同型节点。

use crate::expr::{Expr, ExprKind};
use normalizer_feedback::Invariant as _;

/// 递归化简所有子表达式，用原节点的身份/运算符/FuncKey 原样重建。
pub(crate) fn rebuild_with_children_simplified(
    expr: &Expr,
    recurse: &dyn Fn(&Expr) -> Expr,
) -> Expr {
    match expr.kind() {
        // 叶子节点：无子表达式，原样返回。
        // HeapRef 也是叶子（不参与代数化简，passthrough）。
        // Pending 也是叶子（未知动态类型值的符号占位，不参与化简）。
        ExprKind::Lit(_)
        | ExprKind::SymVar { .. }
        | ExprKind::HeapRef(_)
        | ExprKind::RowValue { .. } => expr.clone(),

        ExprKind::RelationAggregate {
            kind,
            relation,
            select_expr,
            default_expr,
        } => {
            let rebuilt_relation = rebuild_relation_with_children_simplified(relation, recurse);
            let new_relation = crate::domains::relation::normalize_relation(rebuilt_relation);
            let new_select = select_expr.as_ref().map(recurse);
            let new_default = default_expr.as_ref().map(recurse);
            if &new_relation == relation.as_ref()
                && new_select.as_ref() == select_expr.as_ref()
                && new_default.as_ref() == default_expr.as_ref()
            {
                expr.clone()
            } else {
                Expr::new(ExprKind::RelationAggregate {
                    kind: *kind,
                    relation: Box::new(new_relation),
                    select_expr: new_select,
                    default_expr: new_default,
                })
            }
        }

        ExprKind::Relation(relation) => {
            let rebuilt_relation = rebuild_relation_with_children_simplified(relation, recurse);
            let new_relation = crate::domains::relation::normalize_relation(rebuilt_relation);
            if &new_relation == relation.as_ref() {
                expr.clone()
            } else {
                Expr::new(ExprKind::Relation(Box::new(new_relation)))
            }
        }

        ExprKind::Call { key, args } => {
            let new_args: Vec<Expr> = args.iter().map(|a| recurse(a)).collect();
            if new_args == *args {
                expr.clone()
            } else {
                Expr::new(ExprKind::Call {
                    key: *key,
                    args: new_args,
                })
            }
        }

        ExprKind::BinOp { op, left, right } => {
            let nl = recurse(left);
            let nr = recurse(right);
            if &nl == left && &nr == right {
                expr.clone()
            } else {
                Expr::new(ExprKind::BinOp {
                    op: *op,
                    left: nl,
                    right: nr,
                })
            }
        }

        ExprKind::UnaryOp { op, operand } => {
            let no = recurse(operand);
            if &no == operand {
                expr.clone()
            } else {
                Expr::new(ExprKind::UnaryOp {
                    op: *op,
                    operand: no,
                })
            }
        }

        // Both callers handle CASE arms in their effective domains before
        // invoking the generic same-domain child rebuild.
        ExprKind::CaseWhen { .. } => {
            normalizer_feedback::unreachable!("CASE must be rebuilt in its effective arm domains")
        }

        ExprKind::ArrayLit(items) => {
            let rebuilt: Vec<_> = items.iter().map(recurse).collect();
            if rebuilt == *items {
                expr.clone()
            } else {
                Expr::new(ExprKind::ArrayLit(rebuilt))
            }
        }
    }
}

fn rebuild_relation_with_children_simplified(
    relation: &crate::domains::relation::RelationExpr,
    recurse: &dyn Fn(&Expr) -> Expr,
) -> crate::domains::relation::RelationExpr {
    use crate::domains::relation::RelationExpr;

    match relation {
        RelationExpr::Empty => RelationExpr::Empty,
        RelationExpr::Base { .. } => relation.clone(),
        RelationExpr::Vector { value, alias } => RelationExpr::Vector {
            value: recurse(value),
            alias: alias.clone(),
        },
        RelationExpr::Select { predicate, input } => RelationExpr::select(
            recurse(predicate),
            rebuild_relation_with_children_simplified(input, recurse),
        ),
        RelationExpr::Project {
            value,
            alias,
            input,
        } => RelationExpr::Project {
            value: recurse(value),
            alias: alias.clone(),
            input: Box::new(rebuild_relation_with_children_simplified(input, recurse)),
        },
        RelationExpr::Distinct(input) => RelationExpr::Distinct(Box::new(
            rebuild_relation_with_children_simplified(input, recurse),
        )),
        RelationExpr::Join {
            left,
            right,
            on,
            filters,
        } => RelationExpr::Join {
            left: rebuild_join_side(left, recurse),
            right: rebuild_join_side(right, recurse),
            on: recurse(on),
            filters: filters.iter().map(recurse).collect(),
        },
        RelationExpr::ProjectedUnion(branches) => {
            let mut mapped = branches.iter().map(|branch| {
                let mut branch = branch.clone();
                branch.value = recurse(&branch.value);
                branch.filters = branch.filters.iter().map(recurse).collect();
                branch
            });
            RelationExpr::projected_union(
                mapped.next().expect_invariant("nonempty projected union"),
                mapped,
            )
        }
        RelationExpr::Grouped(_) | RelationExpr::RecordProjection { .. } => relation.clone(),
    }
}

fn rebuild_join_side(
    (source, alias): &(crate::domains::relation::JoinInput, String),
    recurse: &dyn Fn(&Expr) -> Expr,
) -> (crate::domains::relation::JoinInput, String) {
    use crate::domains::relation::JoinInput;
    let source = match source {
        JoinInput::Vector(value) => JoinInput::Vector(recurse(value)),
        other => other.clone(),
    };
    (source, alias.clone())
}
