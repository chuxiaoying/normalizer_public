//! A zero over the integers must survive reduction modulo every divisor.
//! Work only on acquired integer polynomials. Finding a modular zero is
//! inconclusive; only an empty projection may eliminate an equality.
mod finite;
mod guards;
use super::Terms;
use crate::SortContext;
use finite::{assignments, cost, lift_roots, quadratic_obstruction, Equation};
pub(in crate::normalize) use guards::reduce_guards;
use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::collections::{BTreeSet, HashMap};

use super::super::{consume_proof_budget, integer_equations::gcd};

fn residue(x: &BigInt, n: &BigInt) -> BigInt {
    let r = x % n;
    if r.is_negative() {
        r + n
    } else {
        r
    }
}

struct Row {
    restriction: Option<(BigInt, bool)>,
    terms: Vec<(Vec<usize>, BigInt)>,
}

struct System {
    rows: Vec<Row>,
    // A variable used only linearly in a single equation can be eliminated
    // modulo n; its multiples generate the subgroup gcd(coefficient,n).
    private_content: Vec<BigInt>,
    moduli: BTreeSet<BigInt>,
}

impl System {
    fn new(rows: &[&Terms], ctx: &dyn SortContext) -> Self {
        let mut names: Vec<_> = rows.iter().flat_map(|r| r.keys().flatten()).collect();
        names.sort_by(|a, b| crate::canonical_order_compare(a, b, ctx));
        names.dedup();
        let ids: HashMap<_, _> = names
            .iter()
            .enumerate()
            .map(|(id, name)| (*name, id))
            .collect();
        let mut occurrences = vec![0usize; names.len()];
        let mut content = vec![BigInt::zero(); names.len()];
        let mut compiled = Vec::new();
        for row in rows {
            let mut terms: Vec<_> = row
                .iter()
                .map(|(m, c)| {
                    let v: Vec<_> = m.iter().map(|e| ids[e]).collect();
                    for &id in &v {
                        occurrences[id] += 1;
                        content[id] = gcd(content[id].clone(), c);
                    }
                    (v, c.clone())
                })
                .collect();
            terms.sort_by(|a, b| a.0.cmp(&b.0));
            compiled.push(Row {
                terms,
                restriction: None,
            });
        }
        let mut moduli: BTreeSet<_> = content.into_iter().filter(|n| *n > BigInt::one()).collect();
        let private_content = compiled
            .iter()
            .map(|row| {
                let d = row
                    .terms
                    .iter()
                    .filter(|(v, _)| v.len() == 1 && occurrences[v[0]] == 1)
                    .fold(BigInt::zero(), |d, (_, c)| gcd(d, c));
                if d > BigInt::one() {
                    moduli.insert(d.clone());
                }
                d
            })
            .collect();
        Self {
            rows: compiled,
            private_content,
            moduli,
        }
    }

    fn excludes_zero(&self, n: &BigInt, lift: Option<usize>) -> Option<bool> {
        let mut equations = Vec::new();
        for (r, d) in self.rows.iter().zip(&self.private_content) {
            let equal = r.restriction.as_ref().is_none_or(|(_, equal)| *equal);
            let mut m = n.clone();
            if let Some((period, _)) = &r.restriction {
                if !equal && !(n % period).is_zero() {
                    continue;
                }
                m = gcd(m, period);
            }
            if equal {
                m = gcd(m, d);
            }
            if m.is_one() {
                continue;
            }
            let terms: Vec<_> = r
                .terms
                .iter()
                .filter_map(|(v, c)| {
                    let c = residue(c, &m);
                    (!c.is_zero()).then_some((v.as_slice(), c))
                })
                .collect();
            if terms.is_empty() {
                if !equal {
                    return Some(true);
                }
                continue;
            }
            if terms.iter().all(|(v, _)| v.is_empty()) || quadratic_obstruction(&terms, &m) {
                if equal {
                    return Some(true);
                }
                continue;
            }
            let m = m.to_usize()?;
            let eq = Equation {
                m,
                equal,
                terms: terms
                    .into_iter()
                    .map(|(v, c)| Some((v, c.to_usize()?)))
                    .collect::<Option<_>>()?,
            };
            equations.push(eq);
        }
        if let Some(prime) = lift {
            return lift_roots(&equations, n.to_usize()?, prime).map(|found| !found);
        }
        match equations.as_slice() {
            [] => Some(false),
            [eq] => eq.excludes_zero(),
            _ => {
                let m = n.to_usize()?;
                let vars: Vec<_> = equations
                    .iter()
                    .flat_map(|eq| eq.terms.iter().flat_map(|(v, _)| v.iter().copied()))
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                let work = equations.iter().map(|e| cost(&e.terms)).sum();
                let found = assignments(&vars, m, work, |values| {
                    equations.iter().all(|e| e.accepts(values, e.m))
                })?;
                Some(!found)
            }
        }
    }

