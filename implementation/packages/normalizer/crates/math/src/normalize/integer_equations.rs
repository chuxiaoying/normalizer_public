//! Eliminate affine equalities over exact integer inputs. A contradictory row
//! or indivisible lattice constraint proves failure even with free variables.
//! Full-rank systems additionally determine a point by back-substitution.
use crate::{builder as b, BinOpKind, Expr, SortContext, SymVarOrigin};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use std::collections::{BTreeMap, BTreeSet};

/// Move exact literal offsets in a two-sided affine equality to the
/// canonical *other* operand. Subject identities and the relation itself do
/// not change; this is not a solver for an underdetermined equation.
pub(super) fn isolate_offset(expr: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
    let (op @ (BinOpKind::Eq | BinOpKind::Ne), left, right) = expr.as_binop()? else {
        return None;
    };
    // An opaque receipt or staged observation does not become a total
    // integer merely because the comparison returns a Boolean.
    if [left, right].iter().any(|value| {
        value.size() > 256 || value.depth() > 48 || !super::integer_ac::total_integer(value)
    }) {
        return None;
    }
    let (mut left, mut left_offset) = split_offset(left);
    let (mut right, mut right_offset) = split_offset(right);
    if !affine_subject(left) || !affine_subject(right) {
        return None;
    }
    // Two row values may belong to different scopes. This rule admits a
    // single acquired row against one exact entry input, not comparisons
    // between rows; preserve the original scoped operand.
    if integer_row(left).is_some() && integer_row(right).is_some() {
        return None;
    }
    if left_offset.is_zero() && right_offset.is_zero() {
        return None;
    }
    if left == right {
        return Some(b::lit_bool(
            (left_offset == right_offset) == (op == BinOpKind::Eq),
        ));
    }
    if crate::canonical_order_compare(left, right, ctx).is_gt() {
        std::mem::swap(&mut left, &mut right);
        std::mem::swap(&mut left_offset, &mut right_offset);
    }

    let offset = right_offset - left_offset;
    let adjusted = if offset.is_zero() {
        right.clone()
    } else if offset.is_positive() {
        b::add(right.clone(), b::lit_integer(offset))
    } else {
        b::sub(right.clone(), b::lit_integer(-offset))
    };
    let result = b::binop_public(op, left.clone(), adjusted);
    (result != *expr).then_some(result)
}

fn integer_row(expr: &Expr) -> Option<&str> {
    match expr.kind() {
        crate::expr::ExprKind::RowValue {
            alias,
            acquired_number: Some(crate::expr::AcquiredRowNumber::Integer),
            ..
        } => Some(alias),
        _ => None,
    }
}

fn affine_subject(expr: &Expr) -> bool {
    direct_integer_input(expr).is_some() || integer_row(expr).is_some()
}

fn direct_integer_input(expr: &Expr) -> Option<&str> {
    match expr.as_sym_var()? {
        SymVarOrigin::Parameter {
            name,
            primitive_type,
        } if primitive_type == "integer"
            && !name.starts_with('$')
            && !name.contains(['.', '[', ']']) =>
        {
            Some(name)
        }
        _ => None,
    }
}

fn split_offset(mut value: &Expr) -> (&Expr, BigInt) {
    let mut offset = BigInt::zero();
    while let Some((op, left, right)) = value.as_binop() {
        match op {
            BinOpKind::Add => {
                if let Some(n) = right.as_lit().and_then(crate::Lit::as_integer) {
                    offset += n;
                    value = left;
                } else if let Some(n) = left.as_lit().and_then(crate::Lit::as_integer) {
                    offset += n;
                    value = right;
                } else {
                    break;
                }
            }
            BinOpKind::Sub => {
                let Some(n) = right.as_lit().and_then(crate::Lit::as_integer) else {
                    break;
                };
                offset -= n;
                value = left;
            }
            _ => break,
        }
    }
    (value, offset)
}

#[derive(Default, PartialEq, Eq)]
struct Equation {
    coefficients: BTreeMap<String, BigInt>,
    constant: BigInt,
}

