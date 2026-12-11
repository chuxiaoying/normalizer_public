//! Eliminate affine equalities on exact integers without assuming that a
//! system must have full rank to be inconsistent. When every variable is
//! determined, back-substitution checks integer rather than rational solutions.
use crate::{builder as b, expr::Comparison, BinOpKind, Expr, SortContext, SymVarOrigin};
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
    if integer_row(left).is_some()
        && ({
            normalizer_feedback::expect_condition(integer_row(right).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:31:39");
            false
        })
    {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:31:68", None, None)
    }
    if left_offset.is_zero() && right_offset.is_zero() {
        return None;
    }
    if left == right {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:37:22", None, None)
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

/// The remainder of an acquired exact integer uses its already settled
/// quotient. Move the constant to the multiple only when that whole
/// comparison is the smaller representation.
pub(super) fn isolate_remainder(expr: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
    let operands @ (BinOpKind::Eq | BinOpKind::Ne, ..) = expr.as_binop()? else {
        return None;
    };
    let (op, value, residue) =
        super::constraint::comparison_literal_rhs(operands, |value| value.as_lit()?.as_integer())?;
    let (BinOpKind::Sub, dividend, multiple) = value.as_binop()? else {
        return None;
    };
    let (BinOpKind::Mul, left, right) = multiple.as_binop()? else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:72:67", None, None)
    };
    let (factor, quotient) = if left.as_lit().is_some() {
        (left, right)
    } else {
        (right, left)
    };
    if !crate::domains::integer_quotient::is_quotient(quotient) {
        return None;
    }
    let (_, [number, divisor]) = quotient.as_call()? else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:79:59", None, None)
    };
    if ({
        normalizer_feedback::expect_condition(number != dividend, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:82:8");
        false
    }) || ({
        normalizer_feedback::expect_condition(divisor != factor, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:83:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(value.may_observe_sql_unknown(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:84:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(!super::integer_ac::total_with_temporals(value, ctx), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:85:12");
        false
    }) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/integer_equations.rs:86:5", None, None)
    }
    let adjusted = crate::normalize_with(b::add(multiple.clone(), b::lit_integer(residue)), ctx);
    let candidate = crate::canonical_order::orient_ordered_expression(
        &b::binop_public(op, dividend.clone(), adjusted),
        ctx,
    );
    crate::canonical_order_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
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

#[derive(Clone, Default, PartialEq, Eq)]
struct Equation {
    coefficients: BTreeMap<String, BigInt>,
    constant: BigInt,
}

impl Equation {
    fn accumulate(&mut self, value: &Expr, factor: &BigInt) -> Option<()> {
        if let Some(n) = value.as_lit().and_then(crate::Lit::as_integer) {
            self.constant += factor * n;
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
pub(super) fn isolate_affine_subject(expr: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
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
    // This walks one bounded expression and collects its exact coefficients.
    // It is a local algebraic rewrite, not search across independent
    // premises. A reduced proof-search budget must not skip canonicalization
    // of this expression. The enclosing fixed-point step budget still applies.
    if expr.size() > 256 || expr.depth() > 48 {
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
    let mut coefficients = affine.coefficients.iter();
    let (name, coefficient) = coefficients.next()?;
    let (name, mut coefficient) = (name.clone(), coefficient.clone());
    let difference_right = if let Some((other, opposite)) = coefficients.next() {
        if coefficient != -opposite || coefficients.len() != 0 {
            // A general affine ordering has no single subject to isolate.
            // But equality requires the constant to belong to the lattice
            // generated by the already-acquired integer coefficients.
            if matches!(op, Eq | Ne) {
                let factor = coefficients.fold(
                    coefficient_gcd(coefficient.abs(), opposite),
                    |gcd, (_, coefficient)| coefficient_gcd(gcd, coefficient),
                );
                if !(&affine.constant % &factor).is_zero() {
                    return Some(b::lit_bool(matches!(op, Ne)));
                }
                if !factor.is_one() {
                    // Divide the complete same-domain predicate, never
                    // isolate one term by forgetting the other summands.
                    // Fix the leading sign too: -1 * x retains an
                    // operation that the equivalent positive unit avoids.
                    let comparison = crate::canonical_order::orient_ordered_expression(
                        &affine_predicate(&primitive(affine), op.into())?,
                        ctx,
                    );
                    return crate::canonical_order::canonical_cost_compare(&comparison, expr, ctx)
                        .is_lt()
                        .then_some(comparison);
                }
            }
            return None;
        }
        Some(b::param(other.clone(), crate::ScalarSymbolType::Integer))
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
pub(super) struct ExactDifferenceComparison {
    pub(super) op: Comparison,
    pub(super) operands: (Expr, Expr),
    pub(super) bound: BigInt,
}

impl ExactDifferenceComparison {
    pub(super) fn into_expression(self) -> (BinOpKind, Expr, BigInt) {
        let (left, right) = self.operands;
        (self.op.into(), b::sub(left, right), self.bound)
    }
}

pub(super) fn exact_difference_comparison(expr: &Expr) -> Option<ExactDifferenceComparison> {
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
    if terms.next().is_some()
        || coefficient != -opposite
        || ({
            if !coefficient.abs().is_one() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB integer_equations:348:62:348:89:T",
                    None,
                    None,
                )
            } else {
                false
            }
        })
    {
        return None;
    }
    let bound = if coefficient.is_negative() {
        op = op.swapped();
        affine.constant
    } else {
        -affine.constant
    };
    let input = |name| b::param(name, crate::ScalarSymbolType::Integer);
    Some(ExactDifferenceComparison {
        op,
        operands: (input(left), input(right)),
        bound,
    })
}

// Divide both sides by a nonzero common factor and fix the leading
// sign. This identifies equal integer solution sets without selecting
// particular values for free inputs.
fn primitive(mut equation: Equation) -> Equation {
    let factor = equation
        .coefficients
        .values()
        .fold(equation.constant.abs(), coefficient_gcd);
    if ({
        if !factor.is_zero() {
            true
        } else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFB integer_equations:373:8:373:25:F",
                None,
                None,
            )
        }
    }) && !factor.is_one()
    {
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

fn coefficient_gcd(mut factor: BigInt, coefficient: &BigInt) -> BigInt {
    let mut term = coefficient.abs();
    while !term.is_zero() {
        let remainder = &factor % &term;
        factor = term;
        term = remainder;
    }
    factor
}

fn predicate(equation: &Equation) -> Option<Expr> {
    affine_predicate(equation, BinOpKind::Eq)
}

fn affine_predicate(equation: &Equation, op: BinOpKind) -> Option<Expr> {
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
    Some(b::binop_public(
        op,
        left,
        b::lit_integer(-&equation.constant),
    ))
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

/// Two equalities over three exact integer inputs can expose a smaller
/// complete basis by clearing the shared variables. The three cyclic column
/// orders cover every pair of independent pivot columns. Each row replacement
/// multiplies by a nonzero pivot and subtracts a multiple of the retained row,
/// so the conjunction (not merely each published row) retains its truth set.
fn canonical_residual_pair(
    equations: &[Equation; 2],
    variables: &[&str; 3],
    conjuncts: &[Expr; 2],
    ctx: &dyn SortContext,
) -> Option<Expr> {
    if equations.iter().any(|row| row.coefficients.is_empty()) {
        return None;
    }
    let input_nodes = conjuncts.iter().map(Expr::size).sum();
    // Three two-row matrices, each with three input columns and a constant.
    // This candidate family is required, not an optional feasibility proof.
    if !super::require_candidate_budget(3 * 2 * 4, input_nodes) {
        return None;
    }

    let conjunction = |mut terms: Vec<Expr>| {
        terms.sort_by(|left, right| crate::canonical_order_compare(left, right, ctx));
        super::logical_chain::rebuild_and(&terms)
    };
    let original = conjunction(conjuncts.to_vec());
    let mut best = original.clone();
    for first in 0..variables.len() {
        let mut rows = equations.clone();
        let mut next_pivot = 0;
        for name in variables.iter().cycle().skip(first).take(variables.len()) {
            let Some(index) = (next_pivot..rows.len())
                .find(|&index| rows[index].coefficients.contains_key(*name))
            else {
                continue;
            };
            rows.swap(index, next_pivot);
            let pivot = &rows[next_pivot];
            let coefficient = &pivot.coefficients[*name];
            let other = 1 - next_pivot;
            if let Some(scale) = rows[other].coefficients.get(*name) {
                let mut replacement = Equation {
                    coefficients: BTreeMap::new(),
                    constant: &rows[other].constant * coefficient - &pivot.constant * scale,
                };
                for &column in variables {
                    let left = rows[other].coefficients.get(column);
                    let right = pivot.coefficients.get(column);
                    let value = left.map_or_else(BigInt::zero, |value| value * coefficient)
                        - right.map_or_else(BigInt::zero, |value| value * scale);
                    if !value.is_zero() {
                        replacement.coefficients.insert(column.to_owned(), value);
                    }
                }
                rows[other] = replacement;
            }
            next_pivot += 1;
        }

        let mut terms = Vec::with_capacity(rows.len());
        for row in rows {
            if row.coefficients.is_empty() {
                if !row.constant.is_zero() {
                    return Some(b::lit_bool(false));
                }
                continue;
            }
            let divisor = row
                .coefficients
                .values()
                .fold(BigInt::zero(), coefficient_gcd);
            if !(&row.constant % divisor).is_zero() {
                return Some(b::lit_bool(false));
            }
            let term = predicate(&primitive(row))?;
            terms.push(crate::try_normalize_with(term, ctx).ok()?);
        }

        let candidate = conjunction(terms);
        if crate::canonical_order_compare(&candidate, &best, ctx).is_lt() {
            best = candidate;
        }
    }
    (best != original).then_some(best)
}

pub(super) fn solve(conjuncts: &[Expr], ctx: &dyn SortContext) -> Option<Expr> {
    // Keep general feasibility proofs bounded and optional. A skipped proof
    // never replaces any part of the original conjunction.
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
    if let (Ok(rows), Ok(terms)) = (
        <&[Equation; 2]>::try_from(equations.as_slice()),
        <&[Expr; 2]>::try_from(conjuncts),
    ) {
        let mut names = variables.iter().map(String::as_str);
        if let (Some(first), Some(second), Some(third), None) =
            (names.next(), names.next(), names.next(), names.next())
        {
            if let Some(reduced) =
                canonical_residual_pair(rows, &[first, second, third], terms, ctx)
            {
                return Some(reduced);
            }
        }
    }
    solve_affine_system(&equations, variables)
        .or_else(|| remove_repeated_classes(equations, conjuncts))
}

fn solve_affine_system(equations: &[Equation], variables: BTreeSet<String>) -> Option<Expr> {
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

    // Fraction-free Gaussian elimination (Bareiss). Every intermediate
    // division is exact, including when the matrix needs a row exchange.
    let mut previous = BigInt::one();
    let mut rank = 0;
    for col in 0..n {
        let Some(pivot) = (rank..rows.len()).find(|&r| !rows[r][col].is_zero()) else {
            continue;
        };
        let updates = (rows.len() - rank - 1).saturating_mul(n - col);
        if !super::consume_proof_budget(updates, cells) {
            return None;
        }
        rows.swap(rank, pivot);
        let (leading, tail) = rows.split_at_mut(rank + 1);
        let pivot = &leading[rank];
        for row in tail {
            for c in col + 1..=n {
                row[c] = (&pivot[col] * &row[c] - &row[col] * &pivot[c]) / &previous;
            }
            row[col] = BigInt::zero();
        }
        previous = pivot[col].clone();
        rank += 1;
    }
    // Every coefficient in the trailing rows is now zero, including on
    // skipped free columns. A nonzero right-hand side proves inconsistency
    // even when the system does not determine all variables.
    if rows[rank..].iter().any(|row| !row[n].is_zero()) {
        return Some(b::lit_bool(false));
    }
    if rank < n {
        // Clear each pivot above as well as below. A necessary integer
        // constraint can be hidden in a leading row until the later
        // pivot is removed. We do not choose values for free inputs.
        for pivot_row in (0..rank).rev() {
            let (leading, other) = rows.split_at_mut(pivot_row);
            let pivot = &other[0];
            let column = pivot[..n].iter().position(|value| !value.is_zero())?;
            if !super::consume_proof_budget(n, n) {
                return None;
            }
            let divisor = pivot[..n].iter().fold(BigInt::zero(), coefficient_gcd);
            if !(&pivot[n] % &divisor).is_zero() {
                return Some(b::lit_bool(false));
            }
            for row in leading {
                if row[column].is_zero() {
                    continue;
                }
                let width = n.saturating_add(1);
                if !super::consume_proof_budget(width, width) {
                    return None;
                }
                let scale = row[column].clone();
                for (value, pivot_value) in row.iter_mut().zip(pivot) {
                    *value = &*value * &pivot[column] - &scale * pivot_value;
                }
                // The row still has an earlier nonzero pivot, so its
                // common factor is positive. Divide only to reduce the row.
                let factor = row.iter().fold(BigInt::zero(), coefficient_gcd);
                if !factor.is_one() {
                    for value in row {
                        *value /= &factor;
                    }
                }
            }
        }
        // Passing these necessary tests is not a constructive proof.
        return None;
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