    fn impossible(&self) -> bool {
        for n in &self.moduli {
            match self.excludes_zero(n, None) {
                Some(true) => return true,
                Some(false) => continue,
                None => {}
            }
            // A proper prime power can certify impossibility even when the
            // full ring cannot be enumerated. Charge each trial division.
            let mut rest = n.clone();
            let mut p = BigInt::from(2);
            while &p * &p <= rest {
                if !consume_proof_budget(1, n.bits() as usize) {
                    break;
                }
                let mut power = BigInt::one();
                while (&rest % &p).is_zero() {
                    rest /= &p;
                    power *= &p;
                    let lift = if power > p { p.to_usize() } else { None };
                    if (power != *n || lift.is_some())
                        && self.excludes_zero(&power, lift) == Some(true)
                    {
                        return true;
                    }
                }
                p += if p == BigInt::from(2) { 1 } else { 2 };
            }
            if rest > BigInt::one() && rest != *n && self.excludes_zero(&rest, None) == Some(true) {
                return true;
            }
        }
        false
    }
}

pub(super) enum Image {
    Full,
    Points(BTreeSet<usize>),
}

pub(super) fn image(terms: &Terms, n: &BigInt, ctx: &dyn SortContext) -> Option<Image> {
    let modulus = n.to_usize()?;
    let system = System::new(&[terms], ctx);
    let row = &system.rows[0];
    let terms = row
        .terms
        .iter()
        .filter_map(|(v, c)| {
            let c = residue(c, n);
            (!c.is_zero()).then(|| (v.as_slice(), c.to_usize().unwrap()))
        })
        .collect();
    Equation {
        m: modulus,
        terms,
        equal: true,
    }
    .image()
}

/// When the exact finite image is too large, search increasingly expensive
/// local certificates until the remaining proof budget can no longer decide
/// a modulus. Coprime factors can lift independently by the Chinese remainder theorem.
pub(super) fn local_obstruction(terms: &Terms, ctx: &dyn SortContext) -> bool {
    let system = System::new(&[terms], ctx);
    let mut primes = Vec::new();
    for n in 2usize.. {
        if !consume_proof_budget(primes.len() + 1, terms.len()) {
            break;
        }
        let divisor = primes
            .iter()
            .copied()
            .take_while(|p| *p <= n / p)
            .find(|p| n % p == 0);
        if let Some(p) = divisor {
            let mut rest = n;
            while rest % p == 0 {
                rest /= p;
            }
            if rest != 1 {
                continue;
            }
        } else {
            primes.push(n);
        }
        match system.excludes_zero(&BigInt::from(n), None) {
            Some(true) => return true,
            Some(false) => {}
            None => break,
        }
    }
    false
}

pub(super) fn excludes(terms: &Terms, ctx: &dyn SortContext) -> bool {
    let system = System::new(&[terms], ctx);
    for n in &system.moduli {
        // A variable whose every coefficient is divisible by n disappears.
        // Recognize a shared linear coordinate before reducing coefficients;
        // their integer ratios carry the gradient certificate.
        let mut removed = HashMap::new();
        for (m, c) in terms {
            for v in m {
                *removed.entry(v).or_insert(true) &= (c % n).is_zero();
            }
        }
        if !removed.values().any(|v| *v) || removed.values().filter(|v| !**v).count() < 2 {
            continue;
        }
        let projected: Terms = terms
            .iter()
            .filter(|(m, _)| !m.iter().any(|v| removed[v]))
            .map(|(m, c)| (m.clone(), c.clone()))
            .collect();
        let degree = projected.keys().map(Vec::len).max().unwrap_or(0);
        if degree < 2 {
            continue;
        }
        if let Some((axis, coefficients)) = super::direction::project(&projected, degree, ctx) {
            let univariate: Terms = coefficients
                .into_iter()
                .enumerate()
                .filter(|(_, k)| !k.is_zero())
                .map(|(power, k)| (vec![axis.clone(); power], k))
                .collect();
            if System::new(&[&univariate], ctx).excludes_zero(n, None) == Some(true) {
                return true;
            }
        }
    }
    system.impossible()
}