impl Equation {
    fn accumulate(&mut self, value: &Expr, factor: &BigInt) -> Option<()> {
        if let Some(n) = value.as_lit().and_then(crate::Lit::as_integer) {
            self.constant += factor * n;
        } else if let Some((crate::UnaryOpKind::Neg, inner)) = value.as_unary_op() {
            self.accumulate(inner, &-factor)?;
        } else if let Some(name) = direct_integer_input(value) {
            *self.coefficients.entry(name.to_owned()).or_default() += factor;
        } else {
            let (op, left, right) = value.as_binop()?;
            match op {
                BinOpKind::Add | BinOpKind::Sub => {
                    self.accumulate(left, factor)?;
                    self.accumulate(
                        right,
                        &if op == BinOpKind::Sub {
                            -factor
                        } else {
                            factor.clone()
                        },
                    )?;
                }
                BinOpKind::Mul => {
                    let (multiple, term) = left
                        .as_lit()
                        .and_then(crate::Lit::as_integer)
                        .map(|n| (n, right))
                        .or_else(|| {
                            right
                                .as_lit()
                                .and_then(crate::Lit::as_integer)
                                .map(|n| (n, left))
                        })?;
                    self.accumulate(term, &(factor * multiple))?;
                }
                _ => return None,
            }
        }
        Some(())
    }
}

/// MA-02: isolate an acquired integer or the difference of two acquired
/// integers when coefficients prove exactly that same ordered difference.
pub(super) fn isolate_affine_subject(expr: &Expr) -> Option<Expr> {
    let (op, left, right) = expr.as_binop()?;
    let mut op = op.comparison()?;
    let affine_work = |operand: &Expr| {
        matches!(
            operand.as_binop(),
            Some((BinOpKind::Add | BinOpKind::Sub | BinOpKind::Mul, _, _))
        )
    };
    if !affine_work(left) && !affine_work(right) {
        return None;
    }
    let nodes = expr.size();
    if nodes > 256 || expr.depth() > 48 || !super::consume_proof_budget(nodes, nodes) {
        return None;
    }
    let mut affine = Equation::default();
    affine.accumulate(left, &BigInt::one())?;
    affine.accumulate(right, &-BigInt::one())?;
    affine
        .coefficients
        .retain(|_, coefficient| !coefficient.is_zero());
    use crate::expr::Comparison::*;
    if affine.coefficients.is_empty() {
        return Some(b::lit_bool(BinOpKind::from(op)
            .comparison_test::<BigInt>()?(
            &affine.constant, &BigInt::zero()
        )));
    }
    if matches!(op, Eq | Ne) && affine.coefficients.len() > 1 {
        let divisor = affine.coefficients.values().fold(BigInt::zero(), gcd);
        if !(&affine.constant % divisor).is_zero() {
            return Some(b::lit_bool(matches!(op, Ne)));
        }
    }
    let mut coefficients = affine.coefficients.into_iter();
    let (name, mut coefficient) = coefficients.next()?;
    let difference_right = if let Some((other, opposite)) = coefficients.next() {
        if coefficient != -opposite || coefficients.next().is_some() {
            return None;
        }
        Some(b::param(other, crate::ScalarSymbolType::Integer))
    } else {
        None
    };
    let mut bound = -affine.constant;
    if coefficient.is_negative() {
        coefficient = -coefficient;
        bound = -bound;
        op = op.swapped();
    }
    let quotient = &bound / &coefficient;
    let exact = (&bound % &coefficient).is_zero();
    let floor = if !exact && bound.is_negative() {
        &quotient - 1
    } else {
        quotient
    };
    let ceil = if exact { floor.clone() } else { &floor + 1 };
    let (direction, endpoint) = match op {
        Eq | Ne if !exact => return Some(b::lit_bool(matches!(op, Ne))),
        Eq | Ne => (op, floor),
        Lt => (Lt, ceil),
        Le => (Lt, floor + 1),
        Gt => (Gt, floor),
        Ge => (Gt, ceil - 1),
    };
    let paired = difference_right.is_some();
    let right = match difference_right {
        None => b::lit_integer(endpoint),
        Some(other) if endpoint.is_zero() => other,
        Some(other) if endpoint.is_positive() => b::add(other, b::lit_integer(endpoint)),
        Some(other) => b::sub(other, b::lit_integer(-endpoint)),
    };
    let result = b::binop_public(
        direction.into(),
        b::param(name, crate::ScalarSymbolType::Integer),
        right,
    );
    // A two-input comparison can already be compact. Do not reorient it
    // at an equal cost here; the shared comparer owns those choices.
    (result != *expr
        && (!paired
            || crate::canonical_order::canonical_cost_compare(
                &result,
                expr,
                &crate::DefaultSortContext,
            )
            .is_lt()))
    .then_some(result)
}

