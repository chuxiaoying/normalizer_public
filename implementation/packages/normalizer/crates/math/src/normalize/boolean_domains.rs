//! CF-11 for complete CASE over closed, already acquired Boolean parameters.
//! Enumerate guards by cost on the actual remaining truth set, and use the
//! same structural key for guards and complete result trees.
use crate::{builder as b, BinOpKind as Op, Expr, SortContext, SymVarOrigin, UnaryOpKind};
use num_bigint::BigUint;
use num_traits::{One, Zero};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod atlas;
pub(super) mod completed;
mod decomposition;
mod partition;
mod read_once;
mod target;

type Truth = BigUint;

fn variable_masks<K: Ord>(names: impl IntoIterator<Item = K>, rows: usize) -> BTreeMap<K, Truth> {
    names
        .into_iter()
        .enumerate()
        .map(|(bit, name)| {
            let mut mask = Truth::zero();
            for row in (0..rows).filter(|row| row & (1usize << bit) != 0) {
                mask.set_bit(row as u64, true);
            }
            (name, mask)
        })
        .collect()
}

fn is_input(name: &str) -> bool {
    !name.starts_with('$') && !name.contains(['.', '[', ']'])
}

fn boolean(expr: &Expr, param: &mut impl FnMut(&str) -> Truth, all: &Truth) -> Option<Truth> {
    if let Some(value) = expr.as_bool() {
        return Some(if value { all.clone() } else { Truth::zero() });
    }
    if let Some(SymVarOrigin::Parameter {
        name,
        primitive_type,
    }) = expr.as_sym_var()
    {
        return (primitive_type == "boolean" && is_input(name)).then(|| param(name));
    }
    if let Some((UnaryOpKind::Not, operand)) = expr.as_unary_op() {
        return Some(all ^ boolean(operand, param, all)?);
    }
    let (op, left, right) = expr.as_binop()?;
    let (left, right) = (boolean(left, param, all)?, boolean(right, param, all)?);
    match op {
        Op::Eq => Some(all ^ (left ^ right)),
        Op::Ne => Some(left ^ right),
        Op::And => Some(left & right),
        Op::Or => Some(left | right),
        _ => None,
    }
}

pub(super) fn is_closed_boolean(expr: &Expr) -> bool {
    boolean(expr, &mut |_| Truth::zero(), &Truth::zero()).is_some()
}

// A truth set is a cube exactly when fixing its constant coordinates
// reproduces the entire set. Its complement is then a single disjunction.
fn cube(set: &Truth, all: &Truth, vars: &BTreeMap<&str, Truth>, complement: bool) -> Option<Expr> {
    let mut covered = all.clone();
    let mut terms = Vec::new();
    for (&name, mask) in vars {
        let ones = set & mask;
        let positive = if &ones == set {
            true
        } else if ones.is_zero() {
            false
        } else {
            continue;
        };
        let var = b::param(name, crate::ScalarSymbolType::Boolean);
        covered &= if positive { mask.clone() } else { all ^ mask };
        terms.push(if positive != complement {
            var
        } else {
            b::not(var)
        });
    }
    if covered != *set {
        return None;
    }
    Some(if complement {
        super::logical_chain::rebuild_or(&terms)
    } else {
        super::logical_chain::rebuild_and(&terms)
    })
}

