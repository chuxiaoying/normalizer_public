//! Integer sign cells of a univariate polynomial. Budan–Fourier bounds the
//! roots in (a, b] by the drop in sign variations of the derivative sequence.
//! A zero drop certifies the whole interval. Otherwise bisect until no
//! integer lies strictly between the endpoints. All arithmetic is exact.
use super::super::consume_proof_budget;
use super::super::integer_ranges::Segment;
use super::Terms;
use crate::{BinOpKind, Expr, SortContext};
use num_bigint::{BigInt, Sign};
use num_traits::{One, Signed, Zero};

struct Endpoint {
    x: BigInt,
    variations: usize,
    truth: bool,
}

pub(super) fn evaluate(coefficients: &[BigInt], x: &BigInt) -> BigInt {
    coefficients
        .iter()
        .rev()
        .fold(BigInt::zero(), |v, c| v * x + c)
}

fn endpoint(
    tower: &[Vec<BigInt>],
    x: BigInt,
    test: fn(&BigInt, &BigInt) -> bool,
) -> Option<Endpoint> {
    let work = tower.iter().map(Vec::len).sum();
    if !consume_proof_budget(work, tower.len()) {
        return None;
    }
    let p = evaluate(&tower[0], &x);
    let mut previous = p.sign();
    let mut variations = 0;
    for derivative in &tower[1..] {
        let s = evaluate(derivative, &x).sign();
        if s != Sign::NoSign {
            variations += usize::from(previous != Sign::NoSign && s != previous);
            previous = s;
        }
    }
    Some(Endpoint {
        x,
        variations,
        truth: test(&p, &BigInt::zero()),
    })
}

// Choose R such that |a_i / a_d| <= (R/2)^(d-i). At |x| >= R the
// sum of all lower powers is strictly smaller than the leading term.
fn root_bound(coefficients: &[BigInt]) -> BigInt {
    let degree = coefficients.len() - 1;
    let leading = coefficients[degree].abs();
    let exponent = coefficients[..degree]
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let ratio = v.abs() / &leading;
            ratio.bits().div_ceil((degree - i) as u64)
        })
        .max()
        .unwrap_or(0);
    BigInt::one() << (exponent + 1)
}

pub(super) fn partition(
    terms: &Terms,
    op: BinOpKind,
    ctx: &dyn SortContext,
) -> Option<(Expr, Vec<Segment>)> {
    let degree = terms.keys().map(Vec::len).max()?;
    if degree < 2 {
        return None;
    }
    if !consume_proof_budget(degree.saturating_mul(degree), degree) {
        return None;
    }
    let (subject, coefficients) = super::direction::project(terms, degree, ctx)?;
    Some((subject, sign_cells(coefficients, op)?))
}

pub(super) fn sign_cells(coefficients: Vec<BigInt>, op: BinOpKind) -> Option<Vec<Segment>> {
    if coefficients.last()?.is_zero() {
        return None;
    }
    let test = op.comparison_test::<BigInt>()?;
    let bound = root_bound(&coefficients);
    let mut tower = vec![coefficients];
    while tower.last()?.len() > 1 {
        let derivative = tower
            .last()?
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, c)| c * i)
            .collect();
        tower.push(derivative);
    }
    let left = endpoint(&tower, -&bound, test)?;
    let right = endpoint(&tower, bound, test)?;
    let mut parts = vec![Segment {
        low: None,
        high: None,
        truth: left.truth,
    }];
    let mut pending = vec![right];
    let mut lo = left;
    while let Some(hi) = pending.pop() {
        if lo.variations != hi.variations && &hi.x - &lo.x > BigInt::one() {
            let middle = endpoint(&tower, (&lo.x + &hi.x) >> 1, test)?;
            pending.push(hi);
            pending.push(middle);
            continue;
        }
        // All integer points in (lo,hi] have hi's truth, either by the
        // root certificate or because hi is the only such integer.
        let last = parts.last_mut()?;
        if last.truth != hi.truth {
            last.high = Some(lo.x.clone());
            parts.push(Segment {
                low: Some(&lo.x + 1),
                high: None,
                truth: hi.truth,
            });
        }
        lo = hi;
    }
    Some(parts)
}