/// For coverage proofs only: express comparisons of the same two input
/// values in the common coordinate x - y. Published source expressions keep
/// their own typed structure and may use different strict orientations.
pub(super) fn exact_difference_comparison(expr: &Expr) -> Option<(BinOpKind, Expr, BigInt)> {
    let (op, left, right) = expr.as_binop()?;
    let mut op = op.comparison()?;
    let mut affine = Equation::default();
    affine.accumulate(left, &BigInt::one())?;
    affine.accumulate(right, &-BigInt::one())?;
    let mut terms = affine
        .coefficients
        .into_iter()
        .filter(|(_, value)| !value.is_zero());
    let (left, coefficient) = terms.next()?;
    let (right, opposite) = terms.next()?;
    if terms.next().is_some() || coefficient != -opposite || !coefficient.abs().is_one() {
        return None;
    }
    let bound = if coefficient.is_negative() {
        op = op.swapped();
        affine.constant
    } else {
        -affine.constant
    };
    let input = |name| b::param(name, crate::ScalarSymbolType::Integer);
    Some((op.into(), b::sub(input(left), input(right)), bound))
}

fn gcd(mut a: BigInt, n: &BigInt) -> BigInt {
    let mut b = n.abs();
    while !b.is_zero() {
        (a, b) = (b.clone(), a % b);
    }
    a
}

// Evaluate a pure ring result in its own selected arm. Bind only direct
// entry parameters from necessary equalities; scoped reads remain untouched.
pub(super) fn value_at_guard(value: &Expr, guard: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
    if !super::integer_ac::total_with_temporals(value, ctx) || value.size() < 2 {
        return None;
    }
    fn facts<'a>(g: &'a Expr, out: &mut BTreeMap<&'a str, Expr>) {
        if let Some((op, l, r)) = g.as_binop() {
            if op == BinOpKind::And {
                facts(l, out);
                facts(r, out);
            }
            if op == BinOpKind::Eq {
                for (a, b) in [(l, r), (r, l)] {
                    if let Some(name) = direct_integer_input(a) {
                        if b.as_lit().and_then(crate::Lit::as_integer).is_some() {
                            out.insert(name, b.clone());
                        }
                    }
                }
            }
        }
    }
    let mut known = BTreeMap::new();
    facts(guard, &mut known);
    if !value.vars().iter().any(|k| known.contains_key(k.as_str())) {
        return None;
    }
    fn apply(v: &Expr, known: &BTreeMap<&str, Expr>) -> Expr {
        if let Some(found) = direct_integer_input(v).and_then(|k| known.get(k)) {
            return found.clone();
        }
        if let Some((op, l, r)) = v.as_binop() {
            return b::binop_public(op, apply(l, known), apply(r, known));
        }
        if let Some((crate::UnaryOpKind::Neg, x)) = v.as_unary_op() {
            return b::neg(apply(x, known));
        }
        v.clone()
    }
    let candidate = crate::normalize_with(apply(value, &known), ctx);
    crate::canonical_order::canonical_cost_compare(&candidate, value, ctx)
        .is_lt()
        .then_some(candidate)
}

// Divide both sides by a nonzero common factor and fix the leading
// sign. This identifies equal integer solution sets without selecting
// particular values for free inputs.
fn primitive(mut equation: Equation) -> Equation {
    let factor = equation
        .coefficients
        .values()
        .fold(equation.constant.abs(), gcd);
    if !factor.is_zero() && !factor.is_one() {
        equation.constant /= &factor;
        for coefficient in equation.coefficients.values_mut() {
            *coefficient /= &factor;
        }
    }
    if equation
        .coefficients
        .values()
        .next()
        .unwrap_or(&equation.constant)
        .is_negative()
    {
        equation.constant = -equation.constant;
        for coefficient in equation.coefficients.values_mut() {
            *coefficient = -std::mem::take(coefficient);
        }
    }
    equation
}

