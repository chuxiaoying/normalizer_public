//! CF-11 for complete CASE over closed, already acquired Boolean parameters.
//! Enumerate guards by cost on the actual remaining truth set, and use the
//! same structural key for guards and complete result trees.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use crate::{builder as b, BinOpKind as Op, Expr, SortContext, SymVarOrigin, UnaryOpKind};
use normalizer_feedback::Invariant as _;
use num_bigint::{BigInt, BigUint};
use num_traits::{One, Zero};
use std::collections::{BTreeMap, BTreeSet, HashMap};

type Truth = BigUint;

fn is_input(name: &str) -> bool {
    !name.starts_with('$') && !name.contains(['.', '[', ']'])
}

fn boolean(
    expr: &Expr,
    param: &mut impl FnMut(&str) -> Truth,
    all: &Truth,
    scope: Option<&dyn SortContext>,
) -> Option<Truth> {
    if let Some(value) = expr.as_bool() {
        return Some(if value { all.clone() } else { Truth::zero() });
    }
    if let Some(SymVarOrigin::Parameter {
        name,
        primitive_type,
    }) = expr.as_sym_var()
    {
        return (primitive_type == "boolean"
            && (is_input(name) || scope.is_some_and(|ctx| ctx.is_total_boolean_parameter_projection(name))))
            .then(|| param(name));
    }
    if let Some((UnaryOpKind::Not, operand)) = expr.as_unary_op() {
        return Some(all ^ boolean(operand, param, all, scope)?);
    }
    if scope.is_some() && expr.as_total_case_when().is_some() {
        return boolean_result(expr, param, all, scope);
    }
    let (op, left, right) = expr.as_binop()?;
    let (left, right) = (boolean(left, param, all, scope)?, boolean(right, param, all, scope)?);
    match op {
        Op::Eq => Some(all ^ (left ^ right)),
        Op::Ne => Some(left ^ right),
        Op::And => Some(left & right),
        Op::Or => Some(left | right),
        _ => { raise(Unexpected, "coverage blind spot: math/src/normalize/boolean_domains.rs:37:1", None, None) },
    }
}

pub(super) fn is_closed_boolean(expr: &Expr) -> bool {
    is_closed_boolean_in_scope(expr, None)
}

fn is_closed_boolean_in_scope(expr: &Expr, scope: Option<&dyn SortContext>) -> bool {
    boolean(expr, &mut |_| Truth::zero(), &Truth::zero(), scope).is_some()
}

