//! Shape-preserving, nonescaping tuple construction and scoped projection.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use super::*;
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
        )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/tuple_observation.rs:17:1", None, None));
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
            Plan::NoResult => { raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/tuple_observation.rs:30:1", None, None) },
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
                let a = self.tuple_plan(
                    yes,
                    observation,
                    env,
                    b::and(path.clone(), condition.clone()),
                )?;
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
                    let (name, value) = bind_observation(items, binding);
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
            None | Some(Slot::Undefined) => false,
            Some(Slot::Record { fields }) => match fields.get(&self.field) {
                None => false,
                Some(ScalarField::Flag(value)) => *value,
                Some(ScalarField::Number(number)) => return Ok(number_truth(number)),
                Some(ScalarField::Text(_)) => return Err("optional tuple property is not Boolean".into()),
            },
            Some(Slot::Text { .. } | Slot::Number { .. }) => return Err("optional tuple receiver is not a record".into()),
        };
        Ok(b::lit_bool(flag))
    }
}

fn bind_observation<'a>(items: &[Slot], binding: &'a TupleBinding) -> (&'a str, Value) {
    match binding {
        TupleBinding::IsUndefined { name, index } => {
            let flag = matches!(items.get(*index), None | Some(Slot::Undefined));
            (name, Value::Term(Ty::Bool, b::lit_bool(flag)))
        }
        TupleBinding::SlotTruth { name, index } => {
            let flag = match items.get(*index) {
                None | Some(Slot::Undefined) => false,
                Some(Slot::Text { value }) => !value.is_empty(),
                Some(Slot::Record { .. }) => true,
                Some(Slot::Number { value }) => return (name, Value::Term(Ty::Bool, number_truth(value))),
            };
            (name, Value::Term(Ty::Bool, b::lit_bool(flag)))
        }
        TupleBinding::OptionalFlag { name, index, field } => (name, Value::TupleFlag(FieldRead {
            receiver: items.get(*index).cloned().map(std::rc::Rc::new),
            field: field.clone(),
        })),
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
