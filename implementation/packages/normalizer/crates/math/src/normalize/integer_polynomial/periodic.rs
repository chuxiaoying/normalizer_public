//! On an interval of constant dividend sign, a native remainder predicate
//! in one integer coordinate repeats modulo its divisor. One complete period
//! per interval is therefore an exact proof, including both infinite tails.
use super::super::{
    consume_proof_budget,
    integer_equations::gcd,
    integer_ranges::{render_partition, Segment},
    logical_chain::{rebuild_and, rebuild_or},
};
use super::{
    collect_for_proof, remainder, total_with_temporals,
    univariate::{evaluate, sign_cells},
};
use crate::{builder as b, BinOpKind as Op, Expr, SortContext};
use num_bigint::BigInt;
use num_traits::{One, ToPrimitive, Zero};
use std::collections::BTreeSet;

struct Predicate {
    polynomial: Vec<BigInt>,
    divisor: Option<BigInt>,
    op: Op,
    target: BigInt,
}

impl Predicate {
    fn read(expr: &Expr, ctx: &dyn SortContext) -> Option<(Expr, Self)> {
        let (op, l, r) = expr.as_binop()?;
        op.comparison()?;
        let view = |value: &Expr| value.as_lit().and_then(crate::Lit::as_integer);
        let (poly, divisor, op, target) = if let Some(((a, m), k)) = remainder::view(l).zip(view(r))
        {
            (a.clone(), Some(m), op, k)
        } else if let Some(((a, m), k)) = remainder::view(r).zip(view(l)) {
            (a.clone(), Some(m), op.swapped_comparison()?, k)
        } else {
            (b::sub(l.clone(), r.clone()), None, op, BigInt::zero())
        };
        if !total_with_temporals(&poly, ctx) {
            return None;
        }
        let terms = collect_for_proof(&poly, true, ctx)?;
        let subject = terms.keys().flatten().next()?.clone();
        if !terms.keys().flatten().all(|v| *v == subject) {
            return None;
        }
        let mut polynomial = vec![BigInt::zero(); terms.keys().map(Vec::len).max()? + 1];
        for (v, c) in terms {
            polynomial[v.len()] = c;
        }
        Some((
            subject,
            Self {
                polynomial,
                divisor,
                op,
                target,
            },
        ))
    }

    fn at(&self, x: &BigInt) -> bool {
        let mut v = evaluate(&self.polynomial, x);
        if let Some(m) = &self.divisor {
            v %= m;
        }
        self.op.comparison_test::<BigInt>().expect("comparison")(&v, &self.target)
    }
}

fn append(parts: &mut Vec<Segment>, low: Option<BigInt>, high: Option<BigInt>, truth: bool) {
    if let Some(last) = parts.last_mut().filter(|part| part.truth == truth) {
        last.high = high;
    } else {
        parts.push(Segment { low, high, truth });
    }
}

