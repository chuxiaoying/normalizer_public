//! Only at publication of a completed Boolean return. Throws and observations
//! have already been recorded. On each input row a protected condition may
//! have either Boolean value; do not read it or move it to another branch.
use super::{b, is_input, variable_masks, Expr, Op, SymVarOrigin, Truth, UnaryOpKind};
use num_traits::{One, Zero};
use std::collections::{BTreeMap, BTreeSet};

struct Possible {
    yes: Truth,
    no: Truth,
}

fn outcomes(value: &Expr, all: &Truth, inputs: &BTreeMap<String, Truth>) -> Option<Possible> {
    if let Some(v) = value.as_bool() {
        return Some(if v {
            Possible {
                yes: all.clone(),
                no: Truth::zero(),
            }
        } else {
            Possible {
                yes: Truth::zero(),
                no: all.clone(),
            }
        });
    }
    if let Some(SymVarOrigin::Parameter { name, .. }) = value.as_sym_var() {
        if let Some(mask) = inputs.get(name) {
            return Some(Possible {
                yes: mask.clone(),
                no: all ^ mask,
            });
        }
    }
    if let Some((UnaryOpKind::Not, v)) = value.as_unary_op() {
        let v = outcomes(v, all, inputs)?;
        return Some(Possible {
            yes: v.no,
            no: v.yes,
        });
    }
    if let Some((op @ (Op::And | Op::Or | Op::Eq | Op::Ne), a, b)) = value.as_binop() {
        let a = outcomes(a, all, inputs)?;
        let b = outcomes(b, all, inputs)?;
        return Some(match op {
            Op::And => Possible {
                yes: a.yes & b.yes,
                no: a.no | b.no,
            },
            Op::Or => Possible {
                yes: a.yes | b.yes,
                no: a.no & b.no,
            },
            _ => {
                let equal = (&a.yes & &b.yes) | (&a.no & &b.no);
                let different = (&a.yes & &b.no) | (&a.no & &b.yes);
                if op == Op::Eq {
                    Possible {
                        yes: equal,
                        no: different,
                    }
                } else {
                    Possible {
                        yes: different,
                        no: equal,
                    }
                }
            }
        });
    }
    if value.as_case_when().is_some() {
        let (arms, otherwise) = value.as_total_case_when()?;
        let mut remaining = all.clone();
        let mut yes = Truth::zero();
        let mut no = Truth::zero();
        for (condition, result) in arms {
            let guard = outcomes(condition, all, inputs)?;
            let selected = &remaining & guard.yes;
            if !selected.is_zero() {
                let result = outcomes(result, all, inputs)?;
                yes |= &selected & result.yes;
                no |= &selected & result.no;
            }
            remaining &= guard.no;
        }
        if !remaining.is_zero() {
            let result = outcomes(otherwise, all, inputs)?;
            yes |= &remaining & result.yes;
            no |= &remaining & result.no;
        }
        return Some(Possible { yes, no });
    }
    Some(Possible {
        yes: all.clone(),
        no: all.clone(),
    })
}

fn restrict(
    value: &Expr,
    active: &Truth,
    all: &Truth,
    inputs: &BTreeMap<String, Truth>,
) -> Option<Expr> {
    if !super::super::consume_proof_budget(
        value
            .size()
            .saturating_mul(all.bits().div_ceil(64) as usize),
        value.size(),
    ) {
        return None;
    }
    let possible = outcomes(value, all, inputs)?;
    if (&possible.yes & active).is_zero() {
        return Some(b::lit_bool(false));
    }
    if (&possible.no & active).is_zero() {
        return Some(b::lit_bool(true));
    }
    let Some((arms, last)) = value.as_total_case_when() else {
        return Some(value.clone());
    };
    let mut remaining = active.clone();
    let mut kept = Vec::new();
    let mut fallback = None;
    for (guard, result) in arms {
        let choices = outcomes(guard, all, inputs)?;
        let selected = &remaining & choices.yes;
        if selected.is_zero() {
            continue;
        }
        let result = restrict(result, &selected, all, inputs)?;
        remaining &= choices.no;
        if remaining.is_zero() {
            fallback = Some(result);
            break;
        }
        kept.push((guard.clone(), result));
    }
    let fallback = match fallback {
        Some(v) => v,
        None => restrict(last, &remaining, all, inputs)?,
    };
    if kept.is_empty() {
        return Some(fallback);
    }
    if let [(guard, result)] = kept.as_slice() {
        // The guard is already evaluated in this position. Returning it
        // preserves access to any protected value inside its own branch.
        match (result.as_bool(), fallback.as_bool()) {
            (Some(true), Some(false)) => return Some(guard.clone()),
            (Some(false), Some(true)) => return Some(b::not(guard.clone())),
            _ => {}
        }
    }
    Some(b::case_when(kept, fallback))
}

pub(in crate::normalize) fn simplify(value: &Expr) -> Option<Expr> {
    if value.as_case_when().is_none() || value.may_observe_sql_unknown() {
        return None;
    }
    let mut names = BTreeSet::new();
    value.walk_pruned(&mut |v| {
        if let Some(SymVarOrigin::Parameter {
            name,
            primitive_type,
        }) = v.as_sym_var()
        {
            if primitive_type == "boolean" && is_input(name) {
                names.insert(name.clone());
            }
        }
        true
    });
    let rows = 1usize.checked_shl(names.len().try_into().ok()?)?;
    let work = rows
        .checked_mul(names.len())?
        .checked_add(value.size().checked_mul(rows.div_ceil(64))?)?;
    if !super::super::consume_proof_budget(work, value.size()) {
        return None;
    }
    let all = (Truth::one() << rows) - Truth::one();
    restrict(value, &all, &all, &variable_masks(names, rows))
}