fn predicate(equation: &Equation) -> Option<Expr> {
    let left = equation
        .coefficients
        .iter()
        .map(|(name, coefficient)| {
            let input = b::param(name, crate::ScalarSymbolType::Integer);
            if coefficient.is_one() {
                input
            } else {
                b::mul(b::lit_integer(coefficient.clone()), input)
            }
        })
        .reduce(b::add)?;
    Some(b::eq(left, b::lit_integer(-&equation.constant)))
}

fn remove_repeated_classes(equations: Vec<Equation>, conjuncts: &[Expr]) -> Option<Expr> {
    let mut classes: Vec<(Equation, usize, bool)> = Vec::new();
    for (index, equation) in equations.into_iter().enumerate() {
        let equation = primitive(equation);
        if let Some((_, _, repeated)) = classes.iter_mut().find(|(e, _, _)| *e == equation) {
            *repeated = true;
        } else {
            classes.push((equation, index, false));
        }
    }
    if classes.len() == conjuncts.len() {
        return None;
    }
    classes
        .into_iter()
        .map(|(equation, index, repeated)| {
            if repeated {
                predicate(&equation).unwrap_or_else(|| conjuncts[index].clone())
            } else {
                conjuncts[index].clone()
            }
        })
        .reduce(b::and)
}

pub(super) fn solve(original: &Expr, conjuncts: &[Expr], ctx: &dyn SortContext) -> Option<Expr> {
    // Elimination uses only direct, already acquired integer parameters.
    // The caller flattens a binary AND, providing at least two conjuncts.
    let mut equations = Vec::new();
    let mut variables = BTreeSet::new();
    for predicate in conjuncts {
        let (BinOpKind::Eq, left, right) = predicate.as_binop()? else {
            return None;
        };
        let mut equation = Equation::default();
        equation.accumulate(left, &BigInt::one())?;
        equation.accumulate(right, &-BigInt::one())?;
        equation.coefficients.retain(|_, value| !value.is_zero());
        variables.extend(equation.coefficients.keys().cloned());
        equations.push(equation);
    }
    eliminate(&equations, variables, original, ctx)
        .or_else(|| remove_repeated_classes(equations, conjuncts))
}

fn eliminate(
    equations: &[Equation],
    variables: BTreeSet<String>,
    original: &Expr,
    ctx: &dyn SortContext,
) -> Option<Expr> {
    let n = variables.len();
    if equations.iter().all(|eq| eq.coefficients.len() < 2) {
        return None;
    }
    let cells = equations.len().saturating_mul(n.saturating_add(1));
    if !super::consume_proof_budget(cells, cells) {
        return None;
    }
    let variables: Vec<_> = variables.into_iter().collect();
    let mut rows: Vec<Vec<BigInt>> = equations
        .into_iter()
        .map(|eq| {
            variables
                .iter()
                .map(|v| eq.coefficients.get(v).cloned().unwrap_or_default())
                .chain([-&eq.constant])
                .collect()
        })
        .collect();

    // Scan free columns as well. A rank-deficient system can still
    // contradict itself over the rationals or on the integer lattice.
    let mut rank = 0;
    for col in 0..n {
        let Some(pivot) = (rank..rows.len()).find(|&r| !rows[r][col].is_zero()) else {
            continue;
        };
        rows.swap(rank, pivot);
        let (leading, tail) = rows.split_at_mut(rank + 1);
        let pivot = &leading[rank];
        for row in tail {
            if row[col].is_zero() {
                continue;
            }
            if !super::consume_proof_budget(n + 1, n + 1) {
                return None;
            }
            if !cancel_column(row, pivot, col) {
                return Some(b::lit_bool(false));
            }
        }
        rank += 1;
        if rank == rows.len() {
            break;
        }
    }
    if rows[rank..]
        .iter()
        .any(|row| row[..n].iter().all(Zero::is_zero) && !row[n].is_zero())
    {
        return Some(b::lit_bool(false));
    }
    if rank < n {
        return solve_with_free_inputs(&mut rows[..rank], &variables, original, ctx);
    }
    let mut solution = vec![BigInt::zero(); n];
    for col in (0..n).rev() {
        let row = &rows[col];
        let remainder = &row[n] - (col + 1..n).map(|c| &row[c] * &solution[c]).sum::<BigInt>();
        if (&remainder % &row[col]) != BigInt::zero() {
            return Some(b::lit_bool(false));
        }
        solution[col] = remainder / &row[col];
    }
    variables
        .iter()
        .zip(solution)
        .map(|(name, value)| {
            b::eq(
                b::param(name, crate::ScalarSymbolType::Integer),
                b::lit_integer(value),
            )
        })
        .reduce(b::and)
}

