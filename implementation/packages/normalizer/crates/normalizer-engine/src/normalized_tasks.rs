//! Pending task handles and guarded completions for settled business observations.
use super::*;
pub(super) use normalizer_ir::carrier::expression_is_closed;
use realtime_state::Completion;

impl Engine<'_> {
    fn settled_task_observation(&self, bind: u64) -> Result<(Completion, Expr)> {
        // task_invoke inserts the completion before making the corresponding
        // handle available. Neither waiting nor leaving a scope removes it.
        let Some(spec) = self.pending_completions.get(&bind) else {
            unreachable!("acquired task handle has no recorded completion");
        };
        let response = b::external_completion(bind);
        let mut outcome = Completion::Continue;
        for (class, guard) in spec.throw_variants(&response) {
            outcome = outcome.replace_continue_with_throw(guard, class);
        }
        // A declared port has one normal completion (void included) and
        // the declared exceptional alternatives. Only the normal continuation
        // can acquire this projection; the same receipt supplies both views.
        Ok((outcome, spec.tagged_value(&response)?))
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
        let checked = self.checked_ports[port].clone();
        let completion = checked.completion.clone();
        let ty = completion.returns.clone();
        let bind = self.fresh_binding();
        self.pending_completions.insert(bind, completion.clone());
        let guard = math::normalize(b::and(
            self.action_path.clone(),
            self.realtime_completion.continuing_guard(),
        ));
        let args = self.normalize_acquired_port_arguments(args, &guard);
        self.realtime_effects.record_port(
            guard,
            port,
            site,
            args,
            realtime_state::EffectReceipt::tagged(bind),
            &checked,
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
        let (completion, value) = self.settled_task_observation(*binding_id)?;
        self.realtime_completion = self.realtime_completion.replace_continue(completion);
        Self::bind_local(env, name, Value::Term(*ty, value))
    }
}
