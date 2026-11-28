//! Shape-preserving, nonescaping tuple construction and scoped projection.
use super::*;
use normalizer_ir::carrier::Plan;

impl Engine<'_> {
    pub(super) fn observe_tuple(
        &mut self,
        plan: &Plan,
        body: &Node,
        env: &Env,
        path: Expr,
    ) -> Result<Value> {
        self.budget()?;
        match plan {
            Plan::Branch { cond, yes, no } => {
                let value = self.node(cond, &mut env.clone(), path.clone())?;
                need(value.ty() == Ty::Bool, "tuple branch requires Boolean")?;
                let condition = self.condition_under_path(value.scalar()?, &path);
                if let Some(taken) = condition.as_bool() {
                    return self.observe_tuple(if taken { yes } else { no }, body, env, path);
                }
                let a =
                    self.observe_tuple(yes, body, env, b::and(path.clone(), condition.clone()))?;
                let z =
                    self.observe_tuple(no, body, env, b::and(path, b::not(condition.clone())))?;
                self.choose(condition, a, z)
            }
            Plan::Literal(fields) => {
                let mut scope = env.clone();
                for (name, ty, value) in fields {
                    Self::bind_local(&mut scope, name, Value::Term(ty.clone(), value.clone()))?;
                }
                self.node(body, &mut scope, path)
            }
        }
    }
}
