//! Project a conjunction of integer affine half-spaces one coordinate at a
//! time (Fourier–Motzkin). Every projected row is necessary. A contradiction
//! proves emptiness; surviving projection need not prove integer feasibility.
use super::{gcd, Equation};
use crate::{builder as b, BinOpKind as Op, Expr, SortContext};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use std::collections::{BTreeMap, BTreeSet};

type Row = Vec<BigInt>; // a·x + c <= 0, with c last

struct Bound {
    form: Equation,
    equality: bool,
}

impl Bound {
    fn read(expr: &Expr) -> Option<Self> {
        let (op, l, r) = expr.as_binop()?;
        let (l, r) = match op {
            Op::Le | Op::Lt | Op::Eq => (l, r),
            Op::Ge | Op::Gt => (r, l),
            _ => return None,
        };
        let mut form = Equation::difference(l, r)?;
        if matches!(op, Op::Lt | Op::Gt) {
            form.constant += 1;
        }
        Some(Self {
            form,
            equality: op == Op::Eq,
        })
    }

    fn row(&self, names: &[String]) -> Row {
        names
            .iter()
            .map(|s| self.form.coefficients.get(s).cloned().unwrap_or_default())
            .chain([self.form.constant.clone()])
            .collect()
    }
}

fn opposite(row: &Row) -> Row {
    row.iter().map(|c| -c).collect()
}

fn tighten(mut row: Row) -> Row {
    *row.last_mut().expect("affine constant") += 1;
    row
}

// Coefficients have a positive common divisor d, hence a·x/d is integral.
// Rounding c/d upward preserves precisely the admitted integer points.
fn reduce(row: &mut [BigInt]) {
    let (constant, coefficients) = row.split_last_mut().expect("affine constant");
    let d = coefficients.iter().fold(BigInt::zero(), gcd);
    if d > BigInt::one() {
        let round_up = (&*constant % &d).is_positive();
        *constant /= &d;
        if round_up {
            *constant += 1;
        }
        for v in coefficients {
            *v /= &d;
        }
    }
}

fn contradiction(mut rows: Vec<Row>, dim: usize) -> Option<bool> {
    loop {
        if !super::super::consume_proof_budget(rows.len().saturating_mul(dim + 1), dim + 1) {
            return None;
        }
        // Parallel half-spaces share a normal; retain the tightest offset.
        let mut distinct = BTreeMap::<Row, BigInt>::new();
        for mut r in rows {
            reduce(&mut r);
            let c = r.pop()?;
            if r.iter().all(Zero::is_zero) {
                if c.is_positive() {
                    return Some(true);
                }
            } else {
                distinct
                    .entry(r)
                    .and_modify(|old| {
                        if c > *old {
                            old.clone_from(&c);
                        }
                    })
                    .or_insert(c);
            }
        }
        if distinct.values().all(|c| !c.is_positive()) {
            return Some(false); // the origin satisfies all remaining rows
        }
        rows = distinct
            .into_iter()
            .map(|(mut r, c)| {
                r.push(c);
                r
            })
            .collect();
        let (col, pairs) = (0..dim)
            .filter_map(|col| {
                let pos = rows.iter().filter(|r| r[col].is_positive()).count();
                let neg = rows.iter().filter(|r| r[col].is_negative()).count();
                (pos + neg > 0).then(|| (col, pos.saturating_mul(neg)))
            })
            .min_by_key(|&(col, pairs)| (pairs, col))?;
        if !super::super::consume_proof_budget(pairs.saturating_mul(dim + 1), dim + 1) {
            return None;
        }
        let (pos, rest): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| r[col].is_positive());
        let (neg, mut next): (Vec<_>, Vec<_>) =
            rest.into_iter().partition(|r| r[col].is_negative());
        for hi in &pos {
            for lo in &neg {
                let d = gcd(hi[col].clone(), &lo[col]);
                let a = -&lo[col] / &d;
                let b = &hi[col] / &d;
                next.push(hi.iter().zip(lo).map(|(x, y)| &a * x + &b * y).collect());
            }
        }
        rows = next;
    }
}

fn equality(row: &[BigInt], names: &[String]) -> Option<Expr> {
    let (c, ks) = row.split_last()?;
    let form = Equation {
        coefficients: names
            .iter()
            .zip(ks)
            .filter(|(_, k)| !k.is_zero())
            .map(|(name, k)| (name.clone(), k.clone()))
            .collect(),
        constant: c.clone(),
    };
    super::predicate(&super::primitive(form))
}

pub(in super::super) fn simplify(terms: &[Expr], ctx: &dyn SortContext) -> Option<Expr> {
    let bounds: Vec<_> = terms.iter().map(Bound::read).collect::<Option<_>>()?;
    if bounds.iter().all(|b| b.equality) || bounds.iter().all(|b| b.form.coefficients.len() <= 1) {
        return None;
    }
    let names: Vec<_> = bounds
        .iter()
        .flat_map(|b| b.form.coefficients.keys().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let cells = names.len().saturating_add(1).saturating_mul(bounds.len());
    if !super::super::consume_proof_budget(cells, names.len()) {
        return None;
    }
    let mut rows = Vec::new();
    let mut indices = Vec::new();
    for bound in &bounds {
        let mut row = bound.row(&names);
        if bound.equality {
            // Round each oriented half independently; divisibility can make
            // the integer equality impossible even for a nonempty real face.
            rows.push(opposite(&row));
        }
        reduce(&mut row);
        indices.push(rows.len());
        rows.push(row);
    }
    if contradiction(rows.clone(), names.len())? {
        return Some(b::lit_bool(false));
    }
    let mut replacements = terms.to_owned();
    for (index, _) in bounds.iter().enumerate().filter(|(_, b)| !b.equality) {
        let row = &rows[indices[index]];
        let mut strict = rows.clone();
        strict[indices[index]] = tighten(row.clone());
        if contradiction(strict, names.len())? {
            replacements[index] = equality(row, &names)?;
        }
    }
    // A collection of tight inequalities may yield dependent equalities.
    // Give the equality solver the complete group before publishing it.
    if replacements != terms {
        let expr = super::super::logical_chain::rebuild_and(&replacements);
        return Some(super::solve(&expr, &replacements, ctx).unwrap_or(expr));
    }
    // Drop a half-space only if the remaining ones contradict its integer
    // complement. Recheck after each deletion; two equivalent predicates
    // cannot justify erasing each other.
    let mut candidates: Vec<_> = (0..terms.len()).filter(|&i| !bounds[i].equality).collect();
    candidates.sort_by(|&i, &j| crate::canonical_order_compare(&terms[j], &terms[i], ctx));
    let mut keep = vec![true; rows.len()];
    for i in candidates {
        let slot = indices[i];
        let mut trial: Vec<_> = rows
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != slot && keep[*j])
            .map(|(_, r)| r.clone())
            .collect();
        trial.push(tighten(opposite(&rows[slot])));
        if contradiction(trial, names.len())? {
            keep[slot] = false;
        }
    }
    if keep.iter().all(|x| *x) {
        return None;
    }
    let kept: Vec<_> = terms
        .iter()
        .zip(indices)
        .filter(|(_, slot)| keep[*slot])
        .map(|(term, _)| term.clone())
        .collect();
    Some(super::super::logical_chain::rebuild_and(&kept))
}