/// Verify every reduction on the truth set of the complete, acquired
/// predicate. Partial reads and arithmetic comparisons have separate proofs.
pub(super) fn simplify_predicate(expr: &Expr, ctx: &dyn SortContext) -> Option<Expr> {
    let op = expr.as_binop().map(|(op, _, _)| op);
    if (!matches!(op, Some(Op::And | Op::Or | Op::Eq | Op::Ne)) && expr.as_not().is_none())
        || !is_closed_boolean(expr)
    {
        return None;
    }
    let names = expr.vars();
    let rows = 1usize.checked_shl(names.len().try_into().ok()?)?;
    // Charge input masks and one truth-table evaluation before allocating either.
    let nodes = expr.size();
    let work = rows
        .saturating_mul(names.len())
        .saturating_add(nodes.saturating_mul(rows.div_ceil(64)));
    if !super::consume_proof_budget(work, expr.size()) {
        return None;
    }
    let all = (Truth::one() << rows) - Truth::one();
    let vars = variable_masks(names.iter().map(String::as_str), rows);
    let eval = |e: &Expr| boolean(e, &mut |name| vars[name].clone(), &all);
    let desired = eval(expr)?;
    if desired.is_zero() || desired == all {
        return Some(b::lit_bool(desired == all));
    }
    let mut best = expr.clone();
    for candidate in [
        cube(&desired, &all, &vars, false),
        cube(&(&all ^ &desired), &all, &vars, true),
    ]
    .into_iter()
    .flatten()
    {
        if crate::canonical_order::canonical_cost_compare(&candidate, &best, ctx).is_lt() {
            best = candidate;
        }
    }
    // A formula depending on n independent inputs needs at least n - 1
    // binary gates to connect them. Variables with both cofactors equal
    // cannot improve a shortest formula and need no place in the search.
    let mut leaves = BTreeMap::from([
        (Truth::zero(), b::lit_bool(false)),
        (all.clone(), b::lit_bool(true)),
    ]);
    let mut essential = 0usize;
    for (bit, (&name, mask)) in vars.iter().enumerate() {
        if !((&desired ^ (&desired >> (1usize << bit))) & (&all ^ mask)).is_zero() {
            leaves.insert(
                mask.clone(),
                b::param(name, crate::ScalarSymbolType::Boolean),
            );
            essential += 1;
        }
    }
    let initial_cost = guard_operations(&best);
    let mut operations = initial_cost;
    if operations > essential.saturating_sub(1) {
        if let Some(candidate) = decomposition::factor(&desired, &vars, ctx) {
            if crate::canonical_order::canonical_cost_compare(&candidate, &best, ctx).is_lt() {
                best = candidate;
                operations = guard_operations(&best);
            }
        }
    }
    if initial_cost > essential.saturating_sub(1) {
        let mut search = Guards::new(ctx, all.clone(), leaves, Vec::new());
        // Keep the established representative of an equal-cost function when
        // a complete search layer fits, even if factoring found it first.
        let ceiling = operations + usize::from(operations < initial_cost);
        while search.layers.len() < ceiling {
            if search.expand(false).is_none() {
                // An exhaustive cost layer did not fit. The finite-space atlas
                // uses permutation symmetry and can have a lower search cost.
                if operations > essential.saturating_sub(1) {
                    if let Some(candidate) = atlas::shorter(&desired, &vars, operations) {
                        best = candidate;
                    }
                }
                break;
            }
            if let Some(found) = search.known.get(&desired) {
                best = found.clone();
                break;
            }
        }
    }
    if best != *expr {
        return Some(best);
    }
    if !matches!(op, Some(Op::And | Op::Or)) {
        return None;
    }
    if !super::consume_proof_budget(
        nodes.saturating_pow(2).saturating_mul(rows.div_ceil(64)),
        nodes,
    ) {
        return None;
    }
    fn visit(e: &Expr, offer: &mut dyn FnMut(Expr)) {
        if let Some((op @ (Op::And | Op::Or), l, r)) = e.as_binop() {
            offer(l.clone());
            offer(r.clone());
            visit(l, &mut |v| offer(b::binop_public(op, v, r.clone())));
            visit(r, &mut |v| offer(b::binop_public(op, l.clone(), v)));
        }
    }
    visit(expr, &mut |candidate| {
        if eval(&candidate).as_ref() == Some(&desired)
            && crate::canonical_order_compare(&candidate, &best, ctx).is_lt()
        {
            best = candidate;
        }
    });
    (best != *expr).then_some(best)
}

