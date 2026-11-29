//! Disjoint functional decomposition. Two inputs may share one wire exactly
//! when their four assignments induce at most two distinct remaining functions.
use super::atlas::InputForms;
use super::partition::{offsets, split_gate};
use super::{b, Expr, Op, SortContext, Truth};
use crate::ScalarSymbolType;
use std::collections::{BTreeMap, BTreeSet};

type Polarities = [Expr; 2]; // the function and its complement

fn pair_forms(
    mask: u8,
    left: &Polarities,
    right: &Polarities,
    ctx: &dyn SortContext,
) -> Option<Polarities> {
    let mut best: [Option<Expr>; 2] = [None, None];
    for (i, x) in left.iter().enumerate() {
        for (j, y) in right.iter().enumerate() {
            let l = if i == 0 { 0b1010 } else { 0b0101 };
            let r = if j == 0 { 0b1100 } else { 0b0011 };
            for (op, table) in [
                (Op::And, l & r),
                (Op::Or, l | r),
                (Op::Ne, l ^ r),
                (Op::Eq, 15 ^ (l ^ r)),
            ] {
                if table != mask && table != (15 ^ mask) {
                    continue;
                }
                let value = b::binop_public(op, x.clone(), y.clone());
                let polarity = usize::from(table != mask);
                for (slot, candidate) in [(polarity, value.clone()), (1 - polarity, b::not(value))]
                {
                    if best[slot].as_ref().is_none_or(|old| {
                        crate::canonical_order_compare(&candidate, old, ctx).is_lt()
                    }) {
                        best[slot] = Some(candidate);
                    }
                }
            }
        }
    }
    let [yes, no] = best;
    Some([yes?, no?])
}

fn insert_bit(low: usize, bit: usize, value: usize) -> usize {
    let pivot = 1usize << bit;
    (low & (pivot - 1)) | ((low & !(pivot - 1)) << 1) | value * pivot
}

pub(super) fn factor(
    desired: &Truth,
    vars: &BTreeMap<&str, Truth>,
    ctx: &dyn SortContext,
) -> Option<Expr> {
    let mut wires: Vec<Polarities> = vars
        .keys()
        .map(|n| {
            let x = b::param(*n, ScalarSymbolType::Boolean);
            [x.clone(), b::not(x)]
        })
        .collect();
    let rows = 1usize.checked_shl(wires.len().try_into().ok()?)?;
    let mut table: Vec<_> = (0..rows).map(|i| desired.bit(i as u64)).collect();
    for i in (0..wires.len()).rev() {
        let bit = 1 << i;
        if (0..table.len())
            .filter(|r| r & bit == 0)
            .all(|r| table[r] == table[r | bit])
        {
            table = (0..table.len() / 2)
                .map(|r| table[insert_bit(r, i, 0)])
                .collect();
            wires.remove(i);
        }
    }
    'merge: while wires.len() > 1 {
        for j in 1..wires.len() {
            for i in 0..j {
                if !super::super::consume_proof_budget(table.len().div_ceil(64), wires.len()) {
                    return None;
                }
                let mut first = None;
                let mut partitions = Vec::with_capacity(table.len() / 4);
                for r in 0..table.len() / 4 {
                    let axis = insert_bit(insert_bit(r, i, 0), j, 0);
                    let pattern = (0..4u8).fold(0u8, |mask, k| {
                        let row = axis | (usize::from(k & 1) << i) | (usize::from(k >> 1) << j);
                        mask | (u8::from(table[row]) << k)
                    });
                    if pattern != 0 && pattern != 15 {
                        let normalized = if pattern & 1 == 0 {
                            pattern
                        } else {
                            15 ^ pattern
                        };
                        if first.is_some_and(|s| s != normalized) {
                            break;
                        }
                        first = Some(normalized);
                    }
                    partitions.push(pattern);
                }
                if partitions.len() != table.len() / 4 {
                    continue;
                }
                let mask = first?;
                let wire = pair_forms(mask, &wires[i], &wires[j], ctx)?;
                let positive = mask.trailing_zeros();
                let mut next = Vec::with_capacity(table.len() / 2);
                next.extend(partitions.iter().map(|p| p & 1 != 0));
                next.extend(partitions.iter().map(|p| p & (1 << positive) != 0));
                table = next;
                wires.remove(j);
                wires.remove(i);
                wires.push(wire);
                continue 'merge;
            }
        }
        if let Some([positive, _]) = disjoint_root(&table, &wires, ctx, &mut InputForms::default())
        {
            return Some(positive);
        }
        return if wires.len() < vars.len() {
            weighted(&table, &wires, ctx)
        } else {
            None
        };
    }
    match wires.pop() {
        None => Some(b::lit_bool(table[0])),
        Some(pair) => Some(pair[usize::from(table[0])].clone()),
    }
}

