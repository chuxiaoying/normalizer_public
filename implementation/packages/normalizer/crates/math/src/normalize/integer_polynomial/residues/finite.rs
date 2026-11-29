//! Finite-ring certificates for a polynomial and its simultaneous equations.
use super::{consume_proof_budget, gcd, residue, BTreeSet, BigInt, Image};
use num_traits::{One, ToPrimitive, Zero};

// If ax²+bx+c vanishes, b²-4ac is a square modulo n. Jacobi -1
// excludes squares for any odd modulus, including composite ones.
pub(super) fn quadratic_obstruction(terms: &[(&[usize], BigInt)], m: &BigInt) -> bool {
    let mut a = BigInt::zero();
    let mut b = BigInt::zero();
    let mut c = BigInt::zero();
    let mut subject = None;
    for (v, k) in terms {
        match *v {
            [] => {
                c = k.clone();
                continue;
            }
            [_] => b = k.clone(),
            [x, y] if x == y => a = k.clone(),
            _ => return false,
        }
        if subject.replace(v[0]).is_some_and(|old| old != v[0]) {
            return false;
        }
    }
    if a.is_zero() {
        return false;
    }
    let mut n = m >> m.trailing_zeros().unwrap_or(0);
    if n.is_one() {
        return false;
    }
    let mut t = residue(&(&b * &b - BigInt::from(4) * a * c), &n);
    let mut negative = false;
    while !t.is_zero() {
        if !consume_proof_budget(1, n.bits() as usize) {
            return false;
        }
        let twos = t.trailing_zeros().unwrap_or(0);
        t >>= twos;
        let oct = (&n & BigInt::from(7)).to_u8().unwrap();
        negative ^= twos % 2 == 1 && (oct == 3 || oct == 5);
        negative ^= (&t & BigInt::from(3)) == BigInt::from(3) && oct % 4 == 3;
        (t, n) = (&n % &t, t);
    }
    negative && n.is_one()
}