fn guard_operations(value: &Expr) -> usize {
    let mut n = 0;
    value.walk_pruned(&mut |part| {
        n += usize::from(part.as_binop().is_some() || part.as_not().is_some());
        true
    });
    n
}

fn closed_result(value: &Expr) -> bool {
    if let Some((arms, fallback)) = value.as_total_case_when() {
        // CF-11 owns a full Boolean partition, not only its outer arm.
        // A nested numeric or protected guard has its own domain proof.
        // Do not return an unchanged outer CASE and thereby block it.
        return arms
            .iter()
            .all(|(guard, arm)| is_closed_boolean(guard) && closed_result(arm))
            && closed_result(fallback);
    }
    if super::boolean_casewhen::total_value(value) {
        return true;
    }
    if let Some(values) = value.as_array_lit() {
        return values.iter().all(closed_result);
    }
    if let Some(entries) = crate::domains::composite::ordered_text_map_entries(value) {
        return entries.iter().all(closed_result);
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
    layers: Vec<Vec<(Truth, Expr)>>,
    restricted: HashMap<(Truth, Truth), Expr>,
    axes: Vec<Truth>,
    disjoint_cache: HashMap<(usize, Truth), [Option<Expr>; 2]>,
    bounded_cache: HashMap<(Truth, Truth, usize), Option<Expr>>,
}

impl<'a> Guards<'a> {
    fn new(
        sort: &'a dyn SortContext,
        all: Truth,
        known: BTreeMap<Truth, Expr>,
        axes: Vec<Truth>,
    ) -> Self {
        let layers = vec![known
            .iter()
            .map(|(truth, expr)| (truth.clone(), expr.clone()))
            .collect()];
        Self {
            sort,
            axes,
            disjoint_cache: HashMap::new(),
            bounded_cache: HashMap::new(),
            all,
            known,
            layers,
            restricted: HashMap::new(),
        }
    }

    fn guard(&mut self, active: &Truth, desired: &Truth) -> Option<Expr> {
        if let Some(guard) = self.restricted.get(&(active.clone(), desired.clone())) {
            return Some(guard.clone());
        }
        let result = self.targeted(active, desired)?;
        self.restricted
            .insert((active.clone(), desired.clone()), result.clone());
        Some(result)
    }

    fn expand(&mut self, canonical_guard: bool) -> Option<()> {
        let cost = self.layers.len();
        let mut added = BTreeMap::<Truth, Expr>::new();
        // Scalar simplification only needs a strictly cheaper representative.
        // CASE also ranks equal-cost representatives by its canonical key.
        if !canonical_guard {
            let pairs = (0..=(cost - 1) / 2).fold(0usize, |sum, i| {
                sum.saturating_add(
                    self.layers[i]
                        .len()
                        .saturating_mul(self.layers[cost - 1 - i].len()),
                )
            });
            let work = pairs
                .saturating_mul(4)
                .saturating_add(self.layers[cost - 1].len())
                .saturating_mul((self.all.bits() as usize).div_ceil(64));
            if !super::consume_proof_budget(work, self.known.len()) {
                return None;
            }
        }
        let mut propose = |truth: Truth, build: &dyn Fn() -> Expr| -> Option<()> {
            if !canonical_guard {
                if !self.known.contains_key(&truth) {
                    added.entry(truth).or_insert_with(build);
                }
                return Some(());
            }
            let expr = build();
            if !super::require_candidate_budget(1 + (truth.bits() / 64) as usize, expr.size()) {
                return None;
            }
            if self.known.contains_key(&truth) {
                return Some(());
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
            propose(&self.all ^ truth, &|| b::not(expr.clone()))?;
        }
        for left_cost in 0..=(cost - 1) / 2 {
            let right_cost = cost - 1 - left_cost;
            for (a, left) in &self.layers[left_cost] {
                for (z, right) in &self.layers[right_cost] {
                    let (left, right) = if canonical_guard
                        && crate::canonical_order_compare(left, right, self.sort).is_gt()
                    {
                        (right, left)
                    } else {
                        (left, right)
                    };
                    propose(a & z, &|| b::and(left.clone(), right.clone()))?;
                    propose(a | z, &|| b::or(left.clone(), right.clone()))?;
                    propose(a ^ z, &|| b::ne(left.clone(), right.clone()))?;
                    propose(&self.all ^ (a ^ z), &|| b::eq(left.clone(), right.clone()))?;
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
    arms: Vec<(Expr, Expr)>,
    fallback: Expr,
}

impl Chain {
    fn expression(&self) -> Expr {
        if self.arms.is_empty() {
            return self.fallback.clone();
        }
        b::case_when(self.arms.clone(), self.fallback.clone())
    }
}

/// Each subset has one remaining domain. Extending its least suffix by a
/// fixed guard preserves both the additive cost order and the slot order.
/// This visits every eligible first arm without materializing permutations.
fn least_chain(
    subset: &Truth,
    groups: &[(Truth, Expr)],
    guards: &mut Guards<'_>,
    memo: &mut HashMap<Truth, Chain>,
) -> Option<Chain> {
    if subset.count_ones() == 1 {
        return Some(Chain {
            arms: vec![],
            fallback: groups[subset.trailing_zeros()? as usize].1.clone(),
        });
    }
    if let Some(old) = memo.get(subset) {
        return Some(old.clone());
    }
    let remaining = groups
        .iter()
        .enumerate()
        .filter(|(index, _)| subset.bit(*index as u64))
        .fold(Truth::zero(), |mask, (_, (truth, _))| mask | truth);
    // Both possible defaults have identical value and arm costs. Search the
    // two polarities at the same guard cost before paying for a longer one.
    if subset.count_ones() == 2 {
        let pair: Vec<_> = groups
            .iter()
            .enumerate()
            .filter(|(i, _)| subset.bit(*i as u64))
            .map(|(_, g)| g)
            .collect();
        let start = guards.lower_bound(&remaining, &pair[0].0);
        for cost in start.. {
            let mut chosen: Option<Chain> = None;
            for i in 0..2 {
                let Some(guard) = guards.guard_with_limit(&remaining, &pair[i].0, cost)? else {
                    continue;
                };
                let chain = Chain {
                    arms: vec![(guard, pair[i].1.clone())],
                    fallback: pair[1 - i].1.clone(),
                };
                if chosen.as_ref().is_none_or(|old| {
                    crate::canonical_order_compare(
                        &chain.expression(),
                        &old.expression(),
                        guards.sort,
                    )
                    .is_lt()
                }) {
                    chosen = Some(chain);
                }
            }
            if let Some(best) = chosen {
                memo.insert(subset.clone(), best.clone());
                return Some(best);
            }
        }
    }
    let mut best: Option<(Expr, Chain, usize)> = None;
    let mut options: Vec<_> = groups
        .iter()
        .enumerate()
        .filter(|(i, _)| subset.bit(*i as u64))
        .map(|(i, (t, v))| (guards.lower_bound(&remaining, t), i, t, v))
        .collect();
    options.sort_by_key(|(lower, index, ..)| (*lower, *index));
    for (lower, index, truth, value) in options {
        if !super::require_candidate_budget(1, groups.len()) {
            return None;
        }
        let mut rest = subset.clone();
        rest.set_bit(index as u64, false);
        let mut chain = least_chain(&rest, groups, guards, memo)?;
        let tail_cost: usize = chain.arms.iter().map(|(g, _)| guard_operations(g)).sum();
        let guard = if let Some((_, incumbent, limit)) = &best {
            if lower.saturating_add(tail_cost) > *limit {
                continue;
            }
            // At equal whole-chain cost CF-02 compares the first WHEN key
            // before its value or its suffix. A more expensive first WHEN
            // can only win by strictly improving total cost.
            let mut cap = limit - tail_cost;
            if cap > guard_operations(&incumbent.arms[0].0) {
                cap -= 1;
            }
            let Some(guard) = guards.guard_with_limit(&remaining, truth, cap)? else {
                continue;
            };
            guard
        } else {
            guards.guard(&remaining, truth)?
        };
        let total = tail_cost + guard_operations(&guard);
        chain.arms.insert(0, (guard, value.clone()));
        let expression = chain.expression();
        if best.as_ref().is_none_or(|(old, _, _)| {
            crate::canonical_order_compare(&expression, old, guards.sort).is_lt()
        }) {
            best = Some((expression, chain, total));
        }
    }
    let (_, best, _) = best?;
    memo.insert(subset.clone(), best.clone());
    Some(best)
}

pub(super) fn simplify(expr: &Expr, ctx: &dyn SortContext, parent: Option<&Expr>) -> Option<Expr> {
    fn inspectable(value: &Expr) -> Option<(&[(Expr, Expr)], Option<&Expr>)> {
        let (arms, fallback) = match value.as_total_case_when() {
            Some((arms, fallback)) => (arms, Some(fallback)),
            None => (value.as_case_when()?, None),
        };
        arms.iter()
            .all(|(guard, _)| is_closed_boolean(guard))
            .then_some((arms, fallback))
    }
    let (arms, fallback) = inspectable(expr)?;
    if !arms.iter().all(|(_, value)| closed_result(value))
        || fallback.is_some_and(|value| !closed_result(value))
    {
        return None;
    }
    fn collect_names(value: &Expr, names: &mut BTreeSet<String>) {
        let Some((arms, fallback)) = inspectable(value) else {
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
            )
            .expect("closed Boolean guard");
            collect_names(result, names);
        }
        if let Some(fallback) = fallback {
            collect_names(fallback, names);
        }
    }
    inspectable(expr)?;
    let mut names = BTreeSet::new();
    collect_names(expr, &mut names);
    if let Some(parent) = parent {
        boolean(
            parent,
            &mut |name| {
                names.insert(name.to_owned());
                Truth::zero()
            },
            &Truth::zero(),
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
    let vars = variable_masks(names, count);
    let active = parent.map_or_else(
        || Some(all.clone()),
        |parent| boolean(parent, &mut |name| vars[name].clone(), &all),
    )?;
    if active.is_zero() {
        // The caller's path is unreachable. Do not publish false as a
        // replacement value for the unreachable expression.
        return Some(expr.clone());
    }
    let mut groups = Vec::<(Truth, Expr)>::new();
    fn collect_domains(
        value: &Expr,
        active: Truth,
        all: &Truth,
        vars: &BTreeMap<String, Truth>,
        groups: &mut Vec<(Truth, Expr)>,
    ) -> Option<()> {
        if active.is_zero() {
            return Some(());
        }
        if let Some((arms, fallback)) = inspectable(value) {
            let mut remaining = active;
            for (guard, result) in arms {
                let truth = boolean(guard, &mut |name| vars[name].clone(), all)?;
                collect_domains(result, &remaining & &truth, all, vars, groups)?;
                remaining &= all ^ truth;
            }
            if let Some(fallback) = fallback {
                collect_domains(fallback, remaining, all, vars, groups)?;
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
    // Native execution may build a tree of local CASEs. Derive each leaf's
    // actual result domain instead of taking one nested spelling as a leaf.
    collect_domains(expr, active.clone(), &all, &vars, &mut groups)?;
    if groups.len() == 1 {
        return Some(groups.pop()?.1);
    }
    let mut known = BTreeMap::from([
        (Truth::zero(), b::lit_bool(false)),
        (all.clone(), b::lit_bool(true)),
    ]);
    let axes = vars.values().cloned().collect();
    known.extend(
        vars.into_iter()
            .map(|(name, truth)| (truth, b::param(name, crate::ScalarSymbolType::Boolean))),
    );
    let mut guards = Guards::new(ctx, all, known, axes);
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
