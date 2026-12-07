//! A local, nonescaping text map. Presence and nullable payload are distinct.
use super::*;

#[derive(Clone, PartialEq)]
struct Entry {
    key: Expr,
    present: Expr,
    payload: Expr,
}

#[derive(Clone, PartialEq)]
pub(super) struct LocalTextMap {
    reference_present: Expr,
    writes: Vec<Entry>,
}

impl Default for LocalTextMap {
    fn default() -> Self {
        Self {
            reference_present: b::lit_bool(true),
            writes: Vec::new(),
        }
    }
}

impl LocalTextMap {
    pub(super) fn null() -> Self {
        Self {
            reference_present: b::lit_bool(false),
            writes: Vec::new(),
        }
    }

    pub(super) fn reference_present(&self) -> Expr {
        self.reference_present.clone()
    }

    pub(super) fn put_expr(&mut self, key: Expr, present: Expr, payload: Expr) {
        self.writes.push(Entry {
            key,
            present,
            payload,
        });
    }

    pub(super) fn get_or_expr(&self, key: &Expr, fallback: Expr) -> Expr {
        self.writes.iter().fold(fallback, |previous, entry| {
            let same_key = b::eq(entry.key.clone(), key.clone());
            branch(
                b::and(entry.present.clone(), same_key),
                entry.payload.clone(),
                previous,
            )
        })
    }

    pub(super) fn join(mut self, condition: Expr, other: Self) -> Self {
        let common = self
            .writes
            .iter()
            .zip(&other.writes)
            .take_while(|(yes, no)| yes == no)
            .count();
        for entry in &mut self.writes[common..] {
            entry.present = math::normalize(b::and(condition.clone(), entry.present.clone()));
        }
        self.reference_present = branch(
            condition.clone(),
            self.reference_present,
            other.reference_present,
        );
        let inverse = b::not(condition);
        self.writes
            .extend(other.writes.into_iter().skip(common).map(|mut entry| {
                entry.present = math::normalize(b::and(inverse.clone(), entry.present));
                entry
            }));
        self
    }
}

fn branch(guard: Expr, yes: Expr, no: Expr) -> Expr {
    math::normalize(b::case_when(vec![(guard, yes)], no))
}
