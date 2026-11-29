//! Prove the sign of a quadratic polynomial by completing squares over the
//! rationals. The matrix represents twice the polynomial so all operations
//! are exact integers, including cross terms with odd coefficients.
use super::{sum, Terms};
use crate::{builder as b, canonical_order_compare, Expr, SortContext};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use std::collections::HashMap;

pub(super) struct SignedSquares {
    pub negative: bool,
    pub offset: BigInt,
    pub zeros: Vec<Expr>,
}

pub(super) fn decompose(terms: &Terms, ctx: &dyn SortContext) -> Option<SignedSquares> {
    if terms.keys().any(|k| k.len() > 2) {
        return None;
    }
    let mut vars: Vec<_> = terms.keys().flatten().cloned().collect();
    vars.sort_by(|a, b| canonical_order_compare(a, b, ctx));
    vars.dedup();
    let indices: HashMap<_, _> = vars.iter().enumerate().map(|(i, v)| (v, i)).collect();
    // A final homogeneous coordinate of value one represents linear terms.
    // Without linear terms keep the offset separate for integer endpoint tests.
    let homogeneous = terms.keys().any(|k| k.len() == 1);
    let n = vars.len() + usize::from(homogeneous);
    let cells = n.checked_mul(n)?;
    if !super::super::consume_proof_budget(cells, vars.len()) {
        return None;
    }
    let mut matrix = vec![vec![BigInt::zero(); n]; n];
    let mut offset = BigInt::zero();
    for (factors, coefficient) in terms {
        let (i, j) = match factors.as_slice() {
            [] if homogeneous => (vars.len(), vars.len()),
            [] => {
                offset.clone_from(coefficient);
                continue;
            }
            [x] => (indices[x], vars.len()),
            [x, y] => (indices[x], indices[y]),
            _ => return None,
        };
        matrix[i][j] += coefficient;
        matrix[j][i] += coefficient;
    }
    let negative = (0..n)
        .find(|&i| !matrix[i][i].is_zero())
        .is_some_and(|i| matrix[i][i].is_negative());
    if negative {
        for v in matrix.iter_mut().flatten() {
            *v = -std::mem::take(v);
        }
    }
    let mut zeros = Vec::new();
    for i in 0..n {
        let pivot = matrix[i][i].clone();
        if pivot.is_negative() {
            return None;
        }
        if pivot.is_zero() {
            // A zero diagonal with a nonzero cross term takes both signs.
            if matrix[i][i + 1..].iter().any(|v| !v.is_zero()) {
                return None;
            }
            continue;
        }
        if !super::super::consume_proof_budget((n - i).saturating_pow(2), n) {
            return None;
        }
        let row = matrix[i].clone();
        let divisor = row[i..]
            .iter()
            .fold(BigInt::zero(), super::super::integer_equations::gcd);
        let mut pos = Terms::new();
        let mut neg = Terms::new();
        for (j, k) in row.iter().enumerate().skip(i).filter(|(_, k)| !k.is_zero()) {
            let factors = vars.get(j).cloned().into_iter().collect();
            let side = if k.is_positive() { &mut pos } else { &mut neg };
            side.insert(factors, k.abs() / &divisor);
        }
        zeros.push(b::eq(sum(pos, ctx), sum(neg, ctx)));
        // p*Q = (pivot row · variables)^2 + Q' for p>0; a positive
        // rescaling of Q' changes neither its sign nor its zero set.
        let mut content = BigInt::zero();
        for j in i + 1..n {
            for k in j..n {
                let v = &pivot * &matrix[j][k] - &row[j] * &row[k];
                content = super::super::integer_equations::gcd(content, &v);
                matrix[j][k] = v;
            }
        }
        if !content.is_zero() && !content.is_one() {
            for (j, line) in matrix.iter_mut().enumerate().skip(i + 1) {
                for v in &mut line[j..] {
                    *v /= &content;
                }
            }
        }
    }
    Some(SignedSquares {
        negative,
        offset,
        zeros,
    })
}