type Term<'a> = (&'a [usize], usize);
pub(super) struct Equation<'a> {
    pub(super) equal: bool,
    pub(super) m: usize,
    pub(super) terms: Vec<Term<'a>>,
}
pub(super) fn cost(terms: &[Term<'_>]) -> usize {
    terms.iter().map(|(v, _)| v.len() + 1).sum()
}
fn eval(terms: &[Term<'_>], values: &[usize], m: usize) -> usize {
    terms.iter().fold(0u128, |s, (v, c)| {
        let value = v
            .iter()
            .fold(*c as u128, |p, &id| p * values[id] as u128 % m as u128);
        (s + value) % m as u128
    }) as usize
}

// Enumerate with one shared assignment for all occurrences of a variable.
// The charged bound precedes allocation; oversized domains stay unknown.
pub(super) fn assignments(
    vars: &[usize],
    m: usize,
    work: usize,
    mut visit: impl FnMut(&[usize]) -> bool,
) -> Option<bool> {
    let count = m.checked_pow(vars.len().try_into().ok()?)?;
    if !consume_proof_budget(count.checked_mul(work.max(1))?, vars.len()) {
        return None;
    }
    let mut values = vec![0; vars.iter().max().map_or(0, |id| id + 1)];
    for _ in 0..count {
        if visit(&values) {
            return Some(true);
        }
        for &id in vars {
            values[id] += 1;
            if values[id] != m {
                break;
            }
            values[id] = 0;
        }
    }
    Some(false)
}

// Every solution modulo p^k reduces to a solution modulo p^(k-1).
// Extend only surviving assignments. This includes singular roots and charges
// every digit tried, so repeated roots require no invertible-derivative assumption.
pub(super) fn lift_roots(equations: &[Equation<'_>], modulus: usize, prime: usize) -> Option<bool> {
    let vars: Vec<_> = equations
        .iter()
        .flat_map(|eq| eq.terms.iter().flat_map(|(v, _)| v.iter().copied()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let work = equations
        .iter()
        .map(|eq| cost(&eq.terms))
        .sum::<usize>()
        .max(1);
    let width = vars.last().map_or(0, |i| i + 1);
    let count = prime.checked_pow(vars.len().try_into().ok()?)?;
    let mut pending = vec![(1usize, vec![0usize; width])];
    while let Some((base, offset)) = pending.pop() {
        let next = base.checked_mul(prime)?;
        if !consume_proof_budget(count.checked_mul(work)?, width) {
            return None;
        }
        for mut digits in 0..count {
            let mut values = offset.clone();
            for &v in &vars {
                values[v] += base * (digits % prime);
                digits /= prime;
            }
            if equations
                .iter()
                .any(|eq| !eq.accepts(&values, next.min(eq.m)))
            {
                continue;
            }
            if next == modulus {
                return Some(true);
            }
            pending.push((next, values));
        }
    }
    Some(false)
}

impl Equation<'_> {
    pub(super) fn accepts(&self, values: &[usize], m: usize) -> bool {
        (!self.equal && m != self.m) || ((eval(&self.terms, values, m) == 0) == self.equal)
    }

    // With other variables fixed, A*t²+B*t+C=0 requires B²-4AC to be
    // a square. If 2A is a unit it is also sufficient. Cache the square
    // image once for the ring instead of expanding every two-variable cell.
    fn quadratic_fiber(&self) -> Option<bool> {
        let axes: BTreeSet<_> = self
            .terms
            .iter()
            .flat_map(|(v, _)| v.iter().copied())
            .collect();
        if axes.len() < 2 || !self.equal {
            return None;
        }
        for &axis in &axes {
            let mut a = 0;
            let mut linear = Vec::new();
            let mut constant = Vec::new();
            let mut usable = true;
            for &(v, c) in &self.terms {
                let start = v.iter().position(|i| *i == axis);
                match start {
                    None => constant.push((v.to_vec(), c)),
                    Some(_) if v == [axis, axis] => a = c,
                    Some(i) if !v[i + 1..].contains(&axis) => {
                        let mut rest = v.to_vec();
                        rest.remove(i);
                        linear.push((rest, c));
                    }
                    _ => {
                        usable = false;
                        break;
                    }
                }
            }
            if !usable || a == 0 {
                continue;
            }
            if !consume_proof_budget(self.m, self.m) {
                return None;
            }
            let m = self.m as u128;
            let mut squares = vec![false; self.m];
            for t in 0..m {
                squares[(t * t % m) as usize] = true;
            }
            let b: Vec<_> = linear.iter().map(|(v, c)| (v.as_slice(), *c)).collect();
            let c: Vec<_> = constant.iter().map(|(v, c)| (v.as_slice(), *c)).collect();
            let vars = axes
                .iter()
                .copied()
                .filter(|i| *i != axis)
                .collect::<Vec<_>>();
            let possible = assignments(&vars, self.m, cost(&b) + cost(&c) + 1, |at| {
                let b = eval(&b, at, self.m) as u128;
                let c = eval(&c, at, self.m) as u128;
                let four_a = (4 * a as u128) % m;
                let disc = (b * b % m + m - four_a * c % m) % m;
                squares[disc as usize]
            })?;
            if !possible {
                return Some(true);
            }
            if gcd(BigInt::from(self.m), &(BigInt::from(a) * 2)).is_one() {
                return Some(false);
            }
        }
        None
    }

    pub(super) fn excludes_zero(&self) -> Option<bool> {
        if let Some(answer) = self.quadratic_fiber() {
            return Some(answer);
        }
        self.image().map(|image| match image {
            Image::Full => false,
            Image::Points(values) => {
                if self.equal {
                    !values.contains(&0)
                } else {
                    values.iter().all(|&v| v == 0)
                }
            }
        })
    }

    pub(super) fn image(&self) -> Option<Image> {
        // Terms sharing a variable must be evaluated together. Components
        // with disjoint variables combine by the sum of their residue sets.
        let mut groups: Vec<(BTreeSet<usize>, Vec<Term<'_>>)> = Vec::new();
        let mut offset = 0;
        for &(v, c) in &self.terms {
            if v.is_empty() {
                offset = c;
                continue;
            }
            let mut vars: BTreeSet<_> = v.iter().copied().collect();
            let mut terms = vec![(v, c)];
            let mut i = 0;
            while i < groups.len() {
                if vars.is_disjoint(&groups[i].0) {
                    i += 1;
                    continue;
                }
                let (other, rest) = groups.swap_remove(i);
                vars.extend(other);
                terms.extend(rest);
            }
            groups.push((vars, terms));
        }
        let mut sums = BTreeSet::from([offset]);
        for (vars, terms) in groups {
            let mut values = BTreeSet::new();
            assignments(
                &vars.into_iter().collect::<Vec<_>>(),
                self.m,
                cost(&terms),
                |at| {
                    values.insert(eval(&terms, at, self.m));
                    values.len() == self.m
                },
            )?;
            if sums.len() + values.len() > self.m {
                return Some(Image::Full);
            }
            if !consume_proof_budget(sums.len().saturating_mul(values.len()), values.len()) {
                return None;
            }
            sums = sums
                .into_iter()
                .flat_map(|a| {
                    values
                        .iter()
                        .map(move |&b| ((a as u128 + b as u128) % self.m as u128) as usize)
                })
                .collect();
        }
        Some(Image::Points(sums))
    }
}
