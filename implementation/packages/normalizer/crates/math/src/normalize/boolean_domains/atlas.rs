//! Minimum gate counts for a finite Boolean space when its complete table
//! fits the candidate budget. Renaming inputs preserves cost: enumerate one
//! representative on one side of each gate, then install its whole orbit.
use super::{b, Expr, Op, Truth};
use num_traits::ToPrimitive;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

#[derive(Clone, Copy)]
enum Gate {
    Constant(bool),
    Input(usize),
    Not(usize),
    Binary(Op, usize, usize),
}
#[derive(Clone, Copy)]
struct Recipe {
    cost: usize,
    gate: Gate,
}
struct Layer {
    orbit: Vec<usize>,
    all: Vec<usize>,
}
struct Atlas {
    recipes: Vec<Option<Recipe>>,
    work: usize,
}

thread_local! {static CACHE:RefCell<HashMap<usize,Rc<Atlas>>>=RefCell::default();}

struct Permutation(Vec<Vec<usize>>);
impl Permutation {
    fn new(order: &[usize], rows: usize) -> Self {
        let positions: Vec<_> = (0..rows)
            .map(|r| {
                order
                    .iter()
                    .enumerate()
                    .fold(0, |v, (i, &j)| v | (((r >> i) & 1) << j))
            })
            .collect();
        Self(
            positions
                .chunks(8)
                .map(|chunk| {
                    (0..1usize << chunk.len())
                        .map(|v| {
                            chunk
                                .iter()
                                .enumerate()
                                .filter(|(i, _)| v & (1 << i) != 0)
                                .fold(0, |out, (_, &target)| out | 1usize << target)
                        })
                        .collect()
                })
                .collect(),
        )
    }
    fn apply(&self, mut table: usize) -> usize {
        let mut result = 0;
        for part in &self.0 {
            result |= part[table & (part.len() - 1)];
            table >>= 8;
        }
        result
    }
}

fn permutations(at: usize, order: &mut [usize], rows: usize, perms: &mut Vec<Permutation>) {
    if at == order.len() {
        perms.push(Permutation::new(order, rows));
        return;
    }
    for i in at..order.len() {
        order.swap(at, i);
        permutations(at + 1, order, rows, perms);
        order.swap(at, i);
    }
}