fn solve_with_free_inputs(
    active: &mut [Vec<BigInt>],
    variables: &[String],
    original: &Expr,
    ctx: &dyn SortContext,
) -> Option<Expr> {
    let n = variables.len();
    // Clear pivot variables above their leading row as well. This can
    // determine individual inputs without fixing the free coordinates.
    for index in (1..active.len()).rev() {
        let (above, tail) = active.split_at_mut(index);
        let pivot = &tail[0];
        let col = pivot[..n].iter().position(|x| !x.is_zero())?;
        for row in above.iter_mut().filter(|r| !r[col].is_zero()) {
            if !super::consume_proof_budget(n + 1, n + 1) {
                return None;
            }
            if !cancel_column(row, pivot, col) {
                return Some(b::lit_bool(false));
            }
        }
    }
    let candidate = active
        .iter()
        .map(|row| {
            let coefficients = variables
                .iter()
                .zip(row)
                .filter(|(_, k)| !k.is_zero())
                .map(|(v, k)| (v.clone(), k.clone()))
                .collect();
            predicate(&primitive(Equation {
                coefficients,
                constant: -&row[n],
            }))
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .reduce(b::and)?;
    if !admits_integer_point(active, n)? {
        return Some(b::lit_bool(false));
    }
    crate::canonical_order::canonical_cost_compare(&candidate, original, ctx)
        .is_lt()
        .then_some(candidate)
}

// Keep the pivot equation and replace the other row by an equivalent
// integer constraint. Dividing by its content also detects impossible rows.
fn cancel_column(row: &mut [BigInt], pivot: &[BigInt], col: usize) -> bool {
    let divisor = gcd(pivot[col].abs(), &row[col]);
    let a = &pivot[col] / &divisor;
    let b = &row[col] / divisor;
    for (value, other) in row.iter_mut().zip(pivot) {
        *value = &a * &*value - &b * other;
    }
    let (rhs, coefficients) = row.split_last_mut().expect("augmented matrix row");
    let divisor = coefficients.iter().fold(BigInt::zero(), gcd);
    if divisor.is_zero() {
        return rhs.is_zero();
    }
    if !(&*rhs % &divisor).is_zero() {
        return false;
    }
    if !divisor.is_one() {
        *rhs /= &divisor;
        for k in coefficients {
            *k /= &divisor;
        }
    }
    true
}

// Free variables can be coupled by divisibility constraints in different
// rows. Reparameterize their integer coordinates with reversible column
// operations. Each row then fixes one coordinate and leaves the others free.
fn admits_integer_point(rows: &mut [Vec<BigInt>], n: usize) -> Option<bool> {
    if rows.iter().all(|row| row[n].is_zero()) {
        return Some(true);
    }
    for col in 0..rows.len() {
        let active = &mut rows[col..];
        // The input consists of independent rows. Previous substitutions
        // preserve their rank on the remaining coordinates.
        let pivot = (col..n).find(|&i| !active[0][i].is_zero())?;
        for row in active.iter_mut() {
            row.swap(col, pivot);
        }
        for other in col + 1..n {
            while !active[0][other].is_zero() {
                if !super::consume_proof_budget(active.len(), n + 1) {
                    return None;
                }
                let quotient = &active[0][other] / &active[0][col];
                let swap = !(&active[0][other] % &active[0][col]).is_zero();
                for row in active.iter_mut() {
                    let reduced = &row[other] - &quotient * &row[col];
                    row[other] = reduced;
                    if swap {
                        row.swap(col, other);
                    }
                }
            }
        }
        let (pivot, tail) = active.split_first_mut()?;
        if !(&pivot[n] % &pivot[col]).is_zero() {
            return Some(false);
        }
        let fixed = &pivot[n] / &pivot[col];
        for row in tail {
            let contribution = &row[col] * &fixed;
            row[n] -= contribution;
        }
    }
    Some(true)
}
