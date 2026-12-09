//! Pending task handles and guarded completions for settled business observations.
use super::*;
use normalizer_feedback::Invariant as _;
use realtime_state::Completion;

impl Engine<'_> {
    fn settled_task_observation(&self, bind: u64) -> Result<(Completion, Expr)> {
        let spec = self.pending_completions.get(&bind).unwrap_or_else(|| {
            normalizer_feedback::unreachable!("a task handle retains its registered completion")
        });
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

    pub(super) fn issue_port(
        &mut self,
        port: &str,
        site: &str,
        args: &[Node],
        env: &mut Env,
    ) -> Result<(u64, std::sync::Arc<port_completion::PortSpec>)> {
        let args = self.invocation_arguments(port, args, env)?;
        let checked = self
            .checked_ports
            .get(port)
            .expect_invariant("a pending call retains its checked port contract")
            .clone();
        let completion = checked.completion.clone();
        let bind = self.fresh_binding();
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
        Ok((bind, completion))
    }

    pub(super) fn task_invoke(
        &mut self,
        name: &str,
        port: &str,
        site: &str,
        args: &[Node],
        env: &mut Env,
    ) -> Result<()> {
        let (bind, completion) = self.issue_port(port, site, args, env)?;
        let ty = completion.returns.clone();
        self.pending_completions.insert(bind, completion);
        Self::bind_local(
            env,
            name,
            Value::Term(Ty::Task(Box::new(ty)), b::pending_task_handle(bind)),
        )
    }

    pub(super) fn task_wait(&mut self, name: &str, task: &Node, env: &mut Env) -> Result<()> {
        let Value::Term(Ty::Task(ty), handle) = self.action_value(task, env)? else {
            normalizer_feedback::unreachable!("a settled wait reads its checked task binding");
        };
        let Some(SymVarOrigin::Temporal { binding_id, .. }) = handle.as_sym_var() else {
            normalizer_feedback::unreachable!(
                "a pending task handle carries its temporal binding identity"
            );
        };
        let (completion, value) = self.settled_task_observation(*binding_id)?;
        self.realtime_completion = self.realtime_completion.replace_continue(completion);
        Self::bind_local(env, name, Value::Term(*ty, value))
    }
}
