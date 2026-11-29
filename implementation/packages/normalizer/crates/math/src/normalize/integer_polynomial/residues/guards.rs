//! Compose modular and signed remainder predicates on the same inputs.
use super::System;
use crate::normalize::integer_polynomial::{
    collect_for_proof, periodic, remainder, total_with_temporals,
};
use crate::{BinOpKind as Op, Expr, SortContext};
use num_traits::{Signed, Zero};
use std::collections::HashMap;

// A conjunction is impossible when a necessary system of congruences has
// no solution. For an OR, apply the same proof to all complements.
pub(in crate::normalize) fn reduce_guards(
    guards: &[Expr],
    and: bool,
    ctx: &dyn SortContext,
) -> Option<Expr> {
    if guards.len() < 2
        || !guards
            .iter()
            .all(|g| crate::normalize::boolean_casewhen::total_value_with_context(g, ctx))
    {
        return None;
    }
    if let Some(reduced) = periodic::reduce(guards, and, ctx) {
        return Some(reduced);
    }
    let mut native = Vec::new();
    let mut ordinary = Vec::new();
    for (index, g) in guards.iter().enumerate() {
        let Some((op @ (Op::Eq | Op::Ne), a, b)) = g.as_binop() else {
            continue;
        };
        let equal = (op == Op::Eq) == and;
        let view = |value: &Expr| value.as_lit().and_then(crate::Lit::as_integer);
        if let Some(((dividend, period), k)) = remainder::view(a)
            .zip(view(b))
            .or_else(|| remainder::view(b).zip(view(a)))
        {
            if total_with_temporals(dividend, ctx) && k.abs() < period {
                native.push((index, dividend, period, k, equal));
            }
        } else if equal && total_with_temporals(a, ctx) && total_with_temporals(b, ctx) {
            ordinary.push((a, b));
        }
    }
    if native.len() + ordinary.len() < 2 {
        return None;
    }
    let mut algebra = Vec::new();
    for (a, b) in ordinary {
        algebra.push(collect_for_proof(
            &crate::builder::sub(a.clone(), b.clone()),
            true,
            ctx,
        )?);
    }
    if native.is_empty() && !algebra.iter().any(|r| r.keys().any(|m| m.len() > 1)) {
        return None;
    }
    let attempt = |flip: Option<usize>| -> Option<bool> {
        let mut signs = HashMap::new();
        for (index, dividend, _, k, equal) in &native {
            if (*equal ^ (flip == Some(*index)))
                && !k.is_zero()
                && signs
                    .insert(*dividend, k.is_positive())
                    .is_some_and(|old| old != k.is_positive())
            {
                return Some(true);
            }
        }
        let mut rows = Vec::new();
        let mut limits = Vec::new();
        for (index, dividend, period, k, equal) in &native {
            let equal = *equal ^ (flip == Some(*index));
            if !equal && !k.is_zero() {
                // Native != excludes a residue class only when its signed
                // representative cannot differ by one full period.
                let same_sign = signs.get(dividend).map_or_else(
                    || {
                        let zero = crate::builder::lit_int(0);
                        let sign = if k.is_positive() { Op::Ge } else { Op::Le };
                        crate::normalize_with(
                            crate::builder::binop_public(sign, (*dividend).clone(), zero),
                            ctx,
                        )
                        .as_bool()
                            == Some(true)
                    },
                    |p| *p == k.is_positive(),
                );
                if !same_sign {
                    continue;
                }
            }
            let poly =
                crate::builder::sub((*dividend).clone(), crate::builder::lit_integer(k.clone()));
            rows.push(collect_for_proof(&poly, true, ctx)?);
            limits.push((period.clone(), equal));
        }
        if rows.len() + algebra.len() < 2 {
            return None;
        }
        let refs: Vec<_> = rows.iter().chain(algebra.iter()).collect();
        let mut sys = System::new(&refs, ctx);
        for (r, (period, equal)) in sys.rows.iter_mut().zip(limits) {
            sys.moduli.insert(period.clone());
            r.restriction = Some((period, equal));
        }
        Some(sys.impossible())
    };
    if attempt(None) == Some(true) {
        return Some(crate::builder::lit_bool(!and));
    }
    for (i, ..) in &native {
        if attempt(Some(*i)) == Some(true) {
            let mut rest = guards.to_vec();
            rest.remove(*i);
            return Some(if and {
                crate::normalize::logical_chain::rebuild_and(&rest)
            } else {
                crate::normalize::logical_chain::rebuild_or(&rest)
            });
        }
    }
    None
}
