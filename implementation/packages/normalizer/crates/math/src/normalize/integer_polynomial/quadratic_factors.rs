//! Split a quadratic over the rationals by treating it as a polynomial
//! in one homogeneous coordinate. If a*t²+B*t+C splits, B²-4*a*C is
//! the square of a linear form. Exact division checks any recovered factor.
use super::{factor_sign, sum, Terms};
use crate::{builder as b, BinOpKind as Op, Expr, SortContext};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};

fn factors(p: &Terms, ctx: &dyn SortContext) -> Option<(Terms, Terms)> {
    if p.keys().map(Vec::len).max()? != 2 {
        return None;
    }
    let mut vars: Vec<_> = p.keys().flatten().cloned().collect();
    vars.sort_by(|a, b| crate::canonical_order_compare(a, b, ctx));
    vars.dedup();
    // Include a homogeneous coordinate equal to one for linear terms and offsets.
    let n = vars.len() + 1;
    if !super::super::consume_proof_budget(n.saturating_mul(n), p.len()) {
        return None;
    }
    let key = |i: usize, j: usize| -> Vec<Expr> {
        [i.min(j), i.max(j)]
            .into_iter()
            .filter_map(|k| vars.get(k).cloned())
            .collect()
    };
    let coefficient = |i, j| p.get(&key(i, j)).cloned().unwrap_or_default();
    let axis = (0..n).find(|&i| !coefficient(i, i).is_zero()).unwrap_or(0);
    let a = coefficient(axis, axis);
    let linear: Vec<_> = (0..n)
        .map(|j| {
            if j == axis {
                &a * 2
            } else {
                coefficient(j, axis)
            }
        })
        .collect();
    let mut form = linear.clone();
    if !a.is_zero() {
        // The symmetric matrix of the discriminant must be d*dᵀ.
        // One nonzero column determines the candidate d up to a global sign.
        let gram = |i: usize, j: usize| -> BigInt {
            if i == axis || j == axis {
                return BigInt::zero();
            }
            &linear[i] * &linear[j] - &a * coefficient(i, j) * if i == j { 4 } else { 2 }
        };
        if let Some(i) = (0..n).find(|&i| !gram(i, i).is_zero()) {
            let square = gram(i, i);
            if square.is_negative() {
                return None;
            }
            let root = square.sqrt();
            if &root * &root != square {
                return None;
            }
            for (j, k) in form.iter_mut().enumerate() {
                let cross = gram(i, j);
                if !(&cross % &root).is_zero() {
                    return None;
                }
                *k += cross / &root;
            }
        }
    }
    let mut first: Terms = form
        .into_iter()
        .enumerate()
        .filter(|(_, k)| !k.is_zero())
        .map(|(i, k)| (vars.get(i).cloned().into_iter().collect(), k))
        .collect();
    factor_sign::primitive(&mut first);
    let second = factor_sign::quotient(p, &first, ctx)?;
    if !second.keys().any(|m| !m.is_empty()) {
        return None;
    }
    Some((first, second))
}

pub(super) fn zero_guard(terms: &Terms, op: Op, ctx: &dyn SortContext) -> Option<Expr> {
    if !matches!(op, Op::Eq | Op::Ne) {
        return None;
    }
    let (f, g) = factors(terms, ctx)?;
    let guard = |p| b::binop_public(op, sum(p, ctx), b::lit_int(0));
    let result = if op == Op::Eq {
        b::or(guard(f), guard(g))
    } else {
        b::and(guard(f), guard(g))
    };
    Some(crate::normalize_with(result, ctx))
}
