//! State retained at the entry boundary for projection to business PERS.
use super::realtime_state::{EffectSequence, TerminalAlternatives};
use math::Expr;
use std::collections::BTreeMap;

pub(crate) const PERS_SCHEMA: &str = "normalizer.pers/1";

pub(super) struct ExecutionResult {
    pub(super) temporal_definitions: Vec<super::temporal_graph::Definition>,
    pub(super) acquired_lengths: std::collections::HashSet<math::Expr>,
    pub(super) source_tables: BTreeMap<String, BTreeMap<String, String>>,
    pub(super) entry_signature: normalizer_ir::executable::Signature<super::Ty>,
    pub(super) source_record_return: Option<Vec<(String, Expr)>>,
    pub(super) source_state_bindings: BTreeMap<u64, String>,
    pub(super) native_failure_causes: BTreeMap<i64, String>,
    pub(super) source_identity_parameters: BTreeMap<i64, String>,
    pub(super) source_identity_states: BTreeMap<i64, (u64, Vec<String>)>,
    pub(super) realtime_effects: EffectSequence,
    pub(super) terminal: TerminalAlternatives,
}