impl Atlas {
    fn charge(&mut self, n: usize) -> Option<()> {
        if !super::super::consume_candidate_budget(n, self.recipes.len()) {
            return None;
        }
        self.work += n;
        Some(())
    }
    fn install(
        &mut self,
        mask: usize,
        gate: Gate,
        k: usize,
        perms: &[Permutation],
        next: &mut Layer,
    ) -> Option<()> {
        if self.recipes[mask].is_some() {
            return Some(());
        }
        self.charge(perms.len())?;
        next.orbit.push(mask);
        for perm in perms {
            let value = perm.apply(mask);
            if self.recipes[value].is_some() {
                continue;
            }
            let gate = match gate {
                Gate::Not(a) => Gate::Not(perm.apply(a)),
                Gate::Binary(op, a, b) => Gate::Binary(op, perm.apply(a), perm.apply(b)),
                _ => unreachable!("only derived gates have an orbit"),
            };
            self.recipes[value] = Some(Recipe { cost: k, gate });
            next.all.push(value);
        }
        Some(())
    }
    fn build(n: usize, rows: usize, states: usize) -> Option<Self> {
        let all = states - 1;
        let mut tab = Self {
            recipes: vec![None; states],
            work: 0,
        };
        let pcount = (1..=n).product::<usize>();
        tab.charge(
            pcount
                .checked_mul(rows.div_ceil(8))?
                .checked_mul(1 << rows.min(8))?,
        )?;
        let mut symmetries = Vec::new();
        permutations(0, &mut (0..n).collect::<Vec<_>>(), rows, &mut symmetries);
        let mut base = Layer {
            orbit: vec![0, all],
            all: vec![0, all],
        };
        for (mask, boolean) in [(0, false), (all, true)] {
            tab.recipes[mask] = Some(Recipe {
                cost: 0,
                gate: Gate::Constant(boolean),
            });
        }
        for i in 0..n {
            let mask = (0..rows)
                .filter(|r| r & (1 << i) != 0)
                .fold(0, |m, r| m | (1 << r));
            base.all.push(mask);
            if i == 0 {
                base.orbit.push(mask);
            }
            tab.recipes[mask] = Some(Recipe {
                cost: 0,
                gate: Gate::Input(i),
            });
        }
        let mut seen = base.all.len();
        let mut layers = vec![base];
        while seen < states {
            let k = layers.len();
            let mut next = Layer {
                orbit: Vec::new(),
                all: Vec::new(),
            };
            tab.charge(layers[k - 1].orbit.len())?;
            for &a in &layers[k - 1].orbit {
                tab.install(all ^ a, Gate::Not(a), k, &symmetries, &mut next)?;
            }
            for i in 0..=(k - 1) / 2 {
                let (mut left, mut right) = (&layers[i], &layers[k - 1 - i]);
                if left.orbit.len() * right.all.len() > right.orbit.len() * left.all.len() {
                    std::mem::swap(&mut left, &mut right);
                }
                tab.charge(
                    left.orbit
                        .len()
                        .checked_mul(right.all.len())?
                        .checked_mul(4)?,
                )?;
                for &a in &left.orbit {
                    for &z in &right.all {
                        for (op, mask) in [
                            (Op::And, a & z),
                            (Op::Or, a | z),
                            (Op::Ne, a ^ z),
                            (Op::Eq, all ^ (a ^ z)),
                        ] {
                            tab.install(mask, Gate::Binary(op, a, z), k, &symmetries, &mut next)?;
                        }
                    }
                }
            }
            seen += next.all.len();
            layers.push(next);
        }
        Some(tab)
    }
    fn render(&self, mask: usize, vars: &[Expr]) -> Expr {
        match self.recipes[mask].expect("complete atlas").gate {
            Gate::Constant(v) => b::lit_bool(v),
            Gate::Input(i) => vars[i].clone(),
            Gate::Not(a) => b::not(self.render(a, vars)),
            Gate::Binary(op, a, z) => {
                b::binop_public(op, self.render(a, vars), self.render(z, vars))
            }
        }
    }
}

fn obtain(n: usize) -> Option<Rc<Atlas>> {
    let rows = 1usize.checked_shl(n.try_into().ok()?)?;
    // A complete atlas indexes every function. Only materialize spaces
    // whose *count*, including both constants, fits a 32-bit table index.
    let states = u32::checked_shl(1, rows.try_into().ok()?)? as usize;
    if !super::super::consume_candidate_budget(states, states) {
        return None;
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(tab) = cache.get(&n) {
            return super::super::consume_candidate_budget(tab.work, states).then(|| tab.clone());
        }
        let table = Rc::new(Atlas::build(n, rows, states)?);
        cache.insert(n, table.clone());
        Some(table)
    })
}

// Charge the table once within one decomposition, including on a warm cache.
#[derive(Default)]
pub(super) struct InputForms {
    spaces: HashMap<usize, Rc<Atlas>>,
}

impl InputForms {
    pub(super) fn input_forms(&mut self, table: &[bool], inputs: &[Expr]) -> Option<[Expr; 2]> {
        let n = inputs.len();
        let atlas = match self.spaces.entry(n) {
            std::collections::hash_map::Entry::Occupied(slot) => slot.into_mut(),
            std::collections::hash_map::Entry::Vacant(slot) => slot.insert(obtain(n)?),
        };
        let mask = table
            .iter()
            .enumerate()
            .fold(0, |m, (i, &v)| m | (usize::from(v) << i));
        Some([
            atlas.render(mask, inputs),
            atlas.render(mask ^ (atlas.recipes.len() - 1), inputs),
        ])
    }
}

pub(super) fn shorter(
    desired: &Truth,
    vars: &BTreeMap<&str, Truth>,
    ceiling: usize,
) -> Option<Expr> {
    let atlas = obtain(vars.len())?;
    let mask = desired.to_usize()?;
    if atlas.recipes[mask]?.cost >= ceiling {
        return None;
    }
    let inputs = vars
        .keys()
        .map(|name| b::param(*name, crate::ScalarSymbolType::Boolean))
        .collect::<Vec<_>>();
    Some(atlas.render(mask, &inputs))
}
