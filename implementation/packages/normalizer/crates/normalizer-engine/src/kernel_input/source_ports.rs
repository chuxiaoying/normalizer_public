//! Runtime for already checked synchronous port contracts.
use super::*;
use normalizer_feedback::Invariant as _;

impl Engine<'_> {
    pub(super) fn observe_sync_port(
        &mut self,
        id: &str,
        site: &str,
        rooted_identity: Option<String>,
        values: Vec<Expr>,
        guard: Expr,
    ) -> Result<Value> {
        // Source arguments are snapshots, acquired in their source order.
        // Canonicalize the values with the receipt contracts already in the
        // ledger, before registering this new occurrence.
        let values = self.normalize_acquired_port_arguments(values, &guard);
        let bind = self.fresh_binding();
        let checked = self
            .checked_ports
            .get(id)
            .expect_invariant("an acquired port retains its checked contract");
        let spec = &checked.completion;
        let receipt = realtime_state::EffectReceipt::tagged(bind);
        let response = receipt.response().clone();
        self.realtime_effects.record_port_occurrence(
            guard.clone(),
            id.to_owned(),
            site.to_owned(),
            values,
            receipt,
            checked,
            rooted_identity,
        );
        if spec.throwing() {
            // These failures are disjoint tags of this one receipt. Install
            // the partition together: list order is not exception priority.
            let mut failure = b::lit_bool(false);
            let mut alternatives = Vec::new();
            for (class, failed) in spec.throw_variants(&response) {
                let condition = math::normalize(b::and(guard.clone(), failed));
                failure = b::or(failure, condition.clone());
                self.realtime_throws.push(condition.clone());
                alternatives.push(realtime_state::CompletionAlternative {
                    guard: condition,
                    outcome: realtime_state::CompletionOutcome::Throw {
                        class,
                        payload: None,
                        object: None,
                    },
                });
            }
            alternatives.push(realtime_state::CompletionAlternative {
                guard: math::normalize(b::not(failure)),
                outcome: realtime_state::CompletionOutcome::Continue,
            });
            self.realtime_completion = self
                .realtime_completion
                .replace_continue(realtime_state::Completion::from_alternatives(alternatives));
        }
        // A non-throwing integer port exposes the acquired numeric value of
        // this receipt, not the completion control token. The identity and
        // guarded occurrence in S stay exactly the same.
        let value = if spec.returns == Ty::Integer && !spec.throwing() {
            b::sym_e(bind, ScalarSymbolType::Integer)
        } else {
            spec.normal_value(&response)
        };
        Ok(Value::Term(spec.returns.clone(), value))
    }
}