fn closed_result(value: &Expr, scope: Option<&dyn SortContext>) -> bool {
    if let Some((arms, fallback)) = value.as_total_case_when() {
        // CF-11 owns a full Boolean partition, not only its outer arm.
        // A nested numeric or protected guard has its own domain proof.
        // Do not return an unchanged outer CASE and thereby block it.
        return arms
            .iter()
            .all(|(guard, arm)| is_closed_boolean_in_scope(guard, scope) && closed_result(arm, scope))
            && closed_result(fallback, scope);
    }
    if super::boolean_casewhen::total_value(value)
        || (scope.is_some() && ({ normalizer_feedback::expect_condition(is_closed_boolean_in_scope(value, scope), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:71:32"); false }))
    {
        return true;
    }
    if let Some(values) = value.as_array_lit() {
        return values.iter().all(|value| closed_result(value, scope));
    }
    if let Some(entries) = crate::domains::composite::ordered_text_map_entries(value) {
        return entries.iter().all(|value| closed_result(value, scope));
    }
    matches!(
        crate::domains::decimal::view(value),
        Some(crate::domains::decimal::View::Literal(..))
    )
}

struct Guards<'a> {
    all: Truth,
    sort: &'a dyn SortContext,
    known: BTreeMap<Truth, Expr>,
    projected_inputs: BTreeMap<Truth, Expr>,
    layers: Vec<Vec<(Truth, Expr)>>,
}

impl<'a> Guards<'a> {
    fn new(sort: &'a dyn SortContext, all: Truth, vars: BTreeMap<String, Truth>) -> Self {
        let mut known = BTreeMap::from([
            (Truth::zero(), b::lit_bool(false)),
            (all.clone(), b::lit_bool(true)),
        ]);
        let mut projected_inputs = BTreeMap::new();
        for (name, truth) in vars {
            let inputs = if is_input(&name) {
                &mut known
            } else {
                &mut projected_inputs
            };
            inputs.insert(truth, b::param(name, crate::ScalarSymbolType::Boolean));
        }
        let layers = vec![known
            .iter()
            .map(|(truth, value)| (truth.clone(), value.clone()))
            .collect()];
        Self {
            all,
            sort,
            known,
            projected_inputs,
            layers,
        }
    }

    fn guard(&mut self, active: &Truth, desired: &Truth) -> Option<Expr> {
        loop {
            if let Some(best) = self
                .known
                .iter()
                .filter(|(truth, _)| (*truth & active) == *desired)
                .map(|(_, guard)| guard)
                .min_by(|a, b| crate::canonical_order_compare(a, b, self.sort))
            {
                return Some(best.clone());
            }
            self.expand()?;
        }
    }

    fn expand(&mut self) -> Option<()> {
        let cost = self.layers.len();
        // An input field is a read. Its cost is one, unlike a direct binding.
        let mut added = std::mem::take(&mut self.projected_inputs);
        let mut propose = |truth: Truth, expr: Expr| -> Option<()> {
            if self.known.contains_key(&truth) {
                return Some(());
            }
            if !super::require_candidate_budget(1 + (truth.bits() / 64) as usize, expr.size()) {
                return None;
            }
            let expr = crate::normalize_with(expr, self.sort);
            if added
                .get(&truth)
                .is_none_or(|old| crate::canonical_order_compare(&expr, old, self.sort).is_lt())
            {
                added.insert(truth, expr);
            }
            Some(())
        };
        for (truth, expr) in &self.layers[cost - 1] {
            propose(&self.all ^ truth, b::not(expr.clone()))?;
        }
        for left_cost in 0..=(cost - 1) / 2 {
            let right_cost = cost - 1 - left_cost;
            for (a, left) in &self.layers[left_cost] {
                for (z, right) in &self.layers[right_cost] {
                    let (left, right) =
                        if crate::canonical_order_compare(left, right, self.sort).is_gt() {
                            (right, left)
                        } else {
                            (left, right)
                        };
                    propose(a & z, b::and(left.clone(), right.clone()))?;
                    propose(a | z, b::or(left.clone(), right.clone()))?;
                    propose(a ^ z, b::ne(left.clone(), right.clone()))?;
                    propose(&self.all ^ (a ^ z), b::eq(left.clone(), right.clone()))?;
                }
            }
        }
        self.known.extend(
            added
                .iter()
                .map(|(mask, expr)| (mask.clone(), expr.clone())),
        );
        self.layers.push(added.into_iter().collect());
        Some(())
    }
}

#[derive(Clone)]
struct Chain {
    first: (Expr, Expr),
    rest: Vec<(Expr, Expr)>,
    fallback: Expr,
}

impl Chain {
    fn expression(&self) -> Expr {
        let arms = std::iter::once(&self.first)
            .chain(&self.rest)
            .cloned()
            .collect();
        b::case_when(arms, self.fallback.clone())
    }
}

/// Each subset has one remaining domain. Extending its least suffix by a
/// fixed guard preserves both the additive cost order and the slot order.
/// This visits every eligible first arm without materializing permutations.
/// A singleton remainder supplies the fallback of a nonempty chain.
fn least_chain(
    subset: &Truth,
    groups: &[(Truth, Expr)],
    guards: &mut Guards<'_>,
    memo: &mut HashMap<Truth, Chain>,
) -> Option<Chain> {
    if let Some(old) = memo.get(subset) {
        return Some(old.clone());
    }
    let remaining = groups
        .iter()
        .enumerate()
        .filter(|(index, _)| subset.bit(*index as u64))
        .fold(Truth::zero(), |mask, (_, (truth, _))| mask | truth);
    let mut best: Option<(Expr, Chain)> = None;
    for (index, (truth, value)) in groups.iter().enumerate() {
        if !subset.bit(index as u64) {
            continue;
        }
        if !super::require_candidate_budget(1, groups.len()) {
            return None;
        }
        let guard = guards.guard(&remaining, truth)?;
        let mut rest = subset.clone();
        rest.set_bit(index as u64, false);
        let first = (guard, value.clone());
        let chain = if rest.count_ones() == 1 {
            Chain {
                first,
                rest: Vec::new(),
                fallback: groups[rest.trailing_zeros()? as usize].1.clone(),
            }
        } else {
            let mut tail = least_chain(&rest, groups, guards, memo)?;
            tail.rest.insert(0, tail.first);
            Chain {
                first,
                rest: tail.rest,
                fallback: tail.fallback,
            }
        };
        let expression = chain.expression();
        if best.as_ref().is_none_or(|(old, _)| {
            crate::canonical_order_compare(&expression, old, guards.sort).is_lt()
        }) {
            best = Some((expression, chain));
        }
    }
    let (_, best) = best?;
    memo.insert(subset.clone(), best.clone());
    Some(best)
}

fn truth_table(
    mut names: BTreeSet<String>,
    parent: Option<&Expr>,
    scope: Option<&dyn SortContext>,
) -> Option<(BTreeMap<String, Truth>, Truth, Truth)> {
    if let Some(parent) = parent {
        boolean(
            parent,
            &mut |name| {
                names.insert(name.to_owned());
                Truth::zero()
            },
            &Truth::zero(),
            scope,
        )?;
    }
    let Some(count) = 1usize.checked_shl(u32::try_from(names.len()).unwrap_or(u32::MAX)) else {
        super::stop_candidate_search(usize::MAX);
        return None;
    };
    // Charge the actual finite truth table before allocating or enumerating
    // it. This is a resource limit, not a fixed cap on admitted parameters.
    if !super::require_candidate_budget(count.saturating_mul(names.len().max(1)), count) {
        return None;
    }
    let all = (Truth::one() << count) - Truth::one();
    let vars: BTreeMap<_, _> = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let mut truth = Truth::zero();
            for row in (0..count).filter(|row| row & (1 << index) != 0) {
                truth.set_bit(row as u64, true);
            }
            (name, truth)
        })
        .collect();
    let active = match parent {
        Some(parent) => boolean(parent, &mut |name| vars[name].clone(), &all, scope)
            .expect_invariant("parent was checked while collecting Boolean parameters"),
        None => all.clone(),
    };
    Some((vars, all, active))
}

pub(super) fn canonical_closed_guard(value: &Expr) -> Option<Expr> {
    let (vars, all, active) = truth_table(BTreeSet::new(), Some(value), None)?;
    Guards::new(&crate::DefaultSortContext, all.clone(), vars).guard(&all, &active)
}

/// Evaluate a complete CASE whose guards and results contain only pure,
/// total Boolean operations over acquired input parameters.
fn boolean_result(
    expr: &Expr,
    param: &mut impl FnMut(&str) -> Truth,
    all: &Truth,
    scope: Option<&dyn SortContext>,
) -> Option<Truth> {
    let Some((arms, fallback)) = expr.as_total_case_when() else {
        return boolean(expr, param, all, scope);
    };
    let mut result = boolean_result(fallback, param, all, scope)?;
    for (guard, value) in arms.iter().rev() {
        let guard = boolean(guard, param, all, scope)?;
        let value = boolean_result(value, param, all, scope)?;
        result = (&guard & value) | ((all ^ guard) & result);
    }
    Some(result)
}

// Recover an AND/OR formula from a complete monotone Boolean CASE.
fn monotone_formula(value: &Expr) -> Option<Expr> {
    if value.as_bool().is_some()
        || matches!(value.as_sym_var(), Some(SymVarOrigin::Parameter {name, primitive_type})
            if ({ normalizer_feedback::expect_condition(primitive_type == "boolean", true, "coverage blind spot: d299060b0:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:336:16"); true }) && is_input(name))
    {
        return Some(value.clone());
    }
    let (op, left, right) = if let Some((op @ (Op::And | Op::Or), left, right)) = value.as_binop() {
        (op, left, right)
    } else {
        let (arms, fallback) = value.as_total_case_when()?;
        let (guard, selected) = arms.first().filter(|_| arms.len() == 1)?;
        if fallback.as_bool() == Some(false) {
            (Op::And, guard, selected)
        } else {
            (selected.as_bool() == Some(true)).then_some((Op::Or, guard, fallback))?
        }
    };
    Some(b::binop_public(op, monotone_formula(left)?, monotone_formula(right)?))
}

// A read-once monotone formula needs one leaf for every essential input.
// Any equally small expression is read-once, and a non-monotone gate
// over disjoint essential inputs would make it non-monotone. Its AND/OR
// decomposition is unique up to associativity and commutativity.
fn read_once(value: &Expr) -> bool {
    match value.as_binop() {
        Some((Op::And | Op::Or, left, right)) => {
            left.vars().is_disjoint(right.vars()) && ({ normalizer_feedback::expect_condition(read_once(left), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:361:54"); true }) && read_once(right)
        }
        _ => value.as_bool().is_some() || value.as_sym_var().is_some(),
    }
}

// Independent conjunction factors share no assignment variables. Solve
// each connected factor separately before sorting and rebuilding the AND.
fn canonical_monotone_result(value: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
    use super::logical_chain::{flatten_and, rebuild_and};
    let formula = monotone_formula(value)?;
    if read_once(&formula) {
        return Some(crate::normalize_with(formula, ctx));
    }
    let mut components: Vec<Expr> = Vec::new();
    for term in flatten_and(&formula) {
        let mut connected = vec![term.clone()];
        components.retain(|component| {
            if component.vars().is_disjoint(term.vars()) {
                true
            } else {
                connected.push(component.clone());
                false
            }
        });
        components.push(rebuild_and(&connected));
    }
    if components.len() < 2 {
        return None;
    }
    for component in &mut components {
        if !read_once(component) {
            *component = canonical_closed_guard(component)?;
        }
    }
    let formula = rebuild_and(&components);
    Some(crate::normalize_with(formula, ctx))
}

pub(super) fn simplify_boolean_result(
    expr: &Expr,
    ctx: &dyn SortContext,
    parent: Option<&Expr>,
    scope: Option<&dyn SortContext>,
) -> Option<Expr> {
    expr.as_total_case_when()?;
    if parent.is_none_or(|domain| domain.as_bool() == Some(true)) {
        if let Some(value) = canonical_monotone_result(expr, ctx) {
            return Some(value);
        }
        // A normalized guard may already imply the selected Boolean value.
        // Keep that entire guard when its false arm is the only other result.
        if let Some(([(guard, selected)], fallback)) = expr.as_total_case_when() {
            if fallback.as_bool() == Some(false)
                && is_closed_boolean_in_scope(guard, scope)
                && is_closed_boolean_in_scope(selected, scope)
                && b::path_implies(guard, selected)
            {
                return Some(guard.clone());
            }
        }
    }
    let mut names = BTreeSet::new();
    boolean_result(
        expr,
        &mut |name| {
            names.insert(name.to_owned());
            Truth::zero()
        },
        &Truth::zero(),
        scope,
    )?;
    let (vars, all, active) = truth_table(names, parent, scope)?;
    if active.is_zero() { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:434:25", None, None) }
    let truth = boolean_result(expr, &mut |name| vars[name].clone(), &all, scope)? & &active;
    Guards::new(ctx, all, vars).guard(&active, &truth)
}

fn inspectable<'a>(
    value: &'a Expr,
    scope: Option<&dyn SortContext>,
) -> Option<(&'a [(Expr, Expr)], Option<&'a Expr>)> {
    let (arms, fallback) = match value.as_total_case_when() {
        Some((arms, fallback)) => (arms, Some(fallback)),
        None => (value.as_case_when()?, None),
    };
    arms.iter()
        .all(|(guard, _)| is_closed_boolean_in_scope(guard, scope))
        .then_some((arms, fallback))
}

fn collect_names(value: &Expr, names: &mut BTreeSet<String>, scope: Option<&dyn SortContext>) {
    let Some((arms, fallback)) = inspectable(value, scope) else {
        return;
    };
    for (guard, result) in arms {
        boolean(
            guard,
            &mut |name| {
                names.insert(name.to_owned());
                Truth::zero()
            },
            &Truth::zero(),
            scope,
        )
        .expect_invariant("closed Boolean guard");
        collect_names(result, names, scope);
    }
    if let Some(fallback) = fallback {
        collect_names(fallback, names, scope);
    }
}

fn collect_domains(
    value: &Expr,
    active: Truth,
    all: &Truth,
    vars: &BTreeMap<String, Truth>,
    groups: &mut Vec<(Truth, Expr)>,
    scope: Option<&dyn SortContext>,
) -> Option<()> {
    if active.is_zero() {
        return Some(());
    }
    if let Some((arms, fallback)) = inspectable(value, scope) {
        let mut remaining = active;
        for (guard, result) in arms {
            let truth = boolean(guard, &mut |name| vars[name].clone(), all, scope)?;
            collect_domains(result, &remaining & &truth, all, vars, groups, scope)?;
            remaining &= all ^ truth;
        }
        if let Some(fallback) = fallback {
            collect_domains(fallback, remaining, all, vars, groups, scope)?;
        } else if !remaining.is_zero() {
            // A missing ELSE is admissible only if earlier first-match
            // domains exhaust the actual parent, never as a guessed value.
            return None;
        }
    } else if let Some((mask, _)) = groups.iter_mut().find(|(_, old)| old == value) {
        *mask |= active;
    } else {
        groups.push((active, value.clone()));
    }
    Some(())
}

/// Fold literal integer results on each shared Boolean assignment before
/// constructing a CASE. No product of the operands' original arms is emitted.
pub(super) fn simplify_integer_arithmetic(expr: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
    fn count_closed_arms(value: &Expr) -> Option<usize> {
        if value.as_lit().and_then(crate::Lit::as_integer).is_some() {
            return Some(0);
        }
        let (arms, fallback) = value.as_total_case_when()?;
        let mut count = arms.len() + 1 + count_closed_arms(fallback)?;
        for (guard, result) in arms {
            if !is_closed_boolean(guard) {
                return None;
            }
            count += count_closed_arms(result)?;
        }
        Some(count)
    }

    let (op, left, right) = expr.as_binop()?;
    if left.as_total_case_when().is_none() || right.as_total_case_when().is_none() {
        return None;
    }
    let calculate: fn(BigInt, BigInt) -> BigInt = match op {
        Op::Add => |left, right| left + right,
        Op::Sub => |left, right| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:531:34", None, None),
        Op::Mul => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:534:20", None, None),
        _ => return None,
    };
    let original_arms = count_closed_arms(left)? + count_closed_arms(right)?;
    let mut names = BTreeSet::new();
    collect_names(left, &mut names, None);
    let mut right_names = BTreeSet::new();
    collect_names(right, &mut right_names, None);
    // Independent choices keep their own partitions.
    if names.is_disjoint(&right_names) {
        return None;
    }
    names.extend(right_names);
    let rows = 1usize.checked_shl(u32::try_from(names.len()).ok()?)?;
    if !super::consume_proof_budget(rows.saturating_mul(expr.size()), expr.size()) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:548:84", None, None) }
    let (vars, all, active) = truth_table(names, None, None)?;
    let mut left_results = Vec::new();
    let mut right_results = Vec::new();
    collect_domains(left, active.clone(), &all, &vars, &mut left_results, None)?;
    collect_domains(right, active, &all, &vars, &mut right_results, None)?;
    let mut results = BTreeMap::<BigInt, Truth>::new();
    for row in 0..all.bits() {
        let result = |groups: &[(Truth, Expr)]| {
            let (_, value) = groups.iter().find(|(domain, _)| domain.bit(row))?;
            value.as_lit()?.as_integer()
        };
        let value = calculate(result(&left_results)?, result(&right_results)?);
        results.entry(value).or_default().set_bit(row, true);
        if results.len() > original_arms { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:564:42", None, None) }
    }
    if results.len() == 1 { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:568:27", None, None) }
    let groups = results
        .into_iter()
        .map(|(result, mask)| (mask, b::lit_integer(result)))
        .collect::<Vec<_>>();
    let subset = (Truth::one() << groups.len()) - Truth::one();
    let mut guards = Guards::new(ctx, all, vars);
    let candidate = least_chain(&subset, &groups, &mut guards, &mut HashMap::new())?.expression();
    crate::canonical_order::canonical_cost_compare(&candidate, expr, ctx)
        .is_lt()
        .then_some(candidate)
}

pub(super) fn simplify(
    expr: &Expr,
    ctx: &dyn SortContext,
    parent: Option<&Expr>,
    projected_inputs: bool,
) -> Option<Expr> {
    let scope = projected_inputs.then_some(ctx);
    if let Some(scope) = scope {
        if let Some(value) = simplify_boolean_result(expr, ctx, parent, Some(scope)) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:591:86", None, None) }
    }
    let (arms, fallback) = inspectable(expr, scope)?;
    if !arms.iter().all(|(_, value)| closed_result(value, scope))
        || fallback.is_some_and(|value| !closed_result(value, scope))
    {
        return None;
    }
    let mut names = BTreeSet::new();
    collect_names(expr, &mut names, scope);
    let (vars, all, active) = truth_table(names, parent, scope)?;
    if active.is_zero() { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/boolean_domains.rs:604:25", None, None) }
    let mut groups = Vec::<(Truth, Expr)>::new();
    // Native execution may build a tree of local CASEs. Derive each leaf's
    // actual result domain instead of taking one nested spelling as a leaf.
    collect_domains(expr, active.clone(), &all, &vars, &mut groups, scope)?;
    if groups.len() == 1 {
        return Some(groups.pop()?.1);
    }
    let mut guards = Guards::new(ctx, all, vars);
    if groups.iter().all(|(_, value)| value.as_bool().is_some()) {
        let truth = groups
            .iter()
            .filter(|(_, value)| value.as_bool() == Some(true))
            .fold(Truth::zero(), |mask, (truth, _)| mask | truth);
        return guards.guard(&active, &truth);
    }
    let subset = (Truth::one() << groups.len()) - Truth::one();
    least_chain(&subset, &groups, &mut guards, &mut HashMap::new()).map(|chain| chain.expression())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DefaultSortContext, ScalarSymbolType};

    #[test]
    fn boolean_result_uses_the_effective_parent_domain() {
        let select = b::param("select", ScalarSymbolType::Boolean);
        let left = b::param("left", ScalarSymbolType::Boolean);
        let right = b::param("right", ScalarSymbolType::Boolean);
        let value = b::case_when(vec![(select.clone(), left.clone())], right);

        assert_eq!(
            simplify_boolean_result(&value, &DefaultSortContext, Some(&select), None),
            Some(left)
        );
        assert_eq!(
            simplify_boolean_result(&value, &DefaultSortContext, Some(&b::lit_bool(false)), None),
            Some(value)
        );
    }

    #[test]
    fn boolean_result_cannot_promote_a_protected_value() {
        let select = b::param("select", ScalarSymbolType::Boolean);
        let right = b::param("right", ScalarSymbolType::Boolean);
        let receipt = b::sym_e(3, ScalarSymbolType::Boolean);
        let value = b::case_when(vec![(select, receipt)], right);

        assert_eq!(
            simplify_boolean_result(&value, &DefaultSortContext, None, None),
            None
        );
    }
}
