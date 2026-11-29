//! BF-02 lowers a remainder to a - d*QUOTIENT(a,d). Its congruence class
//! is Euclidean, but the native result has the dividend's sign.
use super::{
    collect_for_proof,
    residues::{image, Image},
    total_with_temporals, Terms,
};
use crate::{builder as b, BinOpKind as Op, Expr, SortContext};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use std::collections::HashMap;

pub(super) fn view(expr: &Expr) -> Option<(&Expr, BigInt)> {
    let (dividend, divisor) = crate::domains::integer_quotient::remainder_parts(expr)?;
    let n = divisor.as_lit()?.as_integer()?.abs();
    (!n.is_zero()).then_some((dividend, n))
}

// If a polynomial agrees with a constant on 0..degree in each variable,
// its nonconstant integer finite differences vanish modulo n. The binomial
// basis then extends that congruence to every integer, including negatives.
fn fixed(terms: &Terms, m: &BigInt) -> Option<BigInt> {
    let mut degrees = HashMap::new();
    let mut compiled = Vec::new();
    for (variables, k) in terms {
        let c = k % m;
        if c.is_zero() {
            continue;
        }
        let mut factors = Vec::new();
        for run in variables.chunk_by(|a, b| a == b) {
            let v = &run[0];
            let next = degrees.len();
            let (id, degree) = degrees.entry(v).or_insert((next, 0usize));
            factors.extend(std::iter::repeat_n(*id, run.len()));
            *degree = (*degree).max(run.len());
        }
        compiled.push((factors, c));
    }
    let mut widths = vec![1; degrees.len()];
    for (id, deg) in degrees.into_values() {
        widths[id] = deg + 1;
    }
    let count = widths.iter().try_fold(1usize, |p, w| p.checked_mul(*w))?;
    let work: usize = compiled.iter().map(|(v, _)| v.len() + 1).sum();
    if !super::super::consume_proof_budget(count.checked_mul(work.max(1))?, terms.len()) {
        return None;
    }
    let mut values = vec![0; widths.len()];
    let constant = terms.get(&Vec::new()).cloned().unwrap_or_default();
    for _ in 0..count {
        let sum = compiled.iter().fold(BigInt::zero(), |s, (v, c)| {
            s + v.iter().fold(c.clone(), |p, &id| (p * values[id]) % m)
        });
        if !((sum - &constant) % m).is_zero() {
            return None;
        }
        for (v, w) in values.iter_mut().zip(&widths) {
            *v += 1;
            if *v != *w {
                break;
            }
            *v = 0;
        }
    }
    Some(((&constant % m) + m) % m)
}

pub(in super::super) fn simplify(expr: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
    let (dividend, m, test) = if let Some((a, m)) = view(expr) {
        (a, m, None)
    } else {
        let (op, l, r) = expr.as_binop()?;
        op.comparison()?;
        let (a, m, op, k) = if let Some((a, m)) = view(l) {
            (a, m, op, r.as_lit()?.as_integer()?)
        } else {
            let (a, m) = view(r)?;
            (a, m, op.swapped_comparison()?, l.as_lit()?.as_integer()?)
        };
        (a, m, Some((op, k)))
    };
    if !total_with_temporals(dividend, ctx) {
        return None;
    }
    let bound = &m - BigInt::one();
    let compare = |lo: &BigInt, hi: &BigInt| -> Option<Expr> {
        let (op, k) = test.as_ref()?;
        let check = op.comparison_test::<BigInt>()?;
        if (op == &Op::Eq || op == &Op::Ne) && lo != hi && lo <= k && k <= hi {
            return None;
        }
        let yes = check(lo, k);
        (yes == check(hi, k)).then(|| b::lit_bool(yes))
    };
    if let Some(decision) = compare(&(-&bound), &bound) {
        return Some(decision);
    }
    let terms = collect_for_proof(dividend, true, ctx)?;
    let constant = fixed(&terms, &m);
    if constant.as_ref().is_some_and(Zero::is_zero) {
        return if test.is_none() {
            Some(b::lit_int(0))
        } else {
            compare(&BigInt::zero(), &BigInt::zero())
        };
    }
    // A single nonzero residue has exactly two possible native values,
    // selected by the sign of the dividend. Zero itself is unreachable.
    if let (Some(r), Some((op, k))) = (&constant, &test) {
        let check = op.comparison_test::<BigInt>()?;
        let positive = check(r, k);
        if positive == check(&(r - &m), k) {
            return Some(b::lit_bool(positive));
        }
        return Some(b::binop_public(
            if positive { Op::Ge } else { Op::Lt },
            dividend.clone(),
            b::lit_int(0),
        ));
    }
    if constant.is_none() && test.is_none() {
        return None;
    }
    let nonnegative =
        crate::normalize_with(b::ge(dividend.clone(), b::lit_int(0)), ctx).as_bool() == Some(true);
    let nonpositive = !nonnegative
        && crate::normalize_with(b::le(dividend.clone(), b::lit_int(0)), ctx).as_bool()
            == Some(true);
    let zero = BigInt::zero();
    let lower = -&bound;
    if let Some(decision) = compare(
        if nonnegative { &zero } else { &lower },
        if nonpositive { &zero } else { &bound },
    ) {
        return Some(decision);
    }
    let residues = if let Some(v) = constant {
        vec![v]
    } else {
        match image(&terms, &m, ctx)? {
            Image::Full => return None,
            Image::Points(values) => values.into_iter().map(BigInt::from).collect(),
        }
    };
    let mut values = Vec::new();
    for r in residues {
        if r.is_zero() || !nonpositive {
            values.push(r.clone());
        }
        if !r.is_zero() && !nonnegative {
            values.push(r - &m);
        }
    }
    let first = values.first()?;
    if let Some((op, k)) = test {
        let cmp = op.comparison_test::<BigInt>()?;
        let yes = cmp(first, &k);
        values
            .iter()
            .all(|v| cmp(v, &k) == yes)
            .then(|| b::lit_bool(yes))
    } else {
        values
            .iter()
            .all(|v| v == first)
            .then(|| b::lit_integer(first.clone()))
    }
}
