//! A local, nonescaping text map. Presence and nullable payload are distinct.
use super::*;
use normalizer_ir::local::MapText;

#[derive(Clone, PartialEq)]
struct Entry {
    key: Expr,
    present: Expr,
    payload: Expr,
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct LocalTextMap(Vec<Entry>);

pub(super) fn text_operand(operand: &MapText, env: &Env) -> Result<Expr> {
    match operand {
        MapText::Null => Ok(b::lit_null()),
        MapText::Literal(text) => Ok(b::lit_str(text)),
        MapText::Local(name) => {
            // 局部 Map 操作数经过准入后，只能绑定到文本。
            let Some(Value::Term(Ty::Text, value)) = env.get(name) else {
                normalizer_feedback::unreachable!("local map operand must bind acquired text")
            };
            Ok(value.clone())
        }
    }
}

impl LocalTextMap {
    pub(super) fn put(&mut self, key: String, value: Expr) {
        self.put_expr(b::lit_str(key), b::lit_bool(true), value);
    }

    pub(super) fn put_expr(&mut self, key: Expr, present: Expr, payload: Expr) {
        self.0.push(Entry {
            key,
            present,
            payload,
        });
    }

    pub(super) fn get_or(&self, key: &str, fallback: Expr) -> Expr {
        self.get_or_expr(&b::lit_str(key), fallback)
    }

    pub(super) fn get_or_expr(&self, key: &Expr, fallback: Expr) -> Expr {
        self.0.iter().fold(fallback, |previous, entry| {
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
            .0
            .iter()
            .zip(&other.0)
            .take_while(|(yes, no)| yes == no)
            .count();
        for entry in &mut self.0[common..] {
            entry.present = math::normalize(b::and(condition.clone(), entry.present.clone()));
        }
        let inverse = b::not(condition);
        self.0
            .extend(other.0.into_iter().skip(common).map(|mut entry| {
                entry.present = math::normalize(b::and(inverse.clone(), entry.present));
                entry
            }));
        self
    }
}

fn branch(guard: Expr, yes: Expr, no: Expr) -> Expr {
    math::normalize(b::case_when(vec![(guard, yes)], no))
}
