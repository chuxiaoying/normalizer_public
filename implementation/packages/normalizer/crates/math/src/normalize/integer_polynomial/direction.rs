//! Recover p(x) = q(u·x) from polynomial coefficients. Over characteristic
//! zero this holds exactly when all gradient coefficient vectors are parallel
//! to u. A primitive integer u keeps the projected coordinate integral.
use super::{sum, Terms};
use crate::{Expr, SortContext};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};
use std::collections::HashMap;

pub(super) fn project(
    terms: &Terms,
    degree: usize,
    ctx: &dyn SortContext,
) -> Option<(Expr, Vec<BigInt>)> {
    let order = |a: &&Expr, b: &&Expr| crate::canonical_order_compare(a, b, ctx);
    // Every participating variable has a pure leading power in (u·x)^degree.
    let pivot = terms
        .keys()
        .filter(|m| m.len() == degree && m.first() == m.last())
        .map(|m| &m[0])
        .min_by(order)?;
    let mut vars: Vec<_> = terms.keys().flatten().collect();
    vars.sort_by(order);
    vars.dedup();
    if vars.len() == 1 {
        let mut coefficients = vec![BigInt::zero(); degree + 1];
        for (m, c) in terms {
            coefficients[m.len()] = c.clone();
        }
        return Some((pivot.clone(), coefficients));
    }

    let work = terms
        .keys()
        .map(|m| m.len().saturating_mul(m.len()))
        .fold(0usize, usize::saturating_add);
    if !super::super::consume_proof_budget(work, terms.len()) {
        return None;
    }
    let mut dir = Vec::new();
    for var in &vars {
        let mut m = vec![pivot.clone(); degree - 1];
        m.push((*var).clone());
        m.sort_by(|a, b| crate::canonical_order_compare(a, b, ctx));
        let c = terms.get(&m)?;
        dir.push(if *var == pivot { c * degree } else { c.clone() });
    }
    let axis = vars.iter().position(|v| *v == pivot)?;
    let mut divisor = dir
        .iter()
        .fold(BigInt::zero(), super::super::integer_equations::gcd);
    if dir[axis].is_negative() {
        divisor = -divisor;
    }
    for k in &mut dir {
        *k /= &divisor;
    }

    // For each monomial in the gradient collect its full row, including
    // absent components as zero. Partial proportionality is insufficient.
    let mut rows = HashMap::<Vec<Expr>, Vec<(usize, BigInt)>>::new();
    let indices: HashMap<_, _> = vars.iter().enumerate().map(|(i, v)| (*v, i)).collect();
    for (m, c) in terms {
        let mut i = 0;
        while i < m.len() {
            let count = m[i..].iter().take_while(|v| *v == &m[i]).count();
            let mut monomial = m.clone();
            monomial.remove(i);
            rows.entry(monomial)
                .or_default()
                .push((indices[&m[i]], c * count));
            i += count;
        }
    }
    let u = &dir[axis];
    for row in rows.values() {
        if row.len() != vars.len() {
            return None;
        }
        let k = &row.iter().find(|(i, _)| *i == axis)?.1;
        if row.iter().any(|(i, v)| v * u != k * &dir[*i]) {
            return None;
        }
    }

    // Evaluate p along the pivot axis. Multiplication by positive u^degree
    // clears all denominators of p(0,...,t/u,...,0) and preserves its sign.
    let mut coefficients = vec![BigInt::zero(); degree + 1];
    let mut scale = BigInt::from(1);
    for i in (0..=degree).rev() {
        if let Some(c) = terms.get(&vec![pivot.clone(); i]) {
            coefficients[i] = c * &scale;
        }
        scale *= u;
    }
    let coordinate = vars
        .into_iter()
        .zip(dir)
        .map(|(v, k)| (vec![v.clone()], k))
        .collect();
    Some((sum(coordinate, ctx), coefficients))
}