fn forms(
    table: &[bool],
    wires: &[Polarities],
    ctx: &dyn SortContext,
    spaces: &mut InputForms,
) -> Option<Polarities> {
    if let [pair] = wires {
        return Some(if table[0] {
            [pair[1].clone(), pair[0].clone()]
        } else {
            pair.clone()
        });
    }
    if wires.iter().all(|pair| pair[0].as_sym_var().is_some()) {
        let inputs: Vec<_> = wires.iter().map(|pair| pair[0].clone()).collect();
        if let Some(forms) = spaces.input_forms(table, &inputs) {
            return Some(forms);
        }
    }
    if let Some(forms) = disjoint_root(table, wires, ctx, spaces) {
        return Some(forms);
    }
    let complement: Vec<_> = table.iter().map(|b| !b).collect();
    Some([
        weighted(table, wires, ctx)?,
        weighted(&complement, wires, ctx)?,
    ])
}

fn disjoint_root(
    table: &[bool],
    wires: &[Polarities],
    ctx: &dyn SortContext,
    spaces: &mut InputForms,
) -> Option<Polarities> {
    let all = table.len() - 1;
    // Each unordered partition occurs once; try a single independent input first.
    let by_axes = |axes: usize| {
        wires
            .iter()
            .enumerate()
            .filter(|(i, _)| axes & (1 << i) != 0)
            .map(|(_, v)| v.clone())
            .collect::<Vec<_>>()
    };
    for count in 1..=wires.len() / 2 {
        for axes in 1..all {
            if axes.count_ones() as usize != count || (2 * count == wires.len() && axes & 1 == 0) {
                continue;
            }
            if !super::super::consume_candidate_budget(table.len(), wires.len()) {
                return None;
            }
            let other = all ^ axes;
            if let Some((l, r, gate)) = split_gate(|i| table[i], &offsets(axes), &offsets(other)) {
                let left = forms(&l, &by_axes(axes), ctx, spaces)?;
                let right = forms(&r, &by_axes(other), ctx, spaces)?;
                return pair_forms(gate, &left, &right, ctx);
            }
        }
    }
    None
}

// Once independent subfunctions have been contracted, one occurrence of
// a wire can cost much more than another. Settle residual functions in
// increasing *expanded* cost, including the costs of both wire polarities.
fn weighted(table: &[bool], wires: &[Polarities], ctx: &dyn SortContext) -> Option<Expr> {
    if table.len() > usize::BITS as usize {
        return None;
    }
    let full = usize::MAX >> (usize::BITS as usize - table.len());
    let target = table
        .iter()
        .enumerate()
        .fold(0usize, |t, (i, &b)| t | (usize::from(b) << i));
    let mut offered = BTreeMap::<usize, (usize, Expr)>::new();
    let mut pending = BTreeSet::<(usize, usize)>::new();
    let mut settled = Vec::<(usize, usize, Expr)>::new();
    fn offer(
        offered: &mut BTreeMap<usize, (usize, Expr)>,
        pending: &mut BTreeSet<(usize, usize)>,
        mask: usize,
        cost: usize,
        make: impl FnOnce() -> Expr,
    ) {
        if let Some((old, _)) = offered.get(&mask) {
            if *old <= cost {
                return;
            }
            pending.remove(&(*old, mask));
        }
        offered.insert(mask, (cost, make()));
        pending.insert((cost, mask));
    }
    for (i, pair) in wires.iter().enumerate() {
        let mask = (0..table.len())
            .filter(|r| r & (1 << i) != 0)
            .fold(0, |t, r| t | (1 << r));
        for (i, e) in pair.iter().enumerate() {
            offer(
                &mut offered,
                &mut pending,
                if i == 0 { mask } else { full ^ mask },
                super::guard_operations(e),
                || e.clone(),
            );
        }
    }
    while let Some((cost, mask)) = pending.pop_first() {
        let expr = offered.get(&mask)?.1.clone();
        if mask == target {
            return Some(expr);
        }
        if !super::super::consume_candidate_budget(1 + settled.len() * 4, offered.len()) {
            return None;
        }
        offer(&mut offered, &mut pending, full ^ mask, cost + 1, || {
            b::not(expr.clone())
        });
        for (other, other_cost, value) in &settled {
            for (op, t) in [
                (Op::And, mask & other),
                (Op::Or, mask | other),
                (Op::Ne, mask ^ other),
                (Op::Eq, full ^ (mask ^ other)),
            ] {
                offer(&mut offered, &mut pending, t, cost + other_cost + 1, || {
                    let (l, r) = if crate::canonical_order_compare(&expr, value, ctx).is_gt() {
                        (value, &expr)
                    } else {
                        (&expr, value)
                    };
                    b::binop_public(op, l.clone(), r.clone())
                });
            }
        }
        settled.push((mask, cost, expr));
    }
    None
}
