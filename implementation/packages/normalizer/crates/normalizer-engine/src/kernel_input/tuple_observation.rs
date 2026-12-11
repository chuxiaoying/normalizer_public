//! Shape-preserving, nonescaping tuple construction and scoped projection.
use super::*;
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_ir::carrier::{
    expression_is_closed, Observation, Plan, ScalarField, Slot, TupleBinding,
};

impl Engine<'_> {
    pub(super) fn observe_tuple(
        &mut self,
        observation: &Observation,
        env: &Env,
        path: Expr,
    ) -> Result<Value> {
        (need(
            expression_is_closed(&observation.body),
            "tuple observation requires a pure scalar body",
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/tuple_observation.rs:17:1",
                None,
                None,
            )
        });
        self.tuple_plan(&observation.tuple, observation, env, path)
    }

    fn tuple_plan(
        &mut self,
        plan: &Plan,
        observation: &Observation,
        env: &Env,
        path: Expr,
    ) -> Result<Value> {
        self.budget();
        match plan {
            Plan::NoResult => raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/tuple_observation.rs:30:1",
                None,
                None,
            ),
            Plan::Bind { name, value, body } => {
                normalizer_ir::carrier::assert_closed_expression(value);
                let mut scope = env.clone();
                let acquired = self.node(value, &mut scope, path.clone())?;
                Self::bind_local(&mut scope, name, acquired)?;
                self.tuple_plan(body, observation, &scope, path)
            }
            Plan::Branch { cond, yes, no } => {
                (need(
                    expression_is_closed(cond),
                    "tuple branch requires a pure condition",
                )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/tuple_observation.rs:35:1", None, None));
                let value = self.node(cond, &mut env.clone(), path.clone())?;
                need(value.ty() == Ty::Bool, "tuple branch requires Boolean")?;
                let condition = self.condition_under_path(value.scalar()?, &path);
                if let Some(taken) = condition.as_bool() {
                    return self.tuple_plan(if taken { yes } else { no }, observation, env, path);
                }
                let a = (self.tuple_plan(
                    yes,
                    observation,
                    env,
                    b::and(path.clone(), condition.clone()),
                )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/tuple_observation.rs:51:25", None, None));
                let z = (self.tuple_plan(
                    no,
                    observation,
                    env,
                    b::and(path, b::not(condition.clone())),
                )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/tuple_observation.rs:53:1", None, None));
                self.choose(condition, a, z)
            }
            Plan::Literal { items } => {
                let mut scope = env.clone();
                for binding in &observation.observations {
                    let (name, value) =
                        bind_observation(items, &observation.defaults, binding, env);
                    Self::bind_local(&mut scope, name, value)?;
                }
                self.node(&observation.body, &mut scope, path)
            }
        }
    }
}

// A literal plan captures the receiver. Its field is read only if the
// observation body reaches the corresponding Boolean operand.
#[derive(Clone, PartialEq)]
pub(super) struct FieldRead {
    receiver: Option<std::rc::Rc<Slot>>,
    field: String,
}

impl FieldRead {
    pub(super) fn evaluate(&self) -> Result<Expr> {
        let flag = match self.receiver.as_deref() {
            None | Some(Slot::Undefined | Slot::Null) => false,
            Some(Slot::Record { fields }) => match fields.get(&self.field) {
                None => false,
                Some(ScalarField::Flag(value)) => *value,
                Some(ScalarField::Number(number)) => return Ok(number_truth(number)),
                Some(ScalarField::Text(_)) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/tuple_observation.rs:93:47", None, None),
            },
            Some(Slot::Text { .. } | Slot::Number { .. } | Slot::BoundBoolean { .. }) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/tuple_observation.rs:95:90", None, None),
        };
        Ok(b::lit_bool(flag))
    }
}

fn bind_observation<'a>(
    items: &[Slot],
    defaults: &[Option<Slot>],
    binding: &'a TupleBinding,
    env: &Env,
) -> (&'a str, Value) {
    let slot = |index: usize| match items.get(index) {
        None | Some(Slot::Undefined) => defaults.get(index).and_then(Option::as_ref),
        present => present,
    };
    match binding {
        TupleBinding::IsUndefined { name, index } => {
            let flag = matches!(slot(*index), None | Some(Slot::Undefined));
            (name, Value::Term(Ty::Bool, b::lit_bool(flag)))
        }
        TupleBinding::SlotTruth { name, index } => {
            let flag = match slot(*index) {
                None | Some(Slot::Undefined | Slot::Null) => false,
                Some(Slot::Text { value }) => !value.is_empty(),
                Some(Slot::Record { .. }) => true,
                Some(Slot::Number { value }) => {
                    return (name, Value::Term(Ty::Bool, number_truth(value)))
                }
                Some(Slot::BoundBoolean { name: source }) => {
                    let value = env
                        .get(source)
                        .expect_invariant("a tuple slot retains its acquired Boolean binding");
                    return (name, value.clone());
                }
            };
            (name, Value::Term(Ty::Bool, b::lit_bool(flag)))
        }
        TupleBinding::SlotIsBoolean { name, index, value } => {
            let flag = match slot(*index) {
                Some(Slot::BoundBoolean { name: source }) => {
                    let acquired = env
                        .get(source)
                        .expect_invariant("a tuple slot retains its acquired Boolean binding")
                        .scalar()
                        .expect_invariant("an acquired Boolean has a scalar value");
                    if *value {
                        acquired
                    } else {
                        b::not(acquired)
                    }
                }
                _ => b::lit_bool(false),
            };
            (name, Value::Term(Ty::Bool, flag))
        }
        TupleBinding::OptionalFlag { name, index, field } => (
            name,
            Value::TupleFlag(FieldRead {
                receiver: slot(*index).cloned().map(std::rc::Rc::new),
                field: field.clone(),
            }),
        ),
        TupleBinding::OptionalTextUtf16Length { name, index } => {
            let value = match slot(*index) {
                None | Some(Slot::Undefined | Slot::Null) => {
                    Value::Term(Ty::Undefined, b::lit_undefined())
                }
                Some(Slot::Text { value }) => Value::Term(
                    Ty::Integer,
                    math::domains::text::utf16_length(
                        b::lit_str(value.as_str()),
                        &b::lit_bool(true),
                    ),
                ),
                _ => normalizer_feedback::unreachable!(
                    "a checked optional text length observes only text or a nullish tuple slot"
                ),
            };
            (name, value)
        }
        TupleBinding::RestLength { name, from } => {
            let count = items.len().saturating_sub(*from);
            (name, Value::Term(Ty::Integer, b::lit_integer(count)))
        }
    }
}

fn number_truth(number: &AdmittedConstant) -> Expr {
    use math::domains::decimal::{binary, Operator};
    binary(Operator::Ne, number.value.clone(), b::lit_int(0))
}
