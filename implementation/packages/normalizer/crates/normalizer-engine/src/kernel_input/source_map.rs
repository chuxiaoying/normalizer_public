//! Nonescaping native text maps: local slots hold guarded reference identities.
use super::*;

#[derive(Clone)]
struct Write {
    key: Expr,
    guard: Expr,
    payload: Expr,
}

/// A null receiver has no allocation identity. Different paths can select
/// different allocations, but two locals on one path may name the same one.
#[derive(Clone, Default, PartialEq)]
pub(super) struct LocalTextMap(BTreeMap<usize, Expr>);

impl LocalTextMap {
    pub(super) fn reference_present(&self) -> Expr {
        math::normalize(self.0.values().cloned().fold(b::lit_bool(false), b::or))
    }

    pub(super) fn receivers(&self) -> impl Iterator<Item = (usize, &Expr)> {
        self.0.iter().map(|(id, guard)| (*id, guard))
    }

    pub(super) fn join(self, condition: Expr, other: Self) -> Self {
        let mut selected = BTreeMap::new();
        let inverse = b::not(condition.clone());
        for (path, reference) in [(condition, self), (inverse, other)] {
            for (id, domain) in reference.0 {
                let active = b::and(path.clone(), domain);
                let prior = selected.remove(&id).unwrap_or_else(|| b::lit_bool(false));
                selected.insert(id, math::normalize(b::or(prior, active)));
            }
        }
        selected.retain(|_, guard| guard.as_bool() != Some(false));
        Self(selected)
    }
}

/// Each write is guarded by both the source control path and the receiver
/// selection. Locals can diverge without losing a shared earlier allocation.
#[derive(Default)]
pub(super) struct TextMaps(Vec<Vec<Write>>);

impl TextMaps {
    pub(super) fn allocate(&mut self) -> LocalTextMap {
        let id = self.0.len();
        self.0.push(Vec::new());
        LocalTextMap(BTreeMap::from([(id, b::lit_bool(true))]))
    }

    pub(super) fn get_or(&self, id: usize, key: &Expr, fallback: Expr) -> Expr {
        self.0[id].iter().fold(fallback, |previous, write| {
            let same_key = b::eq(write.key.clone(), key.clone());
            select(
                b::and(write.guard.clone(), same_key),
                write.payload.clone(),
                previous,
            )
        })
    }

    pub(super) fn put(&mut self, id: usize, key: Expr, guard: Expr, payload: Expr) {
        self.0[id].push(Write {
            key,
            guard,
            payload,
        });
    }
}

pub(super) fn select(guard: Expr, yes: Expr, no: Expr) -> Expr {
    math::normalize(b::case_when(vec![(guard, yes)], no))
}
