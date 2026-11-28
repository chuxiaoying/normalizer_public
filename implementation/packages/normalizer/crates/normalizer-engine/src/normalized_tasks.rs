//! Pending task handles and guarded completions for settled business observations.
use super::*;
pub(super) use normalizer_ir::carrier::expression_is_closed;
use realtime_state::Completion;

impl Engine<'_> {
    fn task_outcome(&self, bind: u64) -> Result<Completion> {
        let spec = self
            .pending_completions
            .get(&bind)
            .ok_or_else(|| fail("unknown task handle"))?;
        let response = b::external_completion(bind);
        let mut outcome = Completion::Continue;
        for (class, guard, payload) in spec.throw_variants(&response) {
            outcome = outcome.replace_continue_with_throw(guard, class, payload);
        }
        Ok(outcome.replace_continue(Completion::Return(spec.tagged_value(&response)?)))
    }

    pub(super) fn task_invoke(
        &mut self,
        name: &str,
        port: &str,
        site: &str,
        args: &[Node],
        env: &mut Env,
    ) -> Result<()> {
        let args = self.invocation_arguments(port, site, args, env)?;
        let completion = self.checked_ports[port].completion.clone();
        let ty = completion.returns.clone();
        let bind = self.fresh_binding();
        self.pending_completions.insert(bind, completion.clone());
        let guard = math::normalize(b::and(
            self.action_path.clone(),
            self.realtime_completion.continuing_guard(),
        ));
        self.realtime_effects.record_port(
            guard,
            port,
            site,
            args,
            realtime_state::EffectReceipt::tagged(bind),
            completion,
        );
        Self::bind_local(
            env,
            name,
            Value::Term(Ty::Task(Box::new(ty)), b::pending_task_handle(bind)),
        )
    }

    pub(super) fn task_wait(&mut self, name: &str, task: &Node, env: &mut Env) -> Result<()> {
        let task = self.action_value(task, env)?;
        let Ty::Task(ty) = task.ty() else {
            return Err(fail("task_wait requires task<T>"));
        };
        let handle = task.scalar()?;
        let Some(SymVarOrigin::Temporal { binding_id, .. }) = handle.as_sym_var() else {
            return Err(fail("task identity is not closed at this operation"));
        };
        let outcome = self.task_outcome(*binding_id)?;
        let terminal = outcome
            .terminal_alternatives()
            .expect("invariant: a declared task completion must cover every outcome");
        self.realtime_completion = self
            .realtime_completion
            .replace_continue(outcome.resume_after_normal_return());
        match terminal.normal_return_value() {
            Some(value) => Self::bind_local(env, name, Value::Term(*ty, value)),
            None => {
                assert!(
                    terminal.is_always_throwing(),
                    "invariant: terminal task lost its return"
                );
                // A throwing wait does not acquire the local, not even as null.
                Ok(())
            }
        }
    }
}