fn certificate(
    group: &[(usize, Predicate)],
    subject: &Expr,
    guards: &[Expr],
    and: bool,
    ctx: &dyn SortContext,
) -> Option<Expr> {
    let chain = if and { rebuild_and } else { rebuild_or };
    let mut cuts = BTreeSet::new();
    let mut period = BigInt::one();
    let mut work = 0usize;
    for (_, pred) in group {
        let sign = if let Some(m) = &pred.divisor {
            period = m * (&period / gcd(period.clone(), m));
            Op::Lt
        } else {
            pred.op
        };
        cuts.extend(
            sign_cells(pred.polynomial.clone(), sign)?
                .into_iter()
                .filter_map(|cell| cell.low),
        );
        work += pred.polynomial.len();
    }
    let mut bounds = vec![None];
    bounds.extend(cuts.into_iter().map(Some));
    bounds.push(None);
    // A nonuniform period contributes at least one interval per repetition.
    // Once repetitions outnumber the original nodes, spelling out those
    // intervals cannot improve the expression.
    let source_size: usize = group.iter().map(|(i, _)| guards[*i].size()).sum();
    let mut indispensable = vec![false; group.len()];
    let mut parts = Some(Vec::new());
    let mut outcomes = [false; 2];
    for band in bounds.windows(2) {
        let lo = band[0].clone();
        let hi: Option<BigInt> = band[1].as_ref().map(|v| v - 1);
        let width: Option<BigInt> = lo
            .as_ref()
            .zip(hi.as_ref())
            .map(|(a, b)| b - a + BigInt::one());
        let n = width
            .as_ref()
            .map_or(&period, |w| w.min(&period))
            .to_usize()?;
        if !consume_proof_budget(n.checked_mul(work)?, work) {
            return None;
        }
        let start = lo
            .clone()
            .unwrap_or_else(|| hi.as_ref().map_or_else(BigInt::zero, |v| v + 1 - n));
        let mut sampled = Vec::new();
        let mut uniform = true;
        for i in 0..n {
            let x = &start + i;
            let mut single = None;
            let mut count = 0;
            for (j, (_, p)) in group.iter().enumerate() {
                if p.at(&x) != and {
                    single = Some(j);
                    count += 1;
                }
            }
            if count == 1 {
                indispensable[single?] = true;
            }
            let truth = (count == 0) == and;
            outcomes[usize::from(truth)] = true;
            if let Some(first) = sampled.first() {
                uniform &= truth == *first;
            }
            sampled.push(truth);
        }
        if let Some(ref mut list) = parts {
            if uniform {
                append(list, lo, hi, *sampled.first()?);
            } else if let Some(length) = width.as_ref().and_then(BigInt::to_usize).filter(|&len| {
                len.div_ceil(n) <= source_size && consume_proof_budget(len, source_size)
            }) {
                for (i, t) in sampled.iter().copied().cycle().take(length).enumerate() {
                    let x = &start + i;
                    append(list, Some(x.clone()), Some(x), t);
                }
            } else {
                parts = None;
            }
        }
    }
    let indexed: Vec<_> = group.iter().map(|(i, _)| *i).collect();
    let original = chain(
        &indexed
            .iter()
            .map(|i| guards[*i].clone())
            .collect::<Vec<_>>(),
    );
    let mut best = original.clone();
    let mut offer = |candidate: Expr| {
        if crate::canonical_order::canonical_cost_compare(&candidate, &best, ctx).is_lt() {
            best = candidate;
        }
    };
    if !outcomes[0] || !outcomes[1] {
        offer(b::lit_bool(outcomes[1]));
    } else {
        if let Some(parts) = parts {
            if let Some(v) = render_partition(subject, &parts, ctx) {
                offer(v);
            }
        }
        for (j, &needed) in indispensable.iter().enumerate() {
            if !needed {
                let rest: Vec<_> = indexed
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != j)
                    .map(|(_, i)| guards[*i].clone())
                    .collect();
                offer(chain(&rest));
            }
        }
    }
    if best == original {
        return None;
    }
    if indexed.len() == guards.len() || best.as_bool() == Some(!and) {
        return Some(best);
    }
    let mut others: Vec<_> = guards
        .iter()
        .enumerate()
        .filter(|(i, _)| !indexed.contains(i))
        .map(|(_, g)| g.clone())
        .collect();
    if best.as_bool() != Some(and) {
        others.push(best);
    }
    Some(chain(&others))
}

pub(super) fn reduce(guards: &[Expr], and: bool, ctx: &dyn SortContext) -> Option<Expr> {
    if !guards.iter().any(|g| {
        g.as_binop()
            .is_some_and(|(_, l, r)| remainder::view(l).is_some() || remainder::view(r).is_some())
    }) {
        return None;
    }
    let mut groups: Vec<(Expr, Vec<(usize, Predicate)>)> = Vec::new();
    for (i, g) in guards.iter().enumerate() {
        let Some((v, p)) = Predicate::read(g, ctx) else {
            continue;
        };
        if let Some((_, list)) = groups.iter_mut().find(|(s, _)| s == &v) {
            list.push((i, p));
        } else {
            groups.push((v, vec![(i, p)]));
        }
    }
    for (v, group) in groups {
        if group.len() > 1 && group.iter().any(|(_, p)| p.divisor.is_some()) {
            if let Some(result) = certificate(&group, &v, guards, and, ctx) {
                return Some(result);
            }
        }
    }
    None
}
