use super::*;
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_ir::carrier::{
    DefinedScalar, RecordSnapshot, RecurrenceBase, SignedShift, WordWidth,
};

fn literal_word_operand(value: Value) -> Result<i128> {
    value
        .scalar()?
        .as_lit()
        .and_then(|lit| lit.as_integer())
        .and_then(|integer| i128::try_from(integer).ok())
        .ok_or_else(|| fail("word operation requires an acquired integer literal"))
}

fn signed_word(value: i128, width: WordWidth) -> i64 {
    match width {
        WordWidth::Int32 => i64::from(value as i32),
        WordWidth::Int64 => value as i64,
    }
}

fn intrinsically_present_text(value: &Expr) -> bool {
    if let Some(literal) = value.as_lit() {
        return literal.is_text();
    }
    if math::domains::text::is_integer_text(value)
        || ({
            normalizer_feedback::expect_condition(math::domains::text::is_decimal_text(value), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:23:55");
            false
        })
    {
        return true;
    }
    if matches!(
        value.as_sym_var(),
        Some(SymVarOrigin::Parameter { primitive_type, .. }
            | SymVarOrigin::External { primitive_type, .. }
            | SymVarOrigin::Temporal { primitive_type, .. }) if primitive_type == "text"
    ) {
        return true;
    }
    // Add is shared with arithmetic. Prove that both already
    // acquired operands are text, not merely non-null.
    matches!(value.as_binop(), Some((BinOpKind::Add, left, right))
        if ({ normalizer_feedback::expect_condition(intrinsically_present_text(&left), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:37:12"); true }) && ({ normalizer_feedback::expect_condition(intrinsically_present_text(&right), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:37:49"); true }))
}

fn acquired_nullable_text_tag(value: &Expr) -> Expr {
    // Only observe the already acquired result. Reusing the original CASE
    // guards preserves its selection without evaluating either source again.
    if let Some((arms, fallback)) = value.as_total_case_when() {
        return b::case_when(
            arms.iter()
                .map(|(guard, selected)| (guard.clone(), acquired_nullable_text_tag(selected)))
                .collect(),
            acquired_nullable_text_tag(fallback),
        );
    }
    if value.is_null() {
        b::lit_bool(false)
    } else if intrinsically_present_text(value) {
        b::lit_bool(true)
    } else {
        math::domains::source_type_guard::is_native_text(value.clone())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arithmetic {
    Add,
    Sub,
    Mul,
}

impl Arithmetic {
    fn build(self, left: Expr, right: Expr) -> Expr {
        match self {
            Self::Add => b::add(left, right),
            Self::Sub => b::sub(left, right),
            Self::Mul => b::mul(left, right),
        }
    }
}

/// Above the lower boundary, each completed period adds one increment.
/// Each explicit first-period price replaces the result of one default step.
fn periodic_price(
    distance: Expr,
    base: &Expr,
    step: i128,
    increment: i128,
    points: &[(i128, RecurrenceBase)],
    mut evaluate: impl FnMut(&RecurrenceBase, &Expr) -> Result<Option<Expr>>,
) -> Result<(Expr, BTreeMap<i128, Expr>)> {
    use math::domains::integer_quotient::{on_nonzero_path, remainder_on_nonzero_path};

    let divisor = b::lit_integer(step);
    let rounds = on_nonzero_path(
        math::normalize(b::add(distance.clone(), b::lit_integer(step - 1))),
        divisor.clone(),
    );
    let charge = b::mul(rounds, b::lit_integer(increment));
    if points.is_empty() {
        return Ok((b::add(charge, base.clone()), BTreeMap::new()));
    }
    let remainder = remainder_on_nonzero_path(distance, divisor);
    let mut adjustments = Vec::with_capacity(points.len());
    let mut prices = BTreeMap::new();
    for (offset, point) in points {
        let residue = offset % step;
        let guard = b::eq(remainder.clone(), b::lit_integer(residue));
        if let Some(value) = evaluate(point, &guard)? {
            adjustments.push((guard, b::sub(value.clone(), b::lit_integer(increment))));
            prices.insert(residue, value);
        }
    }
    Ok((
        b::add(charge, b::case_when(adjustments, base.clone())),
        prices,
    ))
}

/// On d > 0, write d = step*q + r. An integral slope charges slope*d
/// plus a constant depending only on r and the first base that r reaches.
fn flat_periodic_price(
    distance: &Expr,
    lower: &Expr,
    positive: &Expr,
    step: i128,
    increment: i128,
    prices: &BTreeMap<i128, Expr>,
    ctx: &dyn math::SortContext,
) -> Option<Expr> {
    let slope = increment / step;
    if distance.as_lit().is_some()
        || ({
            normalizer_feedback::expect_condition(slope == 0, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:105:12");
            false
        })
        || ({
            normalizer_feedback::expect_condition(increment % step != 0, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:106:12");
            false
        })
        || ({
            normalizer_feedback::expect_condition(Expr::any_may_observe_sql_unknown([distance, positive]), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:107:12");
            false
        })
    {
        return None;
    }
    // With a nonzero slope, implicit residues have distinct offsets. If
    // they already require more arms than the round-count representation,
    // additional explicit prices cannot make enumerating them profitable.
    let explicit = prices.len() as i128;
    if step - explicit > explicit + 2 {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:115:39", None, None)
    }

    let base = lower.as_lit()?.as_integer()?;
    let mut groups = BTreeMap::<_, Vec<i128>>::new();
    for residue in 0..step {
        let offset = match prices.get(&residue) {
            Some(price) => {
                let first = if residue == 0 {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:124:45", None, None)
                } else {
                    residue
                };
                price.as_lit()?.as_integer()? - slope * first
            }
            None => &base + slope * ((step - residue) % step),
        };
        groups.entry(offset).or_default().push(residue);
    }

    let remainder = math::domains::integer_quotient::remainder_on_nonzero_path(
        distance.clone(),
        b::lit_integer(step),
    );
    let linear = b::mul(b::lit_integer(slope), distance.clone());
    let mut alternatives: Vec<_> = groups
        .into_iter()
        .map(|(offset, residues)| {
            let guard = residues
                .into_iter()
                .map(|residue| b::eq(remainder.clone(), b::lit_integer(residue)))
                .fold(b::lit_bool(false), b::or);
            (
                math::normalize_with(guard, ctx),
                math::normalize_with(b::add(linear.clone(), b::lit_integer(offset)), ctx),
            )
        })
        .collect();
    // The residue sets are disjoint and exhaustive in the positive domain.
    // Order the surviving guards independently and compare each possible ELSE.
    alternatives.sort_by_cached_key(|(guard, _)| math::canonical_order_key(guard, ctx));
    let lower_guard = math::normalize_with(b::not(positive.clone()), ctx);
    alternatives
        .iter()
        .enumerate()
        .map(|(fallback, (_, value))| {
            let arms = std::iter::once((lower_guard.clone(), lower.clone()))
                .chain(
                    alternatives
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| *index != fallback)
                        .map(|(_, pair)| pair.clone()),
                )
                .collect();
            math::normalize_with(b::case_when(arms, value.clone()), ctx)
        })
        .min_by(|left, right| math::canonical_order_compare(left, right, ctx))
}

#[derive(Clone, Copy)]
pub(super) struct SelectedEntry<'a> {
    pub(super) id: &'a str,
    pub(super) signature: &'a normalizer_ir::executable::Signature<Ty>,
}

#[derive(Clone)]
pub(super) struct CheckedClosure<'a> {
    name: &'a str,
    function: &'a ExecutableFunction<'a>,
    captures: Vec<Value>,
    unused_tail: usize,
}

pub(super) type DataFields = BTreeMap<String, AdmittedConstant>;

#[derive(Clone)]
pub(super) struct Initialization {
    started: Expr,
    failed: Expr,
}

pub(super) struct Engine<'a> {
    pub(super) temporal_definitions: Vec<super::temporal_graph::Definition>,
    pub(super) source_relations: super::business_relation::Relations,
    pub(super) source_objects: super::source_objects::SourceObjects,
    pub(super) native_failure_causes: BTreeMap<i64, String>,
    pub(super) initializing_static_integers: BTreeMap<(String, String), Expr>,
    pub(super) source_text_maps: source_map::TextMaps,
    pub(super) source_array_writes: BTreeMap<String, BTreeSet<i64>>,
    pub(super) returned_arrays: BTreeMap<i64, Value>,
    pub(super) local_array_elements: BTreeMap<i64, Vec<Value>>,
    // Observability counters; normalized expression depth is bounded at the
    // only deserialization boundary, and Java calls have their own active stack.
    pub(super) node_depth: usize,
    pub(super) max_node_depth: usize,
    pub(super) project: &'a Project,
    // Executing without an admitted program and entry binding is not a mode.
    pub(super) executable: &'a ExecutableProgram<'a>,
    pub(super) initializations: BTreeMap<String, Initialization>,
    pub(super) closure_captures: BTreeMap<i64, CheckedClosure<'a>>,
    pub(super) lexical_cells: BTreeSet<i64>,
    pub(super) local_object_layouts: BTreeMap<i64, BTreeMap<String, AdmittedConstant>>,
    pub(super) data_record_layouts: BTreeMap<i64, Vec<(Expr, DataFields)>>,
    pub(super) active: BTreeSet<String>,
    pub(super) steps: usize,
    pub(super) selected_entry: SelectedEntry<'a>,
    pub(super) entry_context: &'a business_entry::EntryContext,
    pub(super) state_roots: BTreeMap<String, i64>,
    pub(super) checked_ports: BTreeMap<String, actions::CheckedPort>,
    pub(super) pending_completions: BTreeMap<u64, std::sync::Arc<port_completion::PortSpec>>,
    pub(super) caught_exceptions: Vec<Vec<realtime_state::CompletionAlternative>>,
    /// Catch/finally can observe local slots after an abrupt completion.
    pub(super) retain_abrupt_frame: bool,
    pub(super) next_binding: u64,
    pub(super) realtime_store: realtime_state::SymbolicStore,
    pub(super) realtime_effects: realtime_state::EffectSequence,
    pub(super) realtime_completion: realtime_state::Completion,
    /// Path-guarded exception conditions produced at their execution point.
    pub(super) realtime_throws: Vec<Expr>,
    /// Whether every control-flow boundary in the realtime slice is certified.
    pub(super) heap: Heap,
    pub(super) action_path: Expr,
    pub(super) semantic_calls: usize,
    pub(super) node_visits: usize,
    pub(super) branch_splits: usize,
    pub(super) branch_collapses: usize,
    pub(super) max_active_calls: usize,
}

// Execution and publication share stable identities, not display handles.
pub(super) struct ExecutionOrder<'a> {
    definitions: &'a [super::temporal_graph::Definition],
    observations: BTreeMap<u64, math::ObservationIdentity>,
    heap_bindings: BTreeMap<i64, math::HeapBindingIdentity>,
    effects: &'a realtime_state::EffectSequence,
    effect_domain: Option<&'a Expr>,
    acquired_lengths: &'a std::collections::HashSet<Expr>,
}

impl math::SortContext for ExecutionOrder<'_> {
    fn heap_binding_identity(&self, id: i64) -> Option<&math::HeapBindingIdentity> {
        self.heap_bindings.get(&id)
    }

    fn observation_identities(&self) -> Option<&BTreeMap<u64, math::ObservationIdentity>> {
        (!self.observations.is_empty()).then_some(&self.observations)
    }

    fn acquired_failure_classes(&self, receipt: u64, domain: Option<&Expr>) -> Option<Vec<&str>> {
        match (self.effect_domain, domain) {
            (Some(effect), Some(local)) => {
                let reachable = b::and(effect.clone(), local.clone());
                self.effects
                    .failure_classes_on_path(receipt, Some(&reachable))
            }
            (effect, local) => self
                .effects
                .failure_classes_on_path(receipt, effect.or(local)),
        }
    }

    fn is_total_integer_relation_observation(&self, value: &Expr) -> bool {
        self.acquired_lengths.contains(value)
    }

    fn is_total_receipt_value(&self, binding: u64) -> bool {
        self.effects.events().iter().any(|event| {
            event.guard.as_bool() == Some(true)
                && (match &event.operation {
                    super::realtime_state::EffectOperation::Port {
                        receipt,
                        completion,
                        ..
                    } => {
                        if receipt.binding_id() == binding {
                            normalizer_feedback::expect_condition(
                                (!completion.throwing()),
                                true,
                                "unobserved condition R257",
                            );
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                })
        })
    }
}

/// A branch is reduced only inside its existing lazy evaluation domain.
fn specialize_effect_guard(value: &Expr, domain: &Expr, depth: usize) -> Expr {
    if depth == 0 {
        return value.clone();
    }
    // The caller screens the whole guard; recursion only descends through
    // CASE and AND/OR children, never into a sealed SQL relation or null test.
    if value.may_observe_sql_unknown() {
        normalizer_feedback::unreachable!(
            "effect guard specialization requires a screened two-valued guard"
        );
    }
    if b::path_implies(domain, value) {
        return b::lit_bool(true);
    }
    if b::path_implies(domain, &b::not(value.clone())) {
        return b::lit_bool(false);
    }
    if let Some(([(condition, yes)], no)) = value.as_total_case_when() {
        // The enclosing action domain can select a nested guard before
        // either arm is inspected. Never read the sibling on an empty path.
        if b::path_implies(domain, condition) {
            return specialize_effect_guard(yes, domain, depth - 1);
        }
        if b::path_implies(domain, &b::not(condition.clone())) {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_execution.rs:144:12",
                None,
                None,
            )
        }
        let yes_path = b::and(domain.clone(), condition.clone());
        let no_path = b::and(domain.clone(), b::not(condition.clone()));
        let yes = specialize_effect_guard(yes, &yes_path, depth - 1);
        let no = specialize_effect_guard(no, &no_path, depth - 1);
        return match (yes.as_bool(), no.as_bool()) {
            (Some(true), Some(false)) => condition.clone(),
            (Some(false), Some(true)) => b::not(condition.clone()),
            // The previous two rows exhaust the unequal literal pairs.
            (Some(a), Some(_)) => b::lit_bool(a),
            _ => b::case_when(vec![(condition.clone(), yes)], no),
        };
    }
    if let Some((op @ (BinOpKind::And | BinOpKind::Or), lhs, rhs)) = value.as_binop() {
        let lhs = specialize_effect_guard(lhs, domain, depth - 1);
        let proceed_on_true = op == BinOpKind::And;
        if let Some(literal) = lhs.as_bool() {
            return if proceed_on_true == literal {
                specialize_effect_guard(rhs, domain, depth - 1)
            } else {
                lhs
            };
        }
        let reached = if proceed_on_true {
            lhs.clone()
        } else {
            b::not(lhs.clone())
        };
        let active = b::and(domain.clone(), reached);
        let rhs = specialize_effect_guard(rhs, &active, depth - 1);
        return b::binop_public(op, lhs, rhs);
    }
    value.clone()
}

fn project_port_argument(value: Expr, domain: &Expr) -> Expr {
    let Some(arms) = value.as_case_when() else {
        return value;
    };
    if Expr::any_may_observe_sql_unknown(
        std::iter::once(domain).chain(arms.iter().map(|(test, _)| test)),
    ) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:365:7", None, None)
    }
    let mut remaining = domain.clone();
    let mut reachable = Vec::new();
    for (test, result) in arms {
        let specialized = math::normalize(specialize_effect_guard(test, &remaining, 8));
        if specialized.as_bool() == Some(false) {
            continue;
        }
        if specialized.as_bool() == Some(true) {
            let result = project_port_argument(result.clone(), &remaining);
            return if reachable.is_empty() {
                result
            } else {
                b::case_when(reachable, result)
            };
        }
        let (selected, later) = b::first_match_domains(remaining, &specialized);
        reachable.push((
            specialized,
            project_port_argument(result.clone(), &selected),
        ));
        remaining = later;
    }
    // A partial CASE may become total in the action domain. If the proof
    // cannot establish a fallback, retain the original guarded value.
    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:385:5", None, None)
}

pub(super) fn project_normal_return(value: Expr, domain: &Expr) -> Expr {
    if domain.as_bool().is_some() {
        return value;
    }
    project_acquired_case(value, domain, |test, remaining| {
        if b::total_boolean_inputs_imply(remaining, test) {
            b::lit_bool(true)
        } else if b::total_boolean_inputs_imply(remaining, &b::not(test.clone())) {
            b::lit_bool(false)
        } else {
            test.clone()
        }
    })
}

fn project_acquired_case(
    value: Expr,
    domain: &Expr,
    specialize: impl Fn(&Expr, &Expr) -> Expr,
) -> Expr {
    let Some((arms, fallback)) = value.as_total_case_when() else {
        return value;
    };
    normalizer_feedback::assert_invariant!(
        !Expr::any_may_observe_sql_unknown(
            std::iter::once(domain).chain(arms.iter().map(|(test, _)| test))
        ),
        "source path projection only consumes total host guards"
    );
    let mut remaining = domain.clone();
    let mut reachable = Vec::new();
    for (test, selected) in arms {
        let test = specialize(test, &remaining);
        match test.as_bool() {
            Some(false) => continue,
            Some(true) => return b::case_when(reachable, selected.clone()),
            None => {
                remaining = b::and(remaining, b::not(test.clone()));
                reachable.push((test, selected.clone()));
            }
        }
    }
    b::case_when(reachable, fallback.clone())
}

impl<'a> Engine<'a> {
    pub(super) fn execution_order(&self, include_heap: bool) -> ExecutionOrder<'_> {
        let mut observations = self
            .source_objects
            .state_bindings
            .iter()
            .map(|(&id, root)| {
                (
                    id,
                    math::ObservationIdentity::EntrySnapshot(vec![root.clone()]),
                )
            })
            .collect::<BTreeMap<_, _>>();
        observations.extend(self.realtime_effects.observation_identities());
        let heap_bindings = if include_heap {
            self.source_objects.heap_binding_keys()
        } else {
            BTreeMap::new()
        };
        ExecutionOrder {
            definitions: &self.temporal_definitions,
            observations,
            heap_bindings,
            effects: &self.realtime_effects,
            effect_domain: None,
            acquired_lengths: &self.source_relations.acquired_lengths,
        }
    }

    pub(super) fn normalize_execution_value(&self, value: Expr) -> Expr {
        let order = self.execution_order(value.has_heap_ref());
        if order.definitions.is_empty()
            && order.observations.is_empty()
            && order.heap_bindings.is_empty()
            && order.acquired_lengths.is_empty()
        {
            math::normalize(value)
        } else {
            math::normalize_with(value, &order)
        }
    }

    /// An effect argument exists only at the occurrence's live action.
    /// Remove strictly unreachable first-match arms in that exact domain,
    /// then apply the ordinary shared comparator to the already acquired value.
    pub(super) fn normalize_acquired_port_arguments(
        &self,
        values: Vec<Expr>,
        domain: &Expr,
    ) -> Vec<Expr> {
        if domain.as_bool() == Some(false) {
            return values;
        }
        values
            .into_iter()
            .map(|value| {
                if value.as_lit().is_some() || value.as_sym_var().is_some() {
                    return self.normalize_execution_value(value);
                }
                let value = project_port_argument(value, domain);
                let mut order = self.execution_order(value.has_heap_ref());
                order.effect_domain = Some(domain);
                math::normalize_with(value, &order)
            })
            .collect()
    }

    fn order_execution_comparison(&self, op: BinOpKind, left: Expr, right: Expr) -> Expr {
        let order = self.execution_order(left.has_heap_ref() || right.has_heap_ref());
        if let Some((reverse, true)) =
            math::canonical_order_ordered_comparison(op, &left, &right, &order)
        {
            b::binop_public(reverse, right, left)
        } else {
            b::binop_public(op, left, right)
        }
    }

    fn observe_clock(&mut self, path: Expr) -> Value {
        let guard = self.normal_path(path);
        if guard.as_bool() == Some(false) {
            return Value::Term(Ty::Integer, b::lit_null());
        }
        let binding = self.fresh_binding();
        self.realtime_effects
            .acquire(guard, realtime_state::Acquisition::Clock, binding);
        Value::Term(Ty::Integer, b::sym_e(binding, ScalarSymbolType::Integer))
    }

    fn diagnostic_entry(&self) -> &str {
        self.selected_entry.id
    }
    pub(super) fn node_live_path(&self, path: Expr) -> Expr {
        self.normal_path(math::normalize(b::and(
            path,
            self.realtime_completion.continuing_guard(),
        )))
    }

    fn install_assembled_fields(&mut self, id: i64, fields: &BTreeMap<String, Node>) -> Result<()> {
        let layout = self.local_object_layouts.entry(id).or_default();
        if layout.is_empty() && !fields.is_empty() {
            let mut initialized = BTreeMap::new();
            for (name, field) in fields {
                let value = self.node(field, &mut Env::new(), b::lit_bool(true))?;
                initialized.insert(
                    name.clone(),
                    AdmittedConstant {
                        ty: value.ty(),
                        value: value.scalar()?,
                    },
                );
            }
            self.local_object_layouts.insert(id, initialized);
        }
        Ok(())
    }

    pub(super) fn node_operand(
        &mut self,
        operand: &Node,
        env: &mut Env,
        path: Expr,
    ) -> Result<Option<(Value, Expr)>> {
        let path = self.node_live_path(path);
        if path.as_bool() == Some(false) {
            return Ok(None);
        }
        let value = self.node(operand, env, path.clone())?;
        let path = self.node_live_path(path);
        Ok((path.as_bool() != Some(false)).then_some((value, path)))
    }

    fn initialize_once(
        &mut self,
        key: &str,
        initializer: &Node,
        retry_exception: &str,
        body: &Node,
        returns: &Ty,
        env: &mut Env,
        path: Expr,
    ) -> Result<Value> {
        let state = self
            .initializations
            .get(key)
            .cloned()
            .unwrap_or(Initialization {
                started: b::lit_bool(false),
                failed: b::lit_bool(false),
            });
        let failed_path = self.node_live_path(b::and(path.clone(), state.failed.clone()));
        if failed_path.as_bool() != Some(false) {
            self.throw_source_on_path(failed_path, retry_exception);
        }
        let first_use = self.node_live_path(b::and(path.clone(), b::not(state.started.clone())));
        if {
            normalizer_feedback::expect_condition(first_use.as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:589:12");
            true
        } {
            // Mark the first use before running it so a path cannot start the
            // initializer again from within its own call.
            self.initializations.insert(
                key.to_owned(),
                Initialization {
                    started: math::normalize(b::or(state.started, first_use.clone())),
                    failed: state.failed,
                },
            );
            let before = self.realtime_throws.len();
            if let Some((result, _)) = self.node_operand(initializer, env, first_use)? {
                {
                    if !(result.ty() == Ty::Unit) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:597:17", "initialization must have no result value"), None, None);
                    }
                };
            }
            if let Some(guard) = self.realtime_throws[before..].iter().cloned().reduce(b::or) {
                let state = self
                    .initializations
                    .get_mut(key)
                    .expect_invariant("first use retains its initialization identity");
                state.failed = math::normalize(b::or(state.failed.clone(), guard));
            }
        }
        Ok(self.node_operand(body, env, path)?.map_or_else(
            || Value::Term(returns.clone(), b::lit_null()),
            |(value, _)| value,
        ))
    }

    fn conditional_value(
        &mut self,
        condition: Expr,
        env: &mut Env,
        path: Expr,
        when_true: impl FnOnce(&mut Self, &mut Env, Expr) -> Result<Value>,
        when_false: impl FnOnce(&mut Self, &mut Env, Expr) -> Result<Value>,
    ) -> Result<Value> {
        let condition = self.condition_under_path(condition, &path);
        if let Some(taken) = condition.as_bool() {
            self.branch_collapses += 1;
            return if taken {
                when_true(self, env, path)
            } else {
                when_false(self, env, path)
            };
        }
        self.branch_splits += 1;
        let mut yes_frame = env.clone();
        let mut no_frame = env.clone();
        let yes_path = b::and(path.clone(), condition.clone());
        let no_path = b::and(path, b::not(condition.clone()));
        let previous_throws = self.realtime_throws.len();
        let yes = when_true(self, &mut yes_frame, yes_path.clone())?;
        let no = when_false(self, &mut no_frame, no_path.clone())?;
        // Rejoin updates of caller slots, but not an arm's local slots.
        for (name, slot) in &mut *env {
            let when_true = yes_frame
                .get(name)
                .expect_invariant("a branch frame retains the shared lexical binding");
            let when_false = no_frame
                .get(name)
                .expect_invariant("a branch frame retains the shared lexical binding");
            if when_true != when_false {
                *slot = self.choose(condition.clone(), when_true.clone(), when_false.clone())?;
            } else if slot != when_true {
                *slot = when_true.clone();
            }
        }
        // A completely abrupt arm has no normal value. In particular its
        // unused typed placeholder must not become a null arm in PERS.
        if self.realtime_throws.len() != previous_throws {
            let yes_reaches = self.normal_path(yes_path).as_bool() != Some(false);
            let no_reaches = self.normal_path(no_path).as_bool() != Some(false);
            match (yes_reaches, no_reaches) {
                (true, false) => return Ok(yes),
                (false, true) => return Ok(no),
                _ => (),
            }
        }
        self.choose(condition, yes, no)
    }

    fn node_pair(
        &mut self,
        left: &Node,
        right: &Node,
        env: &mut Env,
        path: Expr,
    ) -> Result<Option<(Value, Value, Expr)>> {
        let Some((left, path)) = self.node_operand(left, env, path)? else {
            return Ok(None);
        };
        Ok(self
            .node_operand(right, env, path)?
            .map(|(right, path)| (left, right, path)))
    }

    fn native_primitive_equality(&mut self, left: &Expr, right: &Expr) -> Result<Expr> {
        use math::domains::source_type_guard::{boxed_primitive_parts, widened_text_content};
        use math::Primitive;
        self.budget();
        let selected = left
            .as_total_case_when()
            .map(|arms| (arms, right))
            .or_else(|| right.as_total_case_when().map(|arms| (arms, left)));
        if let Some(((arms, fallback), peer)) = selected {
            // The operands are already acquired. Compare within each
            // partition and keep its original first-match order.
            let arms = arms
                .iter()
                .map(|(guard, value)| {
                    Ok((guard.clone(), self.native_primitive_equality(value, peer)?))
                })
                .collect::<Result<Vec<_>>>()?;
            let fallback = self.native_primitive_equality(fallback, peer)?;
            return Ok(self.normalize_execution_value(b::case_when(arms, fallback)));
        }

        fn native_scalar(value: &Expr) -> Option<(Primitive, &Expr)> {
            if value.is_null() {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:710:32", None, None)
            }
            if let Some(text) = widened_text_content(value) {
                return Some((Primitive::String, text));
            }
            let (domain, scalar) = boxed_primitive_parts(value)?;
            let kind = match domain {
                // The exact integer and decimal carriers are both JS number.
                Primitive::Number | Primitive::Composite => Primitive::Number,
                Primitive::Boolean => Primitive::Boolean,
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:721:22", None, None),
            };
            Some((kind, scalar))
        }
        let invalid = || fail("native scalar comparison needs acquired primitive operands");
        let (left_kind, left) = native_scalar(left).ok_or_else(invalid)?;
        let (right_kind, right) = native_scalar(right).ok_or_else(invalid)?;
        Ok(match (left_kind, right_kind) {
            (Primitive::Number, Primitive::Number) => math::domains::decimal::binary(
                math::domains::decimal::Operator::Eq,
                left.clone(),
                right.clone(),
            ),
            (Primitive::String, Primitive::String) | (Primitive::Boolean, Primitive::Boolean) => {
                self.order_execution_comparison(BinOpKind::Eq, left.clone(), right.clone())
            }
            _ => b::lit_bool(false),
        })
    }

    fn interned_text_reference_equal(left: &Expr, right: &Expr) -> Option<Expr> {
        use math::Lit;
        if let Some((arms, fallback)) = left.as_total_case_when() {
            let arms = arms
                .iter()
                .map(|(guard, value)| {
                    Some((
                        guard.clone(),
                        Self::interned_text_reference_equal(value, right)?,
                    ))
                })
                .collect::<Option<_>>()?;
            return Some(b::case_when(
                arms,
                Self::interned_text_reference_equal(fallback, right)?,
            ));
        }
        if right.as_case_when().is_some() {
            return Self::interned_text_reference_equal(right, left);
        }
        match (left.as_lit()?, right.as_lit()?) {
            (Lit::InternedText(first), Lit::InternedText(second)) => {
                Some(b::lit_bool(first == second))
            }
            (Lit::Null, Lit::Null) => Some(b::lit_bool(true)),
            (Lit::Null, Lit::InternedText(_)) | (Lit::InternedText(_), Lit::Null) => {
                Some(b::lit_bool(false))
            }
            _ => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] literal identity comparison reached an unsupported pair",
                None,
                None,
            ),
        }
    }

    fn allocate_executable_object(
        &mut self,
        nominal: &str,
        fields: &BTreeMap<String, AdmittedConstant>,
    ) -> Result<i64> {
        {
            if !(fields
                .values()
                .all(|constant| {
                    matches!(constant.ty, Ty::Integer | Ty::Decimal | Ty::Bool | Ty::Text | Ty::Ref)
                        || (({ normalizer_feedback::expect_condition(constant.ty == Ty::UnknownInput, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:754:29"); true }) && constant.value.is_null())
                })) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:737:9", "local object layout needs closed scalar fields"), None, None); }
        };
        let id = self.heap.new_path_object().id();
        self.register_executable_allocation(id, nominal);
        self.local_object_layouts.insert(id, fields.clone());
        Ok(id)
    }

    pub(super) fn local_object_choices(
        &self,
        value: Value,
        path: Expr,
    ) -> Result<Vec<(Expr, Expr)>> {
        self.object_choices(value, path, false)
    }

    fn object_choices(&self, value: Value, path: Expr, wide: bool) -> Result<Vec<(Expr, Expr)>> {
        fn collect(
            allocated: &impl Fn(i64) -> bool,
            reference: Expr,
            path: Expr,
            choices: &mut Vec<(Expr, Expr)>,
            wide: bool,
        ) -> Result<()> {
            let path = math::normalize(path);
            if path.as_bool() == Some(false) {
                return Ok(());
            }
            if reference.is_null() {
                choices.push((path, reference));
                return Ok(());
            }
            if let Some(id) = reference.as_heap_ref() {
                (need(
                    allocated(id),
                    "reference is outside the allocated object region",
                ))
                .unwrap_or_else(|_| {
                    raise(
                        Unexpected,
                        "coverage blind spot: normalizer-engine/src/kernel_execution.rs:455:1",
                        None,
                        None,
                    )
                });
                choices.push((path, reference));
                return Ok(());
            }
            if wide
                && (math::domains::source_type_guard::widened_text_content(&reference).is_some()
                    || ({
                        normalizer_feedback::expect_condition(math::domains::source_type_guard::boxed_primitive_content(&reference)
                        .is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:798:24");
                        false
                    }))
            {
                return Ok(());
            }
            let (arms, fallback) = reference
                .as_total_case_when()
                .ok_or_else(|| fail("local object identity must be fully acquired on this path"))?;
            let mut remaining = path;
            for (condition, value) in arms {
                let part = collect(
                    allocated,
                    value.clone(),
                    b::and(remaining.clone(), condition.clone()),
                    choices,
                    wide,
                );
                if wide {
                    part?;
                } else {
                    part.unwrap_or_else(|_| {
                        raise(
                            Unexpected,
                            "coverage blind spot: normalizer-engine/src/kernel_execution.rs:469:1",
                            None,
                            None,
                        )
                    });
                }
                remaining = b::and(remaining, b::not(condition.clone()));
            }
            collect(allocated, fallback.clone(), remaining, choices, wide)
        }
        (need(
            value.ty() == Ty::Ref || ({ normalizer_feedback::expect_condition(wide, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:832:38"); true }) && value.ty() == Ty::UnknownInput,
            "local object needs an acquired reference",
        )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_execution.rs:477:1", None, None));
        let mut choices = Vec::new();
        (collect(
            &|id| {
                self.local_object_layouts.contains_key(&id)
                    || self.data_record_layouts.contains_key(&id)
                    || ({ normalizer_feedback::expect_condition(wide, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:840:24"); true }) && self.source_objects.owns(&b::heap_ref(id))
            },
            value.scalar()?,
            path,
            &mut choices,
            wide,
        )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:818:9", None, None));
        Ok(choices)
    }

    /// An access checks the acquired receiver only at the language-defined
    /// dereference point. A null check itself observes no field value.
    pub(super) fn executable_object_accesses(
        &mut self,
        value: Value,
        path: Expr,
    ) -> Result<Vec<(Expr, Expr)>> {
        let mut normal = Vec::new();
        for (guard, reference) in self.local_object_choices(value, path)? {
            let null = if reference.is_null() {
                b::lit_bool(true)
            } else {
                self.source_object_null(&reference)
            };
            let null = self.condition_under_path(null, &guard);
            if null.as_bool() != Some(false) {
                self.throw_source_on_path(
                    b::and(guard.clone(), null.clone()),
                    "java.lang.NullPointerException",
                );
            }
            let live = self.normal_path(b::and(guard, b::not(null)));
            if live.as_bool() != Some(false) {
                normal.push((live, reference));
            }
        }
        Ok(normal)
    }

    pub(super) fn checked_lexical_cell(&self, value: Value) -> Result<Expr> {
        (need(
            value.ty() == Ty::Ref,
            "lexical cell requires an acquired reference",
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_execution.rs:521:1",
                None,
                None,
            )
        });
        let reference = value.scalar()?;
        normalizer_feedback::assert_invariant!(
            reference
                .as_heap_ref()
                .is_some_and(|id| self.lexical_cells.contains(&id)),
            "source listener cells are allocated before use",
        );
        Ok(reference)
    }

    pub(super) fn checked_callback(&self, value: Value) -> Result<(Expr, Option<i64>)> {
        normalizer_feedback::assert_invariant!(
            value.ty() == Ty::Ref,
            "callback requires an acquired reference"
        );
        let reference = value.scalar()?;
        if reference.is_null() {
            return Ok((reference, None));
        }
        let id = reference
            .as_heap_ref()
            .filter(|id| self.closure_captures.contains_key(id))
            .unwrap_or_else(|| {
                normalizer_feedback::unreachable!(
                    "source callback references are allocated closures or null"
                )
            });
        Ok((reference, Some(id)))
    }

    fn execute_call_frame(
        &mut self,
        name: &str,
        function: &ExecutableFunction<'_>,
        values: Vec<Value>,
        path: Expr,
    ) -> Result<Value> {
        let parent = std::mem::replace(
            &mut self.realtime_completion,
            realtime_state::Completion::Continue,
        );
        let result = self.execute_ir_body(name, function, values, path.clone());
        let child = std::mem::replace(&mut self.realtime_completion, parent);
        let resumed = child.resume_after_normal_return();
        if !matches!(resumed, realtime_state::Completion::Continue) {
            // The callee's result is relative to its call domain; a throw
            // in an unselected expression arm cannot end the caller.
            let caller_domain = b::and(
                self.action_path.clone(),
                self.realtime_completion.continuing_guard(),
            );
            // Do not subtract the child's newly thrown paths from the
            // caller's domain. Those are exactly the paths being joined.
            let entered = if b::path_implies(&caller_domain, &path) {
                b::lit_bool(true)
            } else {
                path
            };
            self.realtime_completion = self
                .realtime_completion
                .replace_continue(resumed.on_call_domain(entered));
        }
        result
    }

    fn node_arithmetic(
        &mut self,
        op: Arithmetic,
        left: &Node,
        right: &Node,
        env: &mut Env,
        path: Expr,
    ) -> Result<Value> {
        let Some((left, right, path)) = self.node_pair(left, right, env, path)? else {
            return Ok(Value::Term(Ty::Integer, b::lit_null()));
        };
        {
            if !(left.ty() == Ty::Integer
                && ({
                    normalizer_feedback::expect_condition(right.ty() == Ty::Integer, true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:942:44");
                    true
                }))
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:948:9", "exact arithmetic requires business numbers"), None, None);
            }
        };
        self.arithmetic_with_integer_floors(op, left, right, &path)
    }

    fn quotient_on_acquired_integers(
        &mut self,
        left: Value,
        right: Value,
        normal: Expr,
        remainder: bool,
        zero_exception: &str,
    ) -> Result<Value> {
        {
            if !(({
                normalizer_feedback::expect_condition(left.ty() == Ty::Integer, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:976:13");
                true
            }) && ({
                normalizer_feedback::expect_condition(right.ty() == Ty::Integer, true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:954:211");
                true
            })) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:963:9", "division and remainder require integer operands"), None, None);
            }
        };
        let (left, right) = (
            math::normalize(left.scalar()?),
            math::normalize(right.scalar()?),
        );
        let zero = self.condition_under_path(b::eq(right.clone(), b::lit_int(0)), &normal);
        if zero.as_bool() != Some(false) {
            // Record completion before using nonzero arithmetic laws.
            self.throw_source_on_path(b::and(normal, zero.clone()), zero_exception);
        }
        if zero.as_bool() == Some(true) {
            return Ok(Value::Term(Ty::Integer, b::lit_null()));
        }
        if left == right {
            return Ok(Value::Term(Ty::Integer, b::lit_int(i64::from(!remainder))));
        }
        let result = if remainder {
            math::domains::integer_quotient::remainder_on_nonzero_path(left, right)
        } else {
            math::domains::integer_quotient::on_nonzero_path(left, right)
        };
        Ok(Value::Term(Ty::Integer, result))
    }

    fn data_record_id(&self, reference: &Expr) -> Result<i64> {
        let id = reference
            .as_heap_ref()
            .ok_or_else(|| fail("data record identity is not acquired"))?;
        (need(
            self.data_record_layouts.contains_key(&id),
            "expected a private data-record allocation",
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_execution.rs:648:1",
                None,
                None,
            )
        });
        Ok(id)
    }

    fn read_source_field_choices<'b>(
        &mut self,
        choices: impl ExactSizeIterator<Item = (&'b Expr, &'b Expr, &'b str)>,
        expected: &Ty,
        type_mismatch: impl FnOnce() -> String,
    ) -> Result<Expr> {
        let mut terms = Vec::with_capacity(choices.len());
        for (guard, reference, field) in choices {
            let observed = self.read_guarded_source_scalar(reference, field, guard)?;
            if observed.ty() != *expected {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1022:43", None, None)
            }
            terms.push((guard.clone(), observed.scalar()?));
        }
        let fallback = terms.pop().map_or_else(b::lit_null, |(_, value)| value);
        let value = if terms.is_empty() {
            fallback
        } else {
            b::case_when(terms, fallback)
        };
        Ok(self.normalize_execution_value(value))
    }

    fn active_data_record_fields(
        &self,
        reference: &Expr,
        selected: Expr,
    ) -> Result<impl Iterator<Item = (Expr, &DataFields)>> {
        let id = self.data_record_id(reference)?;
        Ok(self.data_record_layouts[&id]
            .iter()
            .filter_map(move |(domain, fields)| {
                let live = math::normalize(b::and(selected.clone(), domain.clone()));
                (live.as_bool() != Some(false)).then_some((live, fields))
            }))
    }

    fn data_record_choices(&self, record: Value, path: Expr) -> Result<Vec<(Expr, &DataFields)>> {
        let mut choices = Vec::new();
        for (selected, reference) in self.local_object_choices(record, path)? {
            choices.extend(self.active_data_record_fields(&reference, selected)?);
        }
        Ok(choices)
    }

    fn delete_data_field(&mut self, record: Value, name: &str, path: Expr) -> Result<()> {
        for (selected, reference) in self.local_object_choices(record, path)? {
            let id = self.data_record_id(&reference)?;
            let layouts = self
                .data_record_layouts
                .remove(&id)
                .expect_invariant("checked data record");
            let mut updated = Vec::new();
            for (domain, mut fields) in layouts {
                self.budget();
                if !fields.contains_key(name) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1068:47", None, None)
                }
                let (deleted, unchanged) = b::first_match_domains(domain, &selected);
                if deleted.as_bool() == Some(false) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1073:53", None, None)
                }
                if unchanged.as_bool() != Some(false) {
                    updated.push((unchanged, fields.clone()));
                }
                fields.remove(name);
                updated.push((deleted, fields));
            }
            self.data_record_layouts.insert(id, updated);
        }
        Ok(())
    }

    fn data_spread_choices(&self, source: Value, active: Expr) -> Result<Vec<(Expr, DataFields)>> {
        let fields = match source.ty() {
            Ty::Tuple(_) | Ty::Vector(_) => Self::fixed_tuple_fields(source)?
                .into_iter()
                .enumerate()
                .map(|(index, field)| (index.to_string(), field))
                .collect(),
            Ty::Record(members) => members
                .keys()
                .map(|name| {
                    need(!members.is_optional(name),
                        "a spread of optional input fields needs a presence-aware source projection")?;
                    let value = self.read_checked_field(source.clone(), name)?;
                    let field = AdmittedConstant {
                        ty: value.ty(),
                        value: value.scalar()?,
                    };
                    Ok((name.clone(), field))
                })
                .collect::<Result<_>>()?,
            Ty::Ref => {
                return Ok(self
                    .data_record_choices(source, active)?
                    .into_iter()
                    .map(|(guard, fields)| (guard, fields.clone()))
                    .collect());
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1117:18", None, None),
        };
        Ok(vec![(active, fields)])
    }

    fn allocate_data_record(&mut self, fields: DataFields, nominal: &str) -> Expr {
        let id = self.heap.new_path_object().id();
        self.data_record_layouts
            .insert(id, vec![(b::lit_bool(true), fields)]);
        self.register_executable_allocation(id, nominal);
        b::heap_ref(id)
    }

    fn read_data_field(
        &mut self,
        record: Value,
        name: &str,
        path: Expr,
        default: Option<(&Node, &mut Env)>,
    ) -> Result<Value> {
        let mut values = Vec::new();
        for (selected, reference) in self.local_object_choices(record, path.clone())? {
            if let Some(layout) = reference
                .as_heap_ref()
                .and_then(|id| self.local_object_layouts.get(&id))
            {
                let value = if layout.contains_key(name) {
                    self.read_guarded_source_scalar(&reference, name, &selected)?
                } else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1145:24", None, None)
                };
                values.push((selected, value));
                continue;
            }
            for (guard, fields) in self.active_data_record_fields(&reference, selected)? {
                let value = fields.get(name).map_or_else(
                    || Value::Term(Ty::Unit, b::lit_null()),
                    |field| Value::Term(field.ty.clone(), field.value.clone()),
                );
                values.push((guard, value));
            }
        }
        if let Some((fallback, env)) = default {
            let mut missing = b::lit_bool(false);
            values.retain(|(guard, value)| {
                if value.ty() == Ty::Unit {
                    missing = b::or(missing.clone(), guard.clone());
                    return false;
                }
                true
            });
            if let Some((value, live)) = self.node_operand(fallback, env, missing)? {
                values.push((live, value));
            } else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1146:13", None, None)
            }
        }
        let Some((_, mut value)) = values.pop() else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1172:54", None, None)
        };
        for (guard, alternative) in values.into_iter().rev() {
            let condition = self.condition_under_path(guard, &path);
            value = if condition.as_bool() == Some(true) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1177:58", None, None)
            } else {
                self.choose(condition, alternative, value)?
            };
        }
        Ok(value)
    }

    fn read_computed_data_field(
        &mut self,
        record: &Value,
        key: &Expr,
        path: Expr,
    ) -> Result<Value> {
        let Some((arms, fallback)) = key.as_total_case_when() else {
            let key = data_key_text(key)?;
            return match record {
                Value::Term(Ty::Record(_), _) => {
                    self.read_acquired_record_field(record.clone(), key, path)
                }
                _ => self.read_data_field(record.clone(), key, path, None),
            };
        };
        let mut remaining = path;
        let mut fields = Vec::with_capacity(arms.len() + 1);
        for (test, selected) in arms {
            let guard = self.condition_under_path(test.clone(), &remaining);
            let (selected_path, rest) = b::first_match_domains(remaining, &guard);
            if {
                normalizer_feedback::expect_condition(selected_path.as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1199:16");
                true
            } {
                self.budget();
                fields.push((
                    guard,
                    self.read_computed_data_field(record, selected, selected_path)?,
                ));
            }
            remaining = rest;
            if remaining.as_bool() == Some(false) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1207:51", None, None)
            }
        }
        if {
            normalizer_feedback::expect_condition(remaining.as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1211:12");
            true
        } {
            fields.push((
                b::lit_bool(true),
                self.read_computed_data_field(record, fallback, remaining)?,
            ));
        }
        let Some((_, mut value)) = fields.pop() else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1217:54", None, None)
        };
        for (guard, selected) in fields.into_iter().rev() {
            value = self.choose(guard, selected, value)?;
        }
        Ok(value)
    }

    fn typed_record_field_presence(record: Expr, key: &str) -> Expr {
        let record = match math::domains::composite::input_name(&record) {
            Some(name) => b::param(name, ScalarSymbolType::OpaqueReference),
            None => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] typed record field presence has no named record source",
                None,
                None,
            ),
        };
        math::domains::composite::field_presence(record, key)
    }

    fn read_acquired_record_field(
        &mut self,
        acquired: Value,
        name: &str,
        path: Expr,
    ) -> Result<Value> {
        fn is_source_reference(value: &Expr) -> bool {
            value.as_heap_ref().is_some()
                || ({ normalizer_feedback::expect_condition(value.is_null(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1234:20"); false })
                || value.as_total_case_when().is_some_and(|(arms, fallback)| {
                    ({ normalizer_feedback::expect_condition(is_source_reference(fallback), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1236:21"); false })
                        && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1237:28", None, None)
                })
        }

        if let Value::Term(Ty::Record(fields), reference) = &acquired {
            if fields.is_optional(name) {
                let present = Self::typed_record_field_presence(reference.clone(), name);
                need(
                    self.condition_under_path(present, &path).as_bool() == Some(true),
                    "a record's optional key must be present before projecting its value",
                )?;
            }
            if is_source_reference(reference) {
                let ty = fields
                    .get(name)
                    .ok_or_else(|| fail("unknown record field"))?;
                let source_type = if matches!(ty, Ty::Record(_)) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1244:66", None, None)
                } else {
                    ty
                };
                let receiver = Value::Term(Ty::Ref, reference.clone());
                let choices = self.executable_object_accesses(receiver, path)?;
                let reads = choices
                    .iter()
                    .map(|(guard, reference)| (guard, reference, name));
                let value = self.read_source_field_choices(reads, source_type, || { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1252:83", None, None) })?;
                return Ok(Value::Term(ty.clone(), value));
            }
        }
        self.read_checked_field(acquired, name)
    }

    fn read_checked_field(&self, acquired: Value, name: &str) -> Result<Value> {
        if let Value::Term(Ty::Record(fields), expr) = &acquired {
            if let Some((arms, fallback)) = expr.as_total_case_when() {
                let project = |record: &Expr| {
                    self.read_checked_field(Value::Term(acquired.ty(), record.clone()), name)?
                        .scalar()
                };
                let arms = arms
                    .iter()
                    .map(|(guard, record)| Ok((guard.clone(), project(record)?)))
                    .collect::<Result<_>>()?;
                let ty = fields
                    .get(name)
                    .ok_or_else(|| fail("unknown record field"))?
                    .clone();
                return Ok(Value::Term(ty, b::case_when(arms, project(fallback)?)));
            }
            if let Some(input) = math::domains::composite::input_name(expr) {
                let domain = self
                    .entry_context
                    .source_parameter_field_type(input, name)
                    .unwrap_or_else(|| {
                        normalizer_feedback::unreachable!(
                            "an acquired record parameter field has its checked source domain"
                        )
                    });
                if fields.get(name) == Some(&Ty::NullableDecimal)
                    && ({
                        normalizer_feedback::expect_condition(domain == "number?", true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1287:70");
                        true
                    })
                {
                    let field = format!("{input}.{name}");
                    let nullable = b::param(&field, ScalarSymbolType::OpaqueReference);
                    let number = b::param(&field, ScalarSymbolType::ExactDecimal);
                    let boxed = math::domains::source_type_guard::box_primitive(
                        number,
                        math::Primitive::Composite,
                    );
                    return Ok(Value::Term(
                        Ty::NullableDecimal,
                        b::case_when(vec![(b::eq(nullable, b::lit_null()), b::lit_null())], boxed),
                    ));
                }
                // A checked scalar leaf of P has a public
                // parameter path, as in the Java source route.
                let sort = match (fields.get(name), domain) {
                    (Some(Ty::Integer), "number") => {
                        normalizer_feedback::unreachable!(
                            "a source record parameter uses decimal numeric fields"
                        )
                    }
                    (Some(Ty::Decimal), "number") => Some(ScalarSymbolType::ExactDecimal),
                    (Some(Ty::Bool), "bool") => Some(ScalarSymbolType::Boolean),
                    (Some(Ty::Text), "text") => Some(ScalarSymbolType::Text),
                    (Some(Ty::Text), "text?") => Some(ScalarSymbolType::NullableText),
                    (Some(Ty::Union(_)), _) => Some(ScalarSymbolType::TypedUnion),
                    (Some(record @ Ty::Record(_)), _) => {
                        return Ok(Value::Term(
                            record.clone(),
                            math::domains::composite::input(&format!("{input}.{name}")),
                        ))
                    }
                    _ => None,
                };
                if let Some(sort) = sort {
                    return Ok(Value::Term(
                        fields
                            .get(name)
                            .expect_invariant("an admitted record type provides the declared field")
                            .clone(),
                        b::param(&format!("{input}.{name}"), sort),
                    ));
                }
            }
        }
        if name == "length" && matches!(&acquired, Value::Term(Ty::Vector(_), _)) {
            let input = acquired.scalar()?;
            Ok(Value::Term(
                Ty::Integer,
                math::domains::composite::certified_vector_length(input),
            ))
        } else {
            values::field(acquired, name)
        }
    }

    fn vector_predicate_value(
        &mut self,
        predicate: &Node,
        slots: (&str, &str),
        element: Expr,
        position: Expr,
        env: &Env,
        path: Expr,
    ) -> Result<Expr> {
        let mut scope = env.clone();
        scope.insert(slots.0.into(), Value::Term(Ty::Decimal, element));
        scope.insert(slots.1.into(), Value::Term(Ty::Decimal, position));
        let Some((value, _)) = self.node_operand(predicate, &mut scope, path)? else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1352:85", None, None)
        };
        need(
            value.ty() == Ty::Bool,
            "vector every requires a Boolean predicate",
        )?;
        value.scalar()
    }

    fn vector_every(
        &mut self,
        vector: &Expr,
        offset: Expr,
        slots: (&str, &str),
        predicate: &Node,
        env: &Env,
        path: Expr,
    ) -> Result<Expr> {
        use math::domains::composite::{
            certified_vector_length, vector_concat_operands, vector_length_is, vector_number_at,
        };
        if let Some((left, right)) = vector_concat_operands(vector) {
            let first =
                self.vector_every(left, offset.clone(), slots, predicate, env, path.clone())?;
            let remaining = math::normalize(b::and(path, first.clone()));
            if remaining.as_bool() == Some(false) {
                return Ok(first);
            }
            let right_offset =
                math::normalize(b::add(offset, certified_vector_length(left.clone())));
            let rest = self.vector_every(right, right_offset, slots, predicate, env, remaining)?;
            return Ok(math::normalize(b::and(first, rest)));
        }
        if let Some(items) = vector.as_array_lit() {
            let mut result = b::lit_bool(true);
            for (index, element) in items.iter().enumerate() {
                let active = math::normalize(b::and(path.clone(), result.clone()));
                if active.as_bool() == Some(false) {
                    break;
                }
                let position = math::normalize(b::add(offset.clone(), b::lit_integer(index)));
                let value = self.vector_predicate_value(
                    predicate,
                    slots,
                    element.clone(),
                    position,
                    env,
                    active,
                )?;
                result = math::normalize(b::and(result, value));
            }
            return Ok(result);
        }
        let length = certified_vector_length(vector.clone());
        let empty = math::normalize(b::eq(length.clone(), b::lit_int(0)));
        if b::path_implies(&path, &empty) {
            return Ok(b::lit_bool(true));
        }
        let index = b::acquired_integer_row(slots.1);
        let domain = math::normalize(b::and(
            path.clone(),
            b::and(
                b::ge(index.clone(), b::lit_int(0)),
                b::lt(index.clone(), length.clone()),
            ),
        ));
        let element = vector_number_at(vector, &index, &domain)
            .ok_or_else(|| fail("vector every needs a symbolic element over its index domain"))?;
        let position = math::normalize(b::add(offset.clone(), index));
        let value =
            self.vector_predicate_value(predicate, slots, element, position, env, domain.clone())?;
        if b::path_implies(&domain, &value) {
            Ok(b::lit_bool(true))
        } else if b::path_implies(&domain, &math::normalize(b::not(value))) {
            Ok(empty)
        } else if ({
            if vector_length_is(&length, &path, 1) {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFN kernel_execution:1590:19:1590:54:F",
                    None,
                    None,
                )
            }
        }) {
            // Exactly one member is present, so no uniform symbolic result
            // is needed. The callback still sees the original segment offset.
            let item = vector_number_at(vector, &b::lit_int(0), &path)
                .ok_or_else(|| fail("a singleton vector needs its only numeric position"))?;
            self.vector_predicate_value(predicate, slots, item, offset, env, path)
        } else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN kernel_execution:1596:16:1600:10:L",
                None,
                None,
            )
        }
    }

    fn invoke_acquired_closure(
        &mut self,
        reference: Expr,
        actuals: &[Value],
        returns: &Ty,
        missing: &str,
        path: Expr,
    ) -> Result<Value> {
        if let Some((arms, fallback)) = reference.as_total_case_when() {
            let mut remaining = path;
            let mut choices = Vec::with_capacity(arms.len() + 1);
            let cases = arms
                .iter()
                .map(|(test, value)| (Some(test), value))
                .chain(std::iter::once((None, fallback)));
            for (test, value) in cases {
                self.budget();
                let (guard, next) = match test {
                    Some(test) => b::first_match_domains(remaining, test),
                    None => (remaining, b::lit_bool(false)),
                };
                remaining = next;
                let guard = self.normal_path(guard);
                if guard.as_bool() == Some(false) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1440:51", None, None)
                }
                let value = self.invoke_acquired_closure(
                    value.clone(),
                    actuals,
                    returns,
                    missing,
                    guard.clone(),
                )?;
                if {
                    normalizer_feedback::expect_condition(self.normal_path(guard.clone()).as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1444:20");
                    true
                } {
                    choices.push((guard, value));
                }
            }
            let Some((_, mut result)) = choices.pop() else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1448:60", None, None)
            };
            for (guard, value) in choices.into_iter().rev() {
                result = self.choose(guard, value, result)?;
            }
            return Ok(result);
        }
        let Some(id) = self.checked_callback(Value::Term(Ty::Ref, reference))?.1 else {
            normalizer_feedback::assert_invariant!(
                self.project.type_only_exception(missing),
                "missing closure exception must be declared"
            );
            self.throw_source_on_path(path, missing);
            return Ok(Value::Term(returns.clone(), b::lit_null()));
        };
        let CheckedClosure {
            name,
            function,
            mut captures,
            ..
        } = self
            .closure_captures
            .get(&id)
            .expect_invariant("a checked callback retains its registered closure")
            .clone();
        captures.extend_from_slice(actuals);
        normalizer_feedback::assert_invariant!(
            function.signature.returns == *returns,
            "callback result disagrees with its call site"
        );
        self.execute_call_frame(name, function, captures, path)
    }

    fn call_optional_closure(
        &mut self,
        reference: Expr,
        arguments: &[normalizer_ir::carrier::CallPart],
        fallback: &Node,
        returns: &Ty,
        env: &mut Env,
        path: Expr,
    ) -> Result<Value> {
        // node_operand admits the initial live path; recursive calls retain
        // that path or use an arm screened by observe before entering here.
        if let Some(([(guard, present), rest @ ..], default)) = reference.as_total_case_when() {
            self.budget();
            // Observe an acquired reference selection. The factory and earlier
            // acquisitions have already run, and the original guard is not
            // re-evaluated. Only the actual arm can acquire call arguments.
            let guard = self.condition_under_path(guard.clone(), &path);
            let alternate = || {
                if rest.is_empty() {
                    default.clone()
                } else {
                    b::case_when(rest.to_vec(), default.clone())
                }
            };
            if let Some(taken) = guard.as_bool() {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1498:50", None, None)
            }
            self.branch_splits += 1;
            let mut observe = |reference, path: Expr| -> Result<Option<Value>> {
                let path = self.normal_path(path);
                if path.as_bool() == Some(false) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1507:50", None, None)
                }
                let value = (self.call_optional_closure(
                    reference,
                    arguments,
                    fallback,
                    returns,
                    &mut env.clone(),
                    path.clone(),
                ))
                .unwrap_or_else(|_| {
                    raise(
                        Unexpected,
                        "coverage blind spot: normalizer-engine/src/kernel_execution.rs:786:1",
                        None,
                        None,
                    )
                });
                Ok((self.normal_path(path).as_bool() != Some(false)).then_some(value))
            };
            let yes = observe(present.clone(), b::and(path.clone(), guard.clone()))?;
            let no = observe(alternate(), b::and(path, b::not(guard.clone())))?;
            return match (yes, no) {
                (Some(yes), Some(no)) => self.choose(guard, yes, no),
                (Some(value), None) | (None, Some(value)) => Ok(value),
                (None, None) => Ok(Value::Term(returns.clone(), b::lit_null())),
            };
        }
        let Some(id) = self.checked_callback(Value::Term(Ty::Ref, reference))?.1 else {
            return self.node(fallback, env, path);
        };
        let CheckedClosure {
            name,
            function,
            mut captures,
            unused_tail,
        } = self
            .closure_captures
            .get(&id)
            .expect_invariant("a checked callback retains its registered closure")
            .clone();
        let formals = &function.signature.parameters[captures.len()..];
        let Some((actuals, path)) =
            self.call_arguments(arguments, env, path, Some((formals, unused_tail)))?
        else {
            return Ok(Value::Term(returns.clone(), b::lit_null()));
        };
        captures.extend(actuals);
        let nullable_decimal =
            function.signature.returns == Ty::UnknownInput && *returns == Ty::Decimal;
        normalizer_feedback::assert_invariant!(
            function.signature.returns == *returns || nullable_decimal,
            "optional callback return disagrees with its binding"
        );
        let result = self.execute_call_frame(name, function, captures, path.clone())?;
        if nullable_decimal {
            return self.decimal_null_fallback(result, fallback, env, path);
        }
        Ok(result)
    }

    fn decimal_null_fallback(
        &mut self,
        value: Value,
        fallback: &Node,
        env: &mut Env,
        path: Expr,
    ) -> Result<Value> {
        // A thrown call does not produce a nullish value.
        let path = self.node_live_path(path);
        if path.as_bool() == Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1570:42", None, None)
        }
        let value = value.scalar()?;
        let missing = self.nullable_decimal_is_missing(&value);
        self.conditional_value(
            missing,
            env,
            path,
            |engine, frame, active| engine.node(fallback, frame, active),
            |engine, _, active| {
                Ok(Value::Term(
                    Ty::Decimal,
                    engine.unboxed_payload(&value, active)?,
                ))
            },
        )
    }

    fn nullable_decimal_is_missing(&self, value: &Expr) -> Expr {
        Self::selected_value_condition(value, &|value| {
            if self.nullable_decimal_parameter(value).is_some() {
                b::eq(value.clone(), b::lit_null())
            } else {
                b::lit_bool(value.is_null())
            }
        })
    }

    fn nullable_decimal_parameter<'p>(&self, value: &'p Expr) -> Option<&'p str> {
        let SymVarOrigin::Parameter {
            name,
            primitive_type,
        } = value.as_sym_var()?
        else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] scalar extraction did not bind an input",
                None,
                None,
            );
        };
        (({
            if primitive_type == "opaque_reference" {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB kernel_execution:1797:10:1797:46:F",
                    None,
                    None,
                )
            }
        }) && self.entry_context.parameter_type(name) == Some("number?"))
        .then_some(name)
    }

    fn selected_value_condition(value: &Expr, test: &impl Fn(&Expr) -> Expr) -> Expr {
        let Some((arms, fallback)) = value.as_total_case_when() else {
            return test(value);
        };
        let mut matched = b::lit_bool(false);
        let mut remaining = b::lit_bool(true);
        for (guard, arm) in arms {
            let (selected, next) = b::first_match_domains(remaining, guard);
            matched = b::or(
                matched,
                b::and(selected, Self::selected_value_condition(arm, test)),
            );
            remaining = next;
        }
        b::or(
            matched,
            b::and(remaining, Self::selected_value_condition(fallback, test)),
        )
    }

    fn record_presence(&self, value: &Expr) -> Expr {
        Self::selected_value_condition(value, &|record| {
            if let Some(name) = math::domains::composite::input_name(record) {
                let nullable = self
                    .entry_context
                    .source_parameter_domain(name)
                    .is_some_and(|domain| domain.ends_with('?'));
                if {
                    normalizer_feedback::expect_condition(nullable, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1616:20");
                    true
                } {
                    return b::ne(
                        b::param(name, ScalarSymbolType::OpaqueReference),
                        b::lit_null(),
                    );
                }
            } else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1535:13", None, None)
            }
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1620:13", None, None)
        })
    }

    fn record_reference(&mut self, value: &Expr) -> Result<Expr> {
        self.budget();
        if value.is_null() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1626:28", None, None)
        }
        if let Some((arms, fallback)) = value.as_total_case_when() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1629:68", None, None)
        }

        // The declared input and its field path carry identity. The
        // structural record's content projection supplies no alias proof.
        if math::domains::composite::field_projection(value).is_some() {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1642:94",
                None,
                None,
            );
        }
        let name = math::domains::composite::input_name(value)
            .ok_or_else(|| fail("record reference comparison requires an acquired input identity"))?
            .to_owned();
        let declared = self
            .entry_context
            .source_parameter_domain(&name)
            .and_then(|domain| {
                self.entry_context
                    .nominal_fields(domain.trim_end_matches('?'))
            });
        {
            if !(declared.is_some()) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1568:9", "record reference comparison requires a declared input record"), None, None);
            }
        };
        Ok(b::param(name, ScalarSymbolType::OpaqueReference))
    }

    fn fixed_tuple_fields(value: Value) -> Result<Vec<AdmittedConstant>> {
        let ty = value.ty();
        if !matches!(ty, Ty::Tuple(_) | Ty::Vector(_)) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1665:56", None, None)
        }
        let array = value.scalar()?;
        let items = array
            .as_array_lit()
            .ok_or_else(|| fail("spread needs exact tuple slots"))?;
        let types = match ty {
            Ty::Tuple(types) => types,
            Ty::Vector(item) if matches!(*item, Ty::Integer | Ty::Decimal) => vec![*item; items.len()],
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1675:18", None, None),
        };
        normalizer_feedback::assert_invariant!(
            types.len() == items.len(),
            "tuple slots have acquired types"
        );
        Ok(types
            .into_iter()
            .zip(items.iter().cloned())
            .map(|(ty, value)| AdmittedConstant { ty, value })
            .collect())
    }

    fn acquired_tuple_position(&mut self, tuple: &Expr, index: usize) -> Result<Expr> {
        self.budget();
        if let Some((arms, fallback)) = tuple.as_total_case_when() {
            let projected = arms
                .iter()
                .map(|(guard, value)| {
                    Ok((guard.clone(), self.acquired_tuple_position(value, index)?))
                })
                .collect::<Result<_>>()?;
            return Ok(b::case_when(
                projected,
                self.acquired_tuple_position(fallback, index)?,
            ));
        }
        tuple
            .as_array_lit()
            .and_then(|items| items.get(index))
            .cloned()
            .ok_or_else(|| fail("fixed tuple access requires an acquired position that is present"))
    }

    fn call_arguments(
        &mut self,
        parts: &[normalizer_ir::carrier::CallPart],
        env: &mut Env,
        mut path: Expr,
        closure: Option<(&[normalizer_ir::executable::Parameter<Ty>], usize)>,
    ) -> Result<Option<(Vec<Value>, Expr)>> {
        use normalizer_ir::carrier::CallPart;
        let mut values = Vec::new();
        let mut text_spread_start = None;
        for part in parts {
            let node = match part {
                CallPart::Value { value }
                | CallPart::Spread { value }
                | CallPart::SpreadText { value }
                | CallPart::Discard { value } => value,
            };
            let Some((value, live)) = self.node_operand(node, env, path)? else {
                return Ok(None);
            };
            path = live;
            match part {
                CallPart::Value { .. } => values.push(value),
                CallPart::Spread { .. } => {
                    for item in Self::fixed_tuple_fields(value)? {
                        values.push(Value::Term(item.ty, item.value));
                    }
                }
                CallPart::SpreadText { .. } => {
                    {
                        if !(({
                            normalizer_feedback::expect_condition(value.ty() == Ty::Text, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1718:25");
                            true
                        }) && ({
                            normalizer_feedback::expect_condition(!value.scalar()?.is_null(), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1612:222");
                            true
                        })) {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1627:21", "text spread requires acquired non-null text"), None, None);
                        }
                    };
                    let (formals, unused) = closure
                        .ok_or_else(|| fail("text spread requires a checked optional closure"))?;
                    {
                        if !(*text_spread_start.get_or_insert(values.len())
                            >= formals.len() - unused)
                        {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1633:21", "text spread reaches a read formal without a closed iterator projection"), None, None);
                        }
                    };
                }
                CallPart::Discard { .. } => {}
            }
        }
        if let Some(start) = text_spread_start {
            // The source still evaluated every operand on the selected call
            // path. None of the positions filled by the text or later
            // arguments is read, so no iterator elements enter the frame.
            let (formals, _) =
                closure.expect_invariant("a checked text spread retains its closure");
            values.truncate(start.min(formals.len()));
            values.extend(
                formals[values.len()..]
                    .iter()
                    .map(|formal| Value::UnreadArgument(formal.ty.clone())),
            );
        }
        Ok(Some((values, path)))
    }

    fn invoke_node(
        &mut self,
        function: &str,
        args: &[Node],
        env: &mut Env,
        path: Expr,
        with_receiver: bool,
    ) -> Result<Value> {
        let program = self.executable;
        let (name, function) =
            program
                .functions
                .get_key_value(function)
                .unwrap_or_else(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1759:36", None, None) });
        let returns = &function.signature.returns;
        (need(
            function.signature.parameters.len() == args.len(),
            "executable argument count mismatch",
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_execution.rs:1674:1",
                None,
                None,
            )
        });
        let active = |this: &Self| {
            this.normal_path(math::normalize(b::and(
                path.clone(),
                this.realtime_completion.continuing_guard(),
            )))
        };
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            let path = active(self);
            if path.as_bool() == Some(false) {
                return Ok(Value::Term(returns.clone(), b::lit_null()));
            }
            values.push(self.node(arg, env, path)?);
        }
        let path = active(self);
        if path.as_bool() == Some(false) {
            return Ok(Value::Term(returns.clone(), b::lit_null()));
        }
        let path = if with_receiver {
            let receiver = values
                .first()
                .unwrap_or_else(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1790:36", None, None) })
                .clone();
            self.source_call_receiver_domain(receiver, path)?
        } else {
            path
        };
        if path.as_bool() == Some(false) {
            Ok(Value::Term(returns.clone(), b::lit_null()))
        } else {
            self.execute_call_frame(name, function, values, path)
        }
    }

    fn source_call_receiver_domain(&mut self, receiver: Value, path: Expr) -> Result<Expr> {
        let live = self.executable_object_accesses(receiver, path)?;
        Ok(math::normalize(
            live.into_iter()
                .fold(b::lit_bool(false), |domain, (guard, _)| {
                    b::or(domain, guard)
                }),
        ))
    }

    fn node_inner(&mut self, n: &Node, env: &mut Env, path: Expr) -> Result<Value> {
        match n {
            Node::UnavailableCall {
                location,
                target,
                returns,
                operands,
                check_object_receiver,
            } => {
                let unreachable = || Ok(Value::Term(returns.clone(), b::lit_null()));
                let mut active = self.node_live_path(path);
                if active.as_bool() == Some(false) {
                    return unreachable();
                }
                let (receiver, arguments) = if *check_object_receiver {
                    let (operand, arguments) = operands.split_first()
                        .expect_invariant("a checked instance call carries its receiver");
                    let Some((receiver, continuing)) = self.node_operand(operand, env, active)? else {
                        return unreachable();
                    };
                    active = continuing;
                    (Some(receiver), arguments)
                } else {
                    (None, operands.as_slice())
                };
                for operand in arguments {
                    let Some((_, continuing)) = self.node_operand(operand, env, active)? else {
                        return unreachable();
                    };
                    active = continuing;
                }
                if let Some(receiver) = receiver {
                    let enters_body = if receiver.ty() == Ty::Text {
                        let null = self.text_null_condition(receiver.scalar()?, false);
                        self.throw_source_on_path(
                            b::and(active.clone(), null.clone()),
                            "java.lang.NullPointerException",
                        );
                        self.node_live_path(b::and(active, b::not(null)))
                    } else {
                        self.source_call_receiver_domain(receiver, active)?
                    };
                    if enters_body.as_bool() == Some(false) {
                        return unreachable();
                    }
                }
                crate::preprocess::out_of_source(location, target)
            }
            Node::TextMapEmpty => Ok(Value::LocalTextMap(self.source_text_maps.allocate())),
            Node::TextMapNull => Ok(Value::LocalTextMap(Default::default())),
            Node::TextMapAccess { binding, key, value, store } => {
                // Capture the actual receiver identity before evaluating the
                // arguments, and check its null partition only at invocation.
                let Some(Value::LocalTextMap(receiver)) = env.get(binding).cloned() else {
                    normalizer_feedback::unreachable!("admission binds an initialized local text map")
                };
                let stopped = || Ok(Value::Term(Ty::Text, b::lit_null()));
                let Some((key, path)) = self.node_operand(key, env, path)? else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] ordered map key evaluation did not complete", None, None);
                };
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    return stopped();
                };
                let present = receiver.reference_present();
                self.throw_source_on_path(
                    b::and(path.clone(), b::not(present.clone())),
                    "java.lang.NullPointerException",
                );
                let path = self.node_live_path(b::and(path, present));
                if path.as_bool() == Some(false) {
                    return stopped();
                }
                let key = key.scalar()?;
                let value = value.scalar()?;
                let fallback = if *store { b::lit_null() } else { value.clone() };
                let mut result = fallback.clone();
                for (id, domain) in receiver.receivers() {
                    let selected = self.condition_under_path(domain.clone(), &path);
                    if selected.as_bool() == Some(false) {
                        continue;
                    }
                    let acquired = self.source_text_maps.get_or(id, &key, fallback.clone());
                    if *store {
                        self.source_text_maps.put(id, key.clone(),
                            math::normalize(b::and(path.clone(), selected.clone())), value.clone());
                    }
                    result = source_map::select(selected, acquired, result);
                }
                Ok(Value::Term(Ty::Text, result))
            }
            Node::ReadInitializingStaticInteger { owner, field } => Ok(Value::Term(
                Ty::Integer,
                self.initializing_static_integers.get(&(owner.clone(), field.clone()))
                    .cloned().unwrap_or_else(|| b::lit_int(0)),
            )),
            Node::ReadClock => Ok(self.observe_clock(path)),
            Node::ExactNumericTruth { digits, .. } => Ok(Value::Term(
                Ty::Bool,
                b::lit_bool(digits.bytes().any(|digit| digit != b'0')),
            )),

            Node::ReadState { path: fields } => self.read_declared_state(fields, &path),
            Node::StateHasField { path: fields } => self.declared_state_presence(fields, &path),
            Node::ObserveTuple(observation) => self.observe_tuple(observation, env, path),
            Node::OrderedTextMap { entries } => {
                let acquired_text = |name: &str| {
                    let value = env.get(name).ok_or_else(|| fail("unbound readonly Map entry"))?;
                    need(value.ty() == Ty::Text, "readonly Map entry requires acquired text")?;
                    value.scalar()
                };
                let read_text = |source: &OrderedMapSource| match source {
                    OrderedMapSource::Literal { text } => Ok(text.to_expression()),
                    OrderedMapSource::Parameter { name } => acquired_text(name),
                };
                let acquired = entries
                    .iter()
                    .map(|entry| {
                        let key = match &entry.key {
                            OrderedMapKey::Literal(text) => text.to_expression(),
                            OrderedMapKey::Acquired(source) => read_text(source)?,
                        };
                        let value = read_text(&entry.source)?;
                        let presence_value = match &entry.presence {
                            Some(OrderedMapPresence::Always) => None,
                            Some(OrderedMapPresence::WhenNonNull { name }) => {
                                Some(acquired_text(name)?)
                            }
                            None => Some(value.clone()),
                        };
                        Ok((key, value, presence_value))
                    })
                    .collect::<Result<Vec<_>>>()?;
                let map = math::domains::composite::lifted_ordered_text_map(&acquired)
                    .unwrap_or_else(|limit| normalizer_feedback::capacity(limit));
                Ok(Value::Term(Ty::OrderedTextMap, map))
            }
            Node::TextEqual { left, right } => {
                let Some((left, right, _)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                let a = math::text_content(&left.scalar()?);
                let z = math::text_content(&right.scalar()?);
                normalizer_feedback::assert_invariant!(
                    if (left.ty() == Ty::Text || ({ normalizer_feedback::expect_condition(a.is_null(), false, "coverage blind spot: edde73a59:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1781:50"); false })) {
                        if !(right.ty() == Ty::Text) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: edde73a59:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1782:54", None, None) }
                        true
                    } else {
                        false
                    },
                    "source text comparison operands are text or null",
                );
                let equal = match (a.is_null(), z.is_null()) {
                    (true, false) => self.text_null_condition(z, false),
                    (false, true) => self.text_null_condition(a, false),
                    _ => math::domains::text::equal_literal_choice(&a, &z)
                        .unwrap_or_else(|| self.order_execution_comparison(BinOpKind::Eq, a, z)),
                };
                Ok(Value::Term(Ty::Bool, equal))
            }
            Node::TextConcat { left, right } => {
                let Some((left, right, _)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(Ty::Text, b::lit_null()));
                };
                let a = math::text_content(&left.scalar()?);
                let z = math::text_content(&right.scalar()?);
                normalizer_feedback::assert_invariant!(
                    if if left.ty() == Ty::Text && ({ normalizer_feedback::expect_condition(right.ty() == Ty::Text, true, "coverage blind spot: edde73a59:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1810:52"); true }) {
                        normalizer_feedback::expect_condition(
                            !a.is_null(),
                            true,
                            "unobserved condition R260",
                        );
                        true
                    } else {
                        false
                    } {
                        normalizer_feedback::expect_condition(
                            !z.is_null(),
                            true,
                            "unobserved condition R261",
                        );
                        true
                    } else {
                        false
                    },
                    "native text concatenation requires two non-null text values"
                );
                Ok(Value::Term(
                    Ty::Text,
                    self.normalize_execution_value(math::domains::text::concat_acquired(a, z)),
                ))
            }
            Node::TextFromInteger { value } => {
                let Some((value, _)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1956:82", None, None) };
                need(value.ty() == Ty::Integer, "decimal string conversion requires an integer")?;
                Ok(Value::Term(Ty::Text, math::domains::text::from_integer(value.scalar()?)))
            }
            Node::TextFromDecimal { value } => {
                let Some((value, _)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1963:82", None, None) };
                { if !(value.ty() == Ty::Decimal) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1864:17", "native numeric text conversion requires an exact number"), None, None); } };
                Ok(Value::Term(
                    Ty::Text,
                    math::domains::text::from_decimal(value.scalar()?),
                ))
            }
            Node::TextFromDisplayedDecimal { value } => {
                let Some((value, active)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Text, b::lit_null()));
                };
                let missing_display = || {
                    crate::preprocess::required(
                        "NORM-PROJECT",
                        self.selected_entry.id,
                        "native decimal display is not established on each live text conversion path",
                        "保留原有取得顺序和数值，并在实际转文本处补齐小数显示规则。",
                    )
                };
                let Value::DisplayedDecimal { display, .. } = value else {
                    return Err(missing_display());
                };
                if self.condition_under_path(display.acquired_on, &active).as_bool() != Some(true) {
                    return Err(missing_display());
                }
                Ok(Value::Term(Ty::Text, project_normal_return(display.text, &active)))
            }
            Node::AssertPresentText { value } => {
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Text, b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Text,
                    "the narrowed value must be acquired text"
                );
                fn present(value: &Expr, path: Expr) -> bool {
                    let path = math::normalize(path);
                    if path.as_bool() == Some(false) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1998:54", None, None) }
                    if intrinsically_present_text(value) {
                        return true;
                    }
                    if let Some(input) = math::domains::text::trim_input(value) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2004:81", None, None) }
                    if value.as_lit().is_some() {
                        return false;
                    }
                    if let Some((arms, fallback)) = value.as_total_case_when() {
                        let mut remaining = path;
                        for (test, part) in arms {
                            if !present(part, b::and(remaining.clone(), test.clone())) {
                                return false;
                            }
                            remaining = b::and(remaining, b::not(test.clone()));
                        }
                        return present(fallback, remaining);
                    }
                    b::path_implies(&path, &math::normalize(b::ne(value.clone(), b::lit_null())))
                }
                need(
                    present(&value.scalar()?, path),
                    "non-null text result needs a proved present value",
                )?;
                Ok(value)
            }
            Node::TextConcatDisplayingNull { left, right } => {
                let Some((left, right, path)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(Ty::Text, b::lit_null()));
                };
                { if !(({ normalizer_feedback::expect_condition(left.ty() == Ty::Text, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2033:21"); true }) && ({ normalizer_feedback::expect_condition(right.ty() == Ty::Text, true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1895:217"); true })) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:1922:17", "text concatenation needs native text values"), None, None); } };
                fn display_text_arms(value: &Expr, display_leaf: &impl Fn(&Expr) -> Expr) -> Expr {
                    if value.is_null() {
                        return b::lit_str("null");
                    }
                    if intrinsically_present_text(value) {
                        return value.clone();
                    }
                    let Some((arms, fallback)) = value.as_total_case_when() else {
                        return display_leaf(value);
                    };
                    let displayed = arms
                        .iter()
                        .map(|(guard, arm)| (guard.clone(), display_text_arms(arm, display_leaf)))
                        .collect();
                    b::case_when(displayed, display_text_arms(fallback, display_leaf))
                }
                let display_leaf = |value: &Expr| {
                    let present = self.condition_under_path(
                        self.text_null_condition(value.clone(), true),
                        &path,
                    );
                    b::case_when(vec![(present, value.clone())], b::lit_str("null"))
                };
                Ok(Value::Term(
                    Ty::Text,
                    self.normalize_execution_value(math::domains::text::concat_acquired(
                        display_text_arms(&math::text_content(&left.scalar()?), &display_leaf),
                        display_text_arms(&math::text_content(&right.scalar()?), &display_leaf),
                    )),
                ))
            }
            Node::TextNullTest { value, different } => {
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Text,
                    "null test needs an acquired text value"
                );
                let test = self.text_null_condition(value.scalar()?, *different);
                Ok(Value::Term(
                    Ty::Bool,
                    self.condition_under_path(test, &path),
                ))
            }
            Node::TrimText { value } => {
                let Some((text, _)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2082:81", None, None) };
                {
                    if !(text.ty() == Ty::Text) {
                        normalizer_feedback::expect_condition(
                            text.scalar().is_ok_and(|value| value.is_null()),
                            true,
                            "unobserved condition R267",
                        );
                    }
                };
                Ok(Value::Term(Ty::Text, math::domains::text::trim(text.scalar()?)))
            }
            Node::TextUtf16Length { value } => {
                let Some((value, path)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2097:85", None, None) };
                need(value.ty() == Ty::Text, "native text length requires acquired text")?;
                let text = value.scalar()?;
                need(!text.is_null(), "native text length requires non-null text")?;
                Ok(Value::Term(Ty::Integer, math::domains::text::utf16_length(text, &path)))
            }
            Node::TextNullFallback { value, fallback } => {
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Text, b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Text,
                    "nullish text selection requires a text operand"
                );
                let condition = self.text_null_condition(value.scalar()?, false);
                self.conditional_value(
                    condition,
                    env,
                    path,
                    |engine, frame, active| {
                        let value = engine.node(fallback, frame, active)?;
                        normalizer_feedback::assert_invariant!(
                            value.ty() == Ty::Text,
                            "nullish text selection requires a text fallback"
                        );
                        Ok(value)
                    },
                    |_, _, _| Ok(value),
                )
            }
            Node::NarrowNullableDecimal { value } => {
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] nullable decimal operand evaluation did not complete", None, None);
                };
                need(
                    matches!(value.ty(), Ty::NullableDecimal | Ty::UnknownInput),
                    "narrowing requires an acquired nullable number",
                )?;
                let value = value.scalar()?;
                let present = self.condition_under_path(
                    b::not(self.nullable_decimal_is_missing(&value)),
                    &path,
                );
                need(present.as_bool() == Some(true), "nullable number must first be proved present")?;
                Ok(Value::Term(Ty::Decimal, self.unboxed_payload(&value, path)?))
            }
            Node::DecimalNullFallback { value, fallback } => {
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Decimal, b::lit_null()));
                };
                need(
                    matches!(value.ty(), Ty::NullableDecimal | Ty::UnknownInput),
                    "nullish decimal selection requires a nullable number",
                )?;
                self.decimal_null_fallback(value, fallback, env, path)
            }
            Node::DefaultTextIfBlank { value, fallback } => {
                let Some((text, fallback, _)) = self.node_pair(value, fallback, env, path)? else {
                    return Ok(Value::Term(Ty::Text, b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    {
                        if !(text.ty() == Ty::Text) {
                            normalizer_feedback::expect_condition(
                                text.scalar().is_ok_and(|value| value.is_null()),
                                true,
                                "unobserved condition R268",
                            );
                        }
                        fallback.ty() == Ty::Text
                    },
                    "standard defaultIfBlank requires text operands"
                );
                Ok(Value::Term(
                    Ty::Text,
                    math::domains::text::default_if_blank(text.scalar()?, fallback.scalar()?),
                ))
            }
            Node::AsWideValue { value } => {
                let Some((value, _)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::UnknownInput, b::lit_null()));
                };
                let scalar = value.scalar()?;
                if value.ty() == Ty::Text && !scalar.is_null() {
                    let wide = math::domains::source_type_guard::widened_text(scalar);
                    return Ok(Value::Term(Ty::UnknownInput, wide));
                }
                let ty = value.ty();
                if ty == Ty::Undefined {
                    return Ok(Value::Term(Ty::UnknownInput, scalar));
                }
                if matches!(ty, Ty::Integer | Ty::Decimal | Ty::Bool) {
                    let primitive = super::values::primitive_value(&ty)?;
                    let wide = math::domains::source_type_guard::box_primitive(scalar, primitive);
                    return Ok(Value::Term(Ty::UnknownInput, wide));
                }
                normalizer_feedback::assert_invariant!(
                    scalar.is_null() || ({ normalizer_feedback::expect_condition(ty == Ty::Ref, true, "coverage blind spot: edde73a59:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2028:41"); true }),
                    "source wide conversion preserves references and null",
                );
                Ok(Value::Term(Ty::UnknownInput, scalar))
            }
            Node::AsWideArrayReference { value, nominal } => {
                let Some((array, _)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2183:82", None, None) };
                Ok(Value::Term(
                    Ty::UnknownInput,
                    self.wide_array_reference(array, nominal)?,
                ))
            }
            Node::UnboxScalar { value, scalar } => {
                let ty = scalar.result();
                let Some((value, path)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2193:85", None, None) };
                need(value.ty() == Ty::UnknownInput, "unboxing requires an acquired boxed value")?;
                let reference = value.scalar()?;
                let missing = self.source_reference_equality(reference.clone(), b::lit_null(), false)?;
                let missing = self.condition_under_path(missing, &path);
                self.throw_source_on_path(b::and(path.clone(), missing.clone()), "java.lang.NullPointerException");
                let present = self.node_live_path(path);
                let result = self.unboxed_payload(&reference, present)?;
                Ok(Value::Term(ty, result))
            }
            Node::NominalTypeTest { value, accepted }
            | Node::NominalTypeProjection { value, accepted } => {
                let projection = matches!(n, Node::NominalTypeProjection { .. });
                let returns = if projection { Ty::Ref } else { Ty::Bool };
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(returns, b::lit_null()));
                };
                let wide = value.ty() == Ty::UnknownInput;
                let choices = self.object_choices(value, path.clone(), wide)?;
                let mut matching = b::lit_bool(false);
                let mut selected = Vec::new();
                for (guard, reference) in choices {
                    if !reference.is_null()
                        && self
                            .source_objects
                            .nominal_owner(&reference)
                            .is_some_and(|nominal| accepted.contains(nominal))
                    {
                        let null = self.source_object_null(&reference);
                        let live = b::and(guard, b::not(null));
                        matching = b::or(matching, live.clone());
                        if projection {
                            selected.push((live, reference));
                        }
                    }
                }
                let predicate = self.condition_under_path(matching, &path);
                if projection {
                    { if !(predicate.as_bool() == Some(true)) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2113:21", "nominal projection requires a matching acquired reference"), None, None); } };
                    let (_, fallback) = selected
                        .pop()
                        .expect_invariant("a matching reference was acquired");
                    Ok(Value::Term(
                        Ty::Ref,
                        self.normalize_execution_value(b::case_when(selected, fallback)),
                    ))
                } else {
                    Ok(Value::Term(Ty::Bool, predicate))
                }
            }
            Node::ReferencePresent { value } => {
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                if let Value::LocalTextMap(map) = &value {
                    return Ok(Value::Term(Ty::Bool, map.reference_present()));
                }
                let scalar = value.scalar()?;
                let test = match value.ty() {
                    Ty::UnknownInput
                        if scalar.has_heap_ref()
                            || ({ normalizer_feedback::expect_condition(math::domains::source_type_guard::widened_text_content(&scalar).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2259:32"); false })
                            || ({ normalizer_feedback::expect_condition(math::domains::source_type_guard::boxed_primitive_content(&scalar).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2260:32"); false })
                            || ({ normalizer_feedback::expect_condition(self.source_objects.has_complete_reference_partition(&scalar), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2261:32"); false }) =>
                    {
                        self.source_reference_equality(scalar, b::lit_null(), true)?
                    }
                    Ty::Text | Ty::UnknownInput => b::ne(scalar, b::lit_null()),
                    Ty::NullableDecimal => b::not(self.nullable_decimal_is_missing(&scalar)),
                    Ty::Ref => self.source_reference_equality(scalar, b::lit_null(), true)?,
                    Ty::Record(_) => self.record_presence(&scalar),
                    _ => normalizer_feedback::unreachable!(
                        "source presence test has a reference-like operand"
                    ),
                };
                Ok(Value::Term(
                    Ty::Bool,
                    self.condition_under_path(test, &path),
                ))
            }
            Node::WideTextEqual { value, text } => {
                let Some((value, text, path)) = self.node_pair(value, text, env, path)?
                else {
                    normalizer_feedback::unreachable!(
                        "native wide-text comparison has acquired inputs on a live path"
                    );
                };
                let value = value.scalar()?;
                let content = math::domains::source_type_guard::widened_text_content(&value);
                let test = b::eq(content.cloned().unwrap_or(value), text.scalar()?);
                Ok(Value::Term(
                    Ty::Bool,
                    self.condition_under_path(test, &path),
                ))
            }
            Node::NativePrimitiveEqual { left, right } => {
                let Some((left, right, path)) = self.node_pair(left, right, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2293:94", None, None) };
                let equal = self.native_primitive_equality(&left.scalar()?, &right.scalar()?)?;
                Ok(Value::Term(Ty::Bool, self.condition_under_path(equal, &path)))
            }
            Node::NativeTypeTagTest { name, tag } => {
                let value = env.get(name).ok_or_else(|| fail("unbound native type-test input"))?;
                let tag = tag.to_expression();
                let scalar = value.scalar()?;
                let guard = if value.ty() == Ty::Text && tag == b::lit_str("string") {
                    acquired_nullable_text_tag(&scalar)
                } else {
                    need(value.ty() == Ty::UnknownInput, "native type tag requires an acquired unknown input")?;
                    math::domains::source_type_guard::has_native_type(scalar, tag)
                };
                Ok(Value::Term(Ty::Bool, self.condition_under_path(guard, &path)))
            }
            Node::CheckedWideTextCast { value } => {
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Text, b::lit_null()));
                };
                let (mismatch, text) = self.checked_wide_text_cast(value.scalar()?)?;
                self.throw_source_on_path(
                    b::and(path, mismatch),
                    crate::exception_catalog::JAVA_CAST_TYPE_MISMATCH,
                );
                Ok(Value::Term(Ty::Text, text))
            }
            Node::WideTextTest { value } | Node::WideTextProjection { value } => {
                let projection = matches!(n, Node::WideTextProjection { .. });
                let returns = if projection { Ty::Text } else { Ty::Bool };
                let Some((value, path)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(returns, b::lit_null()));
                };
                let (guard, text) = self.acquired_text_pattern(value.clone())?;
                let predicate = self.condition_under_path(guard, &path);
                if projection {
                    if predicate.as_bool() != Some(true) {
                        if let Some(peer) =
                            native_text_equality_peer(&value.scalar()?, &self.normal_path(path))
                        {
                            return Ok(Value::Term(Ty::Text, peer));
                        } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2193:25", None, None) }
                    }
                    (need(
                        predicate.as_bool() == Some(true),
                        "typed text projection needs the acquired matching type guard",
                    )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_execution.rs:1209:1", None, None));
                    Ok(text)
                } else {
                    Ok(Value::Term(Ty::Bool, predicate))
                }
            }
            Node::ThrowUnknownInput { name } => {
                normalizer_feedback::assert_invariant!(
                    path.as_bool() == Some(true),
                    "unconditional throw must own the entry domain"
                );
                let Some(Value::Term(Ty::UnknownInput, value)) = env.get(name) else {
                    normalizer_feedback::unreachable!(
                        "the native throw carries the checked entry parameter"
                    );
                };
                self.realtime_completion =
                    realtime_state::Completion::ThrowValue(realtime_state::DirectThrow {
                        value: value.clone(),
                        ty: Ty::UnknownInput,
                    });
                Ok(Value::Term(Ty::Unit, b::lit_null()))
            }

            Node::VectorNumberAt { vector, index } => {
                let Some((vector, index, active)) = self.node_pair(vector, index, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2345:100", None, None) };
                need(({ normalizer_feedback::expect_condition(vector.ty() == Ty::Vector(Box::new(Ty::Decimal)), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2348:22"); true })
                        && matches!(index.ty(), Ty::Integer | Ty::Decimal),
                    "numeric vector projection requires an acquired numeric vector and index")?;
                let item = math::domains::composite::vector_number_at(
                    &vector.scalar()?, &index.scalar()?, &active,
                ).ok_or_else(|| fail("numeric vector position needs an acquired, in-bounds integer index"))?;
                Ok(Value::Term(Ty::Decimal, item))
            }
            Node::SameNumber { left, right } => {
                let Some((left, right, active)) = self.node_pair(left, right, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2357:96", None, None) };
                need(({ normalizer_feedback::expect_condition(left.ty() == Ty::Decimal, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2360:22"); true }) && right.ty() == Ty::Decimal,
                    "numeric SameValue requires two acquired numbers")?;
                let (left, right) = (left.scalar()?, right.scalar()?);
                normalizer_feedback::expect_condition(
                    left == right,
                    true,
                    "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2363:20",
                );
                normalizer_feedback::expect_condition(
                    math::domains::composite::vector_index_operands(&left)
                        .is_some_and(|(vector, _)| math::domains::composite::input_name(vector).is_some()),
                    true,
                    "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2363:37",
                );
                // Two reads of the same acquired input position also agree
                // when its host representation carries signed zero.
                Ok(Value::Term(Ty::Bool, b::lit_bool(true)))
            }
            Node::VectorEvery { vector, item, index, predicate } => {
                let Some((vector, active)) = self.node_operand(vector, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2381:89", None, None) };
                need(({ normalizer_feedback::expect_condition(vector.ty() == Ty::Vector(Box::new(Ty::Decimal)), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2384:22"); true })
                        && normalizer_ir::carrier::numeric_vector_predicate(predicate),
                    "numeric vector every requires a pure predicate over acquired numbers")?;
                let result = self.vector_every(
                    &vector.scalar()?, b::lit_int(0), (item, index), predicate, env, active,
                )?;
                Ok(Value::Term(Ty::Bool, result))
            }
            Node::VectorConcat { parts } => {
                let ty = Ty::Vector(Box::new(Ty::Decimal));
                let mut active = path;
                let mut vectors = Vec::with_capacity(parts.len());
                for part in parts {
                    let Some((value, continuing)) = self.node_operand(part, env, active)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2397:96", None, None) };
                    need(value.ty() == ty, "numeric vector spread needs an acquired numeric vector")?;
                    active = continuing;
                    vectors.push(value.scalar()?);
                }
                Ok(Value::Term(ty, math::domains::composite::concatenate_number_vectors(vectors)))
            }

            Node::NumberVector { items } | Node::FixedTuple { items } => {
                let numeric = matches!(n, Node::NumberVector { .. });
                let mut types = Vec::new();
                let mut values = Vec::with_capacity(items.len());
                let mut active = path;
                for item in items {
                    let Some((value, continuing)) = self.node_operand(item, env, active)? else {
                        return Ok(Value::Term(
                            Ty::Vector(Box::new(Ty::Decimal)),
                            b::lit_null(),
                        ));
                    };
                    if numeric {
                        normalizer_feedback::assert_invariant!(
                            value.ty() == Ty::Decimal,
                            "readonly Vector literal requires exact business numbers"
                        );
                    } else {
                        types.push(value.ty());
                    }
                    active = continuing;
                    values.push(value.scalar()?);
                }
                if numeric {
                    values::number_vector(values)
                } else {
                    Ok(Value::Term(Ty::Tuple(types), b::array_lit(values)))
                }
            }
            Node::TupleAt { value, index } => {
                let Some((tuple, _)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Unit, b::lit_null()));
                };
                let Ty::Tuple(types) = tuple.ty() else {
                    return Err(fail("fixed tuple access requires an acquired positional tuple"));
                };
                let member_type = types
                    .get(*index)
                    .ok_or_else(|| fail("fixed tuple index exceeds its acquired type shape"))?
                    .clone();
                let member = self.acquired_tuple_position(&tuple.scalar()?, *index)?;
                Ok(Value::Term(member_type, self.normalize_execution_value(member)))
            }
            Node::Undefined => Ok(Value::Term(Ty::Undefined, b::lit_undefined())),
            Node::IsUndefined { value } => {
                let Some((value, active)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                let condition = match value.ty() {
                    Ty::Undefined => b::lit_bool(true),
                    Ty::Union(types) if ({ if types.contains(&Ty::Undefined) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB kernel_execution:2711:41:2711:71:F", None, None) } }) => {
                        self.undefined_guard(&value.scalar()?)
                    }
                    Ty::UnknownInput => self.undefined_guard(&value.scalar()?),
                    _ => b::lit_bool(false),
                };
                Ok(Value::Term(Ty::Bool, self.condition_under_path(condition, &active)))
            }
            Node::NarrowDefined { value, returns } => {
                let (returns, domain) = match returns {
                    DefinedScalar::Decimal => (Ty::Decimal, ScalarSymbolType::ExactDecimal),
                    DefinedScalar::Bool => (Ty::Bool, ScalarSymbolType::Boolean),
                    DefinedScalar::Text => (Ty::Text, ScalarSymbolType::Text),
                };
                // IsUndefined tests the captured value before splitting. A
                // subsequent Var read may project that value using the live
                // path; keep the original partition as proof evidence.
                let captured = match value.as_ref() {
                    Node::Var { name } => match env.get(name) {
                        Some(Value::Term(Ty::Union(_), term))
                            if term.as_total_case_when().is_some() => Some(term.clone()),
                        _ => None,
                    },
                    _ => None,
                };
                let Some((value, active)) = self.node_operand(value, env, path)? else {
                    { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN kernel_execution:2759:21:2759:67:L", None, None) };
                };
                let ty = value.ty();
                let Ty::Union(types) = ty else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] defined member narrowing has no admitted union", None, None);
                };
                if types.len() != 2 {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB kernel_execution:2727:22:2727:38:F",
                        None,
                        None,
                    );
                }
                if !types.contains(&Ty::Undefined) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "defined-member narrowing reached a union without undefined",
                        None,
                        None,
                    );
                }
                need(
                    types.contains(&returns),
                    "defined-member narrowing must preserve the remaining declared type",
                )?;
                let term = value.scalar()?;
                let undefined = self.undefined_guard(&term);
                let defined = self.condition_under_path(b::not(undefined), &active);
                let proved = defined.as_bool() == Some(true) || captured.as_ref().is_some_and(|original| {
                    let undefined = self.undefined_guard(original);
                    self.condition_under_path(b::not(undefined), &active).as_bool() == Some(true)
                        || self.prove_defined_partition(original, &active, b::lit_bool(true))
                });
                need(proved, "defined-member narrowing requires an active proof")?;
                let term = self.defined_value(&term)
                    .expect_invariant("the active domain proves a defined value");
                // Retain the actual acquisition or parameter identity while
                // granting the scalar solver the proved type on this arm.
                let term = match term.as_sym_var() {
                    Some(SymVarOrigin::Parameter { name, .. }) => b::param(name, domain),
                    Some(SymVarOrigin::External { binding_id, path, .. }) => {
                        b::sym_e_path(*binding_id, path.clone(), domain)
                    }
                    _ => term,
                };
                Ok(Value::Term(returns, term))
            }
            Node::DataRecord { parts, nominal } => {
                use normalizer_ir::carrier::DataPart;
                let mut layouts = vec![(b::lit_bool(true), BTreeMap::new())];
                let mut active = path;
                for part in parts {
                    match part {
                        DataPart::Field { name, value } => {
                            let Some((value, path)) = self.node_operand(value, env, active)? else {
                                return Ok(Value::Term(Ty::Ref, b::lit_null()));
                            };
                            active = path;
                            let field = AdmittedConstant {
                                ty: value.ty(),
                                value: value.scalar()?,
                            };
                            for (_, fields) in &mut layouts {
                                fields.insert(name.clone(), field.clone());
                            }
                        }
                        DataPart::Spread { value, except } => {
                            let Some((source, path)) = self.node_operand(value, env, active)? else {
                                return Ok(Value::Term(Ty::Ref, b::lit_null()));
                            };
                            active = path;
                            let choices = self.data_spread_choices(source, active.clone())?;
                            let mut combined = Vec::new();
                            for (guard, fields) in layouts {
                                for (selected, copy) in &choices {
                                    self.budget();
                                    let on_path =
                                        math::normalize(b::and(guard.clone(), selected.clone()));
                                    if on_path.as_bool() == Some(false) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2476:73", None, None) }
                                    let mut fields = fields.clone();
                                    fields.extend(
                                        copy.iter()
                                            .filter(|(name, _)| !except.contains(name))
                                            .map(|(name, field)| (name.clone(), field.clone())),
                                    );
                                    combined.push((on_path, fields));
                                }
                            }
                            layouts = combined;
                        }
                    }
                }
                let nominal = nominal.as_deref().unwrap_or("<structural-data-record>");
                let mut references = layouts
                    .into_iter()
                    .filter_map(|(guard, fields)| {
                        let guard = self.condition_under_path(guard, &active);
                        (guard.as_bool() != Some(false))
                            .then(|| (guard, self.allocate_data_record(fields, nominal)))
                    })
                    .collect::<Vec<_>>();
                let selected = references
                    .pop()
                    .map(|(_, fallback)| b::case_when(references, fallback));
                Ok(Value::Term(Ty::Ref, selected.unwrap_or_else(b::lit_null)))
            }
            Node::FieldAt { value, key } => {
                let Some((record, key, path)) = self.node_pair(value, key, env, path)? else {
                    return Ok(Value::Term(Ty::Unit, b::lit_null()));
                };
                need(key.ty() == Ty::Text, "computed data field requires an acquired text key")?;
                self.read_computed_data_field(&record, &key.scalar()?, path)
            }
            Node::DeleteDataField { value, key } => {
                let Some((record, key, path)) = self.node_pair(value, key, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2514:93", None, None) };
                let key = data_key(&key)?;
                self.delete_data_field(record, &key, path)?;
                Ok(Value::Term(Ty::Bool, b::lit_bool(true)))
            }
            Node::HasDataField { key, value } => {
                let Some((key, record, path)) = self.node_pair(key, value, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                let key = data_key(&key)?;
                if let Ty::Record(fields) = record.ty() {
                    let present = if fields.is_optional(&key) {
                        Self::typed_record_field_presence(record.scalar()?, &key)
                    } else {
                        need(fields.contains_key(&key), "input record presence requires a declared field")?;
                        b::lit_bool(true)
                    };
                    return Ok(Value::Term(Ty::Bool, self.condition_under_path(present, &path)));
                }
                let mut present = b::lit_bool(false);
                for (selected, reference) in self.local_object_choices(record, path.clone())? {
                    if let Some(field) =
                        self.borrowed_optional_field_presence(&reference, &key, &selected)?
                    {
                        // An ordinary borrowed root is already selected across
                        // the caller's live path. Only retain a selector that
                        // actually distinguishes it from other live choices.
                        let field = if self.condition_under_path(selected.clone(), &path).as_bool()
                            == Some(true)
                        {
                            field
                        } else {
                            b::and(selected, field)
                        };
                        present = b::or(present, field);
                        continue;
                    }
                    for (guard, fields) in self.active_data_record_fields(&reference, selected)? {
                        if fields.contains_key(&key) {
                            present = b::or(present, guard);
                        }
                    }
                }
                Ok(Value::Term(
                    Ty::Bool,
                    self.condition_under_path(present, &path),
                ))
            }
            Node::Field { value, name } => {
                let Some((acquired, active)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Unit, b::lit_null()));
                };
                if acquired.ty() == Ty::Ref {
                    self.read_data_field(acquired, name, active, None)
                } else {
                    self.read_acquired_record_field(acquired, name, active)
                }
            }
            Node::FieldWithDefault {
                value,
                name,
                fallback,
            } => {
                let Some((acquired, active)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2554:90", None, None) };
                if acquired.ty() == Ty::Ref {
                    self.read_data_field(acquired, name, active, Some((fallback, env)))
                } else {
                    self.read_acquired_record_field(acquired, name, active)
                }
            }
            Node::Settled { returns, steps } => {
                self.action_scope(returns, steps.as_slice(), env, path)
            }
            Node::Action { returns, steps } => self.action_scope(returns, steps, env, path),
            Node::Add { left, right } => {
                self.node_arithmetic(Arithmetic::Add, left, right, env, path)
            }
            Node::Sub { left, right } => {
                self.node_arithmetic(Arithmetic::Sub, left, right, env, path)
            }
            Node::Mul { left, right } => {
                self.node_arithmetic(Arithmetic::Mul, left, right, env, path)
            }
            Node::WidenUnion { value, alternatives } => {
                let Some((value, _)) = self.node_operand(value, env, path)? else {
                    { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN kernel_execution:2918:21:2918:91:L", None, None) };
                };
                let actual = value.ty();
                let included = match &actual {
                    Ty::Union(selected)  => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] union widening reached a previously unobserved union operand", None, None),
                    _ => alternatives.contains(&actual),
                };
                need(included, "union widening does not admit this actual value type")?;
                Ok(Value::Term(Ty::Union(alternatives.clone()), value.scalar()?))
            }
            Node::WidenInteger { value } => {
                let Some((value, _)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Decimal, b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Integer,
                    "exact widening starts with an integer"
                );
                Ok(Self::promote_native_decimal(value))
            }
            Node::ExactDecimalNegation { value } => {
                let Some((value, _)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Decimal, b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Decimal,
                    "negation requires an exact decimal"
                );
                let exact = math::domains::decimal::negate(value.scalar()?);
                Ok(match value {
                    Value::DisplayedDecimal { display, .. } => Value::DisplayedDecimal {
                        value: exact,
                        display: DecimalDisplay {
                            text: display.negated,
                            negated: display.text,
                            acquired_on: display.acquired_on,
                        },
                    },
                    _ => Value::Term(Ty::Decimal, exact),
                })
            }
            Node::DecimalToSignedInteger { value, width } => {
                let Some((value, active)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2608:87", None, None) };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Decimal,
                    "saturating integer conversion requires an acquired decimal"
                );
                let bounds = match width {
                    WordWidth::Int32 => (i64::from(i32::MIN), i64::from(i32::MAX)),
                    WordWidth::Int64 => (i64::MIN, i64::MAX),
                };
                let result = self.decimal_to_signed_integer(&value.scalar()?, active, bounds)?;
                Ok(Value::Term(Ty::Integer, self.normalize_execution_value(result)))
            }
            Node::ExactDecimalBinary {
                operator: op,
                left,
                right,
            } => {
                let Some((left, right, _)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(op.result(), b::lit_null()));
                };
                { if !(matches!(left.ty(), Ty::Integer | Ty::Decimal)
                        && matches!(right.ty(), Ty::Integer | Ty::Decimal)) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2472:17", "exact decimal operation requires two checked numbers"), None, None); } };
                Ok(Value::Term(
                    op.result(),
                    self.normalize_execution_value(math::domains::decimal::binary(
                        op.math(),
                        left.scalar()?,
                        right.scalar()?,
                    )),
                ))
            }
            Node::ExactDecimalQuotient { left, right } => {
                let Some((left, right, live)) = self.node_pair(left, right, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2645:94", None, None) };
                { if !(({ normalizer_feedback::expect_condition(left.ty() == Ty::Decimal, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2649:21"); true }) && ({ normalizer_feedback::expect_condition(right.ty() == Ty::Decimal, true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2449:220"); true })) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2488:17", "exact decimal division requires two decimal operands"), None, None); } };
                let (left, right) = (left.scalar()?, right.scalar()?);
                let quotient = self.map_acquired_decimal_cases(&left, live, &mut |engine, left, active| {
                    engine.map_acquired_decimal_cases(&right, active, &mut |engine, right, _| {
                        math::domains::decimal::divide_literals(left, right).map_err(|detail| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2655:95", None, None) })
                    })
                })?;
                Ok(Value::Term(Ty::Decimal, self.normalize_execution_value(quotient)))
            }
            Node::DecimalProduct { left, right } => {
                let Some((left, right, _)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(Ty::Decimal, b::lit_null()));
                };
                {
                    normalizer_feedback::expect_condition(
                        left.ty() == Ty::Decimal,
                        true,
                        "unobserved condition R269",
                    );
                    normalizer_feedback::expect_condition(
                        right.ty() == Ty::Decimal,
                        true,
                        "unobserved condition R270",
                    );
                };
                let value = math::domains::decimal::multiply(left.scalar()?, right.scalar()?);
                Ok(Value::Term(
                    Ty::Decimal,
                    self.normalize_execution_value(value),
                ))
            }
            Node::DecimalRound { value, scale, mode } => {
                let Some((value, scale, _)) = self.node_pair(value, scale, env, path)? else {
                    return Ok(Value::Term(Ty::Decimal, b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    {
                        normalizer_feedback::expect_condition(
                            value.ty() == Ty::Decimal,
                            true,
                            "unobserved condition R271",
                        );
                        scale.ty() == Ty::Integer
                    },
                    "round requires an exact decimal and integer scale"
                );
                let value =
                    math::domains::decimal::round_at(value.scalar()?, scale.scalar()?, *mode);
                Ok(Value::Term(
                    Ty::Decimal,
                    self.normalize_execution_value(value),
                ))
            }
            Node::AffineRecurrence {
                value,
                boundary,
                base,
                step,
                increment,
                positive_bases,
            } => {
                // The source proof binds the already acquired formal;
                // argument failures are handled before entering this frame.
                let value = self.node(value, env, path.clone())?;
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Integer,
                    "affine recurrence requires an acquired integer"
                );
                normalizer_feedback::assert_invariant!(
                    *step > 0,
                    "recurrence step must be positive"
                );
                let input = value.scalar()?;
                let mut closed = |input: &Expr, path: &Expr| -> Result<Expr> {
                    let distance =
                        math::normalize(b::sub(input.clone(), b::lit_integer(*boundary)));
                    let lower = b::lit_integer(*base);
                    let positive = self.condition_under_path(
                        b::gt(input.clone(), b::lit_integer(*boundary)),
                        path,
                    );
                    if positive.as_bool() == Some(false) {
                        return Ok(lower);
                    }
                    let (above, prices) = match positive_bases {
                        None => {
                            normalizer_feedback::assert_invariant!(
                                increment % step == 0,
                                "a uniform recurrence requires an integral slope"
                            );
                            (
                                b::add(
                                    lower.clone(),
                                    b::mul(distance.clone(), b::lit_integer(increment / step)),
                                ),
                                None,
                            )
                        }
                        Some(points) => {
                            let (value, prices) = (periodic_price(
                                distance.clone(),
                                &lower,
                                *step,
                                *increment,
                                points,
                                |point, guard| {
                                    match point {
                                        RecurrenceBase::Literal(value) => Ok(Some(b::lit_integer(*value))),
                                        RecurrenceBase::Computed(body) => {
                                            let active = math::normalize(b::and(
                                                b::and(path.clone(), positive.clone()), guard.clone(),
                                            ));
                                            if active.as_bool() == Some(false) {
                                                return Ok(None);
                                            }
                                            // The base has its own first-period formal and locals.
                                            let value = self.node(body, &mut Env::new(), active)?;
                                            Ok(Some(value.scalar()?))
                                        }
                                    }
                                },
                            )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2548:51", None, None));
                            (value, Some(prices))
                        }
                    };
                    let round_count = self.normalize_execution_value(b::case_when(
                        vec![(positive.clone(), above)], lower.clone(),
                    ));
                    let Some(prices) = prices else {
                        return Ok(round_count);
                    };
                    let order = self.execution_order(({ normalizer_feedback::expect_condition(round_count.has_heap_ref(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2789:54"); false }) || distance.has_heap_ref());
                    let flat = flat_periodic_price(
                        &distance, &lower, &positive, *step, *increment, &prices, &order,
                    );
                    Ok(flat
                        .filter(|flat| math::canonical_order_compare(flat, &round_count, &order).is_lt())
                        .unwrap_or(round_count))
                };
                // Cost each known integer on the guard that originally selected it.
                // The caller has already evaluated the argument, including its effects.
                let result = match input.as_total_case_when() {
                    Some((arms, fallback))
                        if ({ normalizer_feedback::expect_condition(fallback.as_lit().is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2801:28"); true })
                            && ({ normalizer_feedback::expect_condition(arms.iter().all(|(_, arm)| arm.as_lit().is_some()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2802:32"); true }) =>
                    {
                        let mut remaining = path.clone();
                        let mut prices = Vec::with_capacity(arms.len());
                        for (guard, arm) in arms {
                            let (selected, later) = b::first_match_domains(remaining, guard);
                            prices.push((guard.clone(), closed(arm, &selected)?));
                            remaining = later;
                        }
                        let default = closed(fallback, &remaining)?;
                        self.normalize_execution_value(b::case_when(prices, default))
                    }
                    _ => closed(&input, &path)?,
                };
                Ok(Value::Term(Ty::Integer, result))
            }
            Node::RectangularCount {
                initial,
                increment,
                bounds,
            } => {
                // Source lowering reads the acquired accumulator local on
                // the action's live path; this read cannot throw or call.
                let initial = self.node(initial, env, path.clone())?;
                normalizer_feedback::assert_invariant!(
                    initial.ty() == Ty::Integer,
                    "rectangular count requires an acquired integer base"
                );
                let initial = initial.scalar()?;
                let mut positive = b::lit_bool(true);
                let mut addition = b::lit_int(*increment);
                for (bound, inclusive) in bounds {
                    // Source lowering supplies only bound integer locals;
                    // reading them cannot change the acquired live path.
                    let bound = self.node(bound, env, path.clone())?;
                    normalizer_feedback::assert_invariant!(
                        bound.ty() == Ty::Integer,
                        "rectangular count requires an acquired integer bound"
                    );
                    let bound = bound.scalar()?;
                    let (domain, count) = if *inclusive {
                        (
                            b::ge(bound.clone(), b::lit_int(0)),
                            b::add(bound, b::lit_int(1)),
                        )
                    } else {
                        (b::gt(bound.clone(), b::lit_int(0)), bound)
                    };
                    positive = b::and(positive, domain);
                    addition = b::mul(addition, count);
                }
                let changed = self.normalize_execution_value(b::add(initial.clone(), addition));
                Ok(Value::Term(
                    Ty::Integer,
                    self.normalize_execution_value(b::case_when(
                        vec![(math::normalize(positive), changed)],
                        initial,
                    )),
                ))
            }
            Node::IntegerQuotient {
                left,
                right,
                remainder,
                zero_exception,
            } => {
                normalizer_feedback::assert_invariant!(
                    self.project.type_only_exception(zero_exception),
                    "quotient requires an admitted zero-divisor exception"
                );
                let Some((left, right, path)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(Ty::Integer, b::lit_null()));
                };
                self.quotient_on_acquired_integers(left, right, path, *remainder, zero_exception)
            }
            Node::InvokeVirtual {
                targets,
                final_targets,
                receiver,
                args,
                returns,
            } => {
                let Some((receiver, mut path)) = self.node_operand(receiver, env, path)? else {
                    return Ok(Value::Term(returns.clone(), b::lit_null()));
                };
                let mut arguments = Vec::with_capacity(args.len());
                for argument in args {
                    let Some((value, active)) = self.node_operand(argument, env, path)? else {
                        return Ok(Value::Term(returns.clone(), b::lit_null()));
                    };
                    path = active;
                    arguments.push(value);
                }
                let choices = self.executable_object_accesses(receiver, path)?;
                let program = self.executable;
                let mut results = Vec::new();
                for (guard, reference) in choices {
                    let nominal =
                        self.source_objects
                            .dispatch_owner(&reference)
                            // Finality proves the method target for an already
                            // acquired typed reference, including a borrowed one.
                            .or_else(|| self.source_objects.nominal_owner(&reference)
                                .filter(|owner| final_targets.contains(*owner)))
                            .ok_or_else::<String, _>(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2906:44", None, None) })?;
                    let target = targets.get(nominal).unwrap_or_else(|| {
                        normalizer_feedback::unreachable!(
                            "source virtual receiver has its nominal target mapping"
                        )
                    });
                    let (name, callee) =
                        program.functions.get_key_value(target).unwrap_or_else(|| {
                            normalizer_feedback::unreachable!(
                                "source virtual targets are linked executable bodies"
                            )
                        });
                    normalizer_feedback::assert_invariant!(
                        callee.signature.returns == *returns,
                        "virtual result type disagrees with declared contract"
                    );
                    let values = std::iter::once(Value::Term(Ty::Ref, reference))
                        .chain(arguments.iter().cloned())
                        .collect();
                    let value = self.execute_call_frame(name, callee, values, guard.clone())?;
                    let live = self.node_live_path(guard);
                    if live.as_bool() != Some(false) {
                        results.push((live, value));
                    }
                }
                let mut results = results.into_iter().rev();
                let Some((_, mut value)) = results.next() else {
                    return Ok(Value::Term(returns.clone(), b::lit_null()));
                };
                for (guard, other) in results {
                    value = self.choose(guard, other, value)?;
                }
                Ok(value)
            }
            Node::InvokeArguments {
                function,
                arguments,
                defaults,
            } => {
                let program = self.executable;
                let (name, function) =
                    program
                        .functions
                        .get_key_value(function)
                        .unwrap_or_else(|| {
                            normalizer_feedback::unreachable!(
                                "source call targets a linked executable body"
                            )
                        });
                let returns = &function.signature.returns;
                let Some((mut values, mut path)) = self.call_arguments(arguments, env, path, None)?
                else {
                    return Ok(Value::Term(returns.clone(), b::lit_null()));
                };
                let formals = &function.signature.parameters;
                normalizer_feedback::assert_invariant!(
                    values.len() <= formals.len(),
                    "source call expands to the checked argument count"
                );
                // Explicit undefined and an omitted argument share the
                // same source value; void is not a default operand.
                values.resize(formals.len(), Value::Term(Ty::Undefined, b::lit_undefined()));
                let mut defaults_scope = Env::new();
                for (index, (value, formal)) in values.iter_mut().zip(formals).enumerate() {
                    if value.ty() == Ty::Undefined {
                        let initializer = defaults
                            .iter()
                            .find(|(slot, _)| *slot == index)
                            .ok_or_else(|| fail("missing argument without a default"))?;
                        let Some((acquired, live)) =
                            self.node_operand(&initializer.1, &mut defaults_scope, path)?
                        else {
                            return Ok(Value::Term(returns.clone(), b::lit_null()));
                        };
                        path = live;
                        *value = acquired;
                    }
                    Self::bind_local(&mut defaults_scope, &formal.name, value.clone())?;
                }
                self.execute_call_frame(name, function, values, path)
            }
            Node::OptionalClosure {
                callee,
                arguments,
                fallback,
                returns,
            } => {
                let Some((value, path)) = self.node_operand(callee, env, path)? else {
                    return Ok(Value::Term(returns.clone(), b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Ref,
                    "callback requires an acquired reference"
                );
                self.call_optional_closure(value.scalar()?, arguments, fallback, returns, env, path)
            }
            Node::Invoke { .. } | Node::InvokeObject { .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3002:64", None, None) }
            Node::ExternalCall {
                contract,
                endpoint,
                args,
                record_arguments,
            } => {
                let typed = self.checked_ports.get(contract).unwrap_or_else(|| {
                    normalizer_feedback::unreachable!("source external call has a checked contract")
                });
                let signature = typed.declaration.parameters.clone();
                let returns = typed.completion.returns.clone();
                normalizer_feedback::assert_invariant!(
                    args.len() == signature.len(),
                    "external call has the wrong arity"
                );
                let declaration = &typed.declaration;
                normalizer_feedback::assert_invariant!(
                    declaration.effect == "sync",
                    "expected a synchronous external call"
                );
                let resolved = self
                    .entry_context
                    .bound_external_location(contract)
                    .unwrap_or_else(|| {
                        normalizer_feedback::unreachable!(
                            "source external call has a bound endpoint"
                        )
                    });
                normalizer_feedback::assert_invariant!(
                    resolved == endpoint,
                    "external endpoint disagrees with its bound declaration"
                );
                let mut values = Vec::with_capacity(args.len());
                let mut path = path;
                for (index, (arg, typ)) in args.iter().zip(signature).enumerate() {
                    let Some((value, active)) = self.node_operand(arg, env, path)? else {
                        return Ok(Value::Term(returns, b::lit_null()));
                    };
                    { if !(value.ty() == typ
                            || ({ normalizer_feedback::expect_condition(({ let condition = matches!(typ, Ty::Record(_)); if { normalizer_feedback::expect_condition(condition, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3045:84"); true } { normalizer_feedback::expect_condition(value.ty() == Ty::Ref, true, "unobserved condition R276"); } condition }), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2831:32"); true })
                                && ({ normalizer_feedback::expect_condition(record_arguments.contains_key(&index), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2832:36"); true })) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:2872:21", "external argument disagrees with its bound domain"), None, None); } };
                    values.push((value, typ));
                    path = active;
                }
                let guard = self.node_live_path(path);
                if guard.as_bool() == Some(false) {
                    return Ok(Value::Term(returns, b::lit_null()));
                }
                let mut snapshot = Vec::with_capacity(values.len());
                for (index, (value, ty)) in values.into_iter().enumerate() {
                    if let Some(binding) = record_arguments.get(&index) {
                        let Ty::Record(fields) = ty else {
                            normalizer_feedback::unreachable!(
                                "source record snapshot has a record contract"
                            );
                        };
                        normalizer_feedback::assert_invariant!(
                            value.ty() == Ty::Ref,
                            "source record snapshot arguments are acquired references"
                        );
                        let choices = self.local_object_choices(value, guard.clone())?;
                        let mut projections = Vec::with_capacity(choices.len());
                        for (active, reference) in &choices {
                            let null = self.source_object_null(reference);
                            if reference.is_null() || !b::path_implies(active, &b::not(null)) {
                                let parameter = &self.project.ports[contract].params[index].name;
                                return Err(crate::preprocess::required(
                                    "NORM-EXTERNAL-TYPE",
                                    endpoint,
                                    &format!("external parameter {parameter} requires a non-null record"),
                                    "核实端口形参的非空合同，并在调用处保留实际的空值分支。",
                                ));
                            }
                            let actual = self.source_objects.nominal_owner(reference);
                            let names = match binding {
                                RecordSnapshot::Nominal(owner) => {
                                    need(actual == Some(owner), "record snapshot requires its acquired nominal object")?;
                                    None
                                }
                                RecordSnapshot::Projected(owners) => {
                                    let names = actual.and_then(|owner| owners.get(owner)).ok_or_else(|| {
                                        let parameter = &self.project.ports[contract].params[index].name;
                                        crate::preprocess::required(
                                            "NORM-EXTERNAL-TYPE", endpoint,
                                            &format!("external parameter {parameter} lacks an immutable request projection for its acquired object"),
                                            "核实具体对象在端口交接时公开的字段和读取规则。",
                                        )
                                    })?;
                                    Some(names)
                                }
                            };
                            projections.push((active, reference, names));
                        }
                        let mut acquired_fields = Vec::with_capacity(fields.len());
                        for (field, expected) in fields.iter() {
                            let reads = projections.iter().map(|&(path, reference, names)| {
                                let name = names.map_or(field, |names| &names[field]);
                                (path, reference, name.as_str())
                            });
                            let value = self.read_source_field_choices(reads, expected, || { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3107:92", None, None) })?;
                            acquired_fields.push(value);
                        }
                        snapshot.push(b::array_lit(acquired_fields));
                    } else {
                        snapshot.push(value.scalar()?);
                    }
                }
                self.observe_sync_port(contract, contract, Some(endpoint.clone()), snapshot, guard)
            }
            Node::NewIntegerArray { values } => {
                let mut acquired = Vec::with_capacity(values.len());
                let mut path = path;
                for value in values {
                    let Some((value, live)) = self.node_operand(value, env, path)? else {
                        return Ok(Value::LocalIntArray(
                            source_arrays::LocalIntArray::Unreachable,
                        ));
                    };
                    acquired.push(value);
                    path = live;
                }
                self.source_local_array_initializer(acquired)
                    .map(Value::LocalIntArray)
            }
            Node::NewTextArray { values } => {
                let identity = self.heap.new_path_object().id();
                let ty = Ty::Seq(Box::new(Ty::Text));
                let mut path = path;
                let mut elements = Vec::with_capacity(values.len());
                for value in values {
                    let Some((value, active)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3140:91", None, None) };
                    elements.push(value);
                    path = active;
                }
                self.local_array_elements.insert(identity, elements);
                Ok(Value::Term(ty, b::heap_ref(identity)))
            }
            Node::NewIntegerMatrix { rows } => {
                let identity = self.heap.new_path_object().id();
                let ty = Ty::Seq(Box::new(Ty::Seq(Box::new(Ty::Integer))));
                let mut path = path;
                let mut acquired = Vec::with_capacity(rows.len());
                for row in rows {
                    let Some((row, active)) = self.node_operand(row, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3155:87", None, None) };
                    acquired.push(row);
                    path = active;
                }
                self.local_array_elements.insert(identity, acquired);
                Ok(Value::Term(ty, b::heap_ref(identity)))
            }
            Node::ZeroIntegerArray {
                length,
                negative_length,
            } => {
                normalizer_feedback::assert_invariant!(
                    self.project.type_only_exception(negative_length),
                    "array length failure must be declared"
                );
                let Some((length, path)) = self.node_operand(length, env, path)? else {
                    return Ok(Value::LocalIntArray(
                        source_arrays::LocalIntArray::Unreachable,
                    ));
                };
                self.allocate_integer_array(length, path, negative_length)
                    .map(Value::LocalIntArray)
            }
            Node::SumAcquiredIntegerArray {
                array,
                initial,
                offset,
            } => {
                let Some((array, initial, path)) = self.node_pair(array, initial, env, path)?
                else {
                    return Ok(Value::Term(Ty::Integer, b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    initial.ty() == Ty::Integer,
                    "array sum needs an acquired numeric initial value"
                );
                self.sum_acquired_integer_array(array, initial.scalar()?, *offset, path)
            }
            Node::InlineMatrixLength { rows } => {
                // The outer array cannot escape this length observation. Its rows
                // still evaluate in source order, including effects and failures.
                self.heap.new_path_object();
                let mut path = path;
                for row in rows {
                    let Some((_, active)) = self.node_operand(row, env, path)? else {
                        return Ok(Value::Term(Ty::Integer, b::lit_null()));
                    };
                    path = active;
                }
                Ok(Value::Term(
                    Ty::Integer,
                    b::lit_integer(math::Integer::from(rows.len())),
                ))
            }
            Node::ArrayLength { array } => {
                let Some((array, active)) = self.node_operand(array, env, path)? else {
                    return Ok(Value::Term(Ty::Integer, b::lit_null()));
                };
                let length = self.acquired_array_length(array, active.clone())?;
                Ok(Value::IntegerFloor {
                    value: self.normalize_execution_value(length),
                    evidence: IntegerFloor::Lower {
                        lower: 0.into(),
                        domain: self.node_live_path(active),
                    },
                })
            }
            Node::ArrayRead {
                array,
                index,
                out_of_bounds,
            } => {
                normalizer_feedback::assert_invariant!(
                    self.project.type_only_exception(out_of_bounds),
                    "array bounds failure must be declared"
                );
                let Some((array, index, path)) = self.node_pair(array, index, env, path)? else {
                    return Ok(Value::Term(Ty::Integer, b::lit_null()));
                };
                self.read_integer_array(array, index, path, out_of_bounds)
            }
            Node::RecordArrayField { array, index, field, returns } => {
                let Some((array, index, path)) = self.node_pair(array, index, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3239:96", None, None) };
                self.read_record_array_field(array, index, path, field, returns)
            }
            Node::AssignArrayElement {
                array,
                index,
                value,
                out_of_bounds,
            } => {
                normalizer_feedback::assert_invariant!(
                    self.project.type_only_exception(out_of_bounds),
                    "array bounds failure must be declared"
                );
                let Some((array, index, path)) = self.node_pair(array, index, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3254:96", None, None) };
                // As with a statement store, an abrupt RHS precedes a slot access failure.
                let Some((acquired, path)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3258:88", None, None) };
                self.store_integer_array(array, index, acquired.clone(), path, out_of_bounds)?;
                Ok(acquired)
            }
            Node::ArrayNullTest { array, present } => {
                let Some((array, path)) = self.node_operand(array, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                let null = Self::acquired_array_null(&array)?;
                Ok(Value::Term(
                    Ty::Bool,
                    self.condition_under_path(if *present { b::not(null) } else { null }, &path),
                ))
            }
            Node::ArrayEqual { left, right } => {
                let Some((left, right, _)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                let result = self.acquired_array_identity_eq(&left, &right)?;
                Ok(Value::Term(Ty::Bool, result))
            }
            Node::EntryReceiverReference { nominal, fields } => {
                let id = self.source_entry_receiver_id(nominal);
                self.install_assembled_fields(id, fields)?;
                Ok(Value::Term(Ty::Ref, b::heap_ref(id)))
            }
            Node::AssemblyReference {
                identity,
                nominal,
                fields,
            } => {
                let reference = self.executable_assembly_object(identity, nominal);
                let id = reference.scalar()?.as_heap_ref().unwrap_invariant();
                self.install_assembled_fields(id, fields)?;
                Ok(reference)
            }
            Node::ConstructRecord {
                nominal,
                arguments,
                field_arguments,
            } => {
                let id = self.heap.new_path_object().id();
                self.register_executable_allocation(id, nominal);
                let mut path = path;
                let mut acquired = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    let Some((value, active)) = self.node_operand(argument, env, path)? else {
                        return Ok(Value::Term(Ty::Ref, b::lit_null()));
                    };
                    path = active;
                    let ty = value.ty();
                    { if !(matches!(
                            ty,
                            Ty::Integer
                                | Ty::Decimal
                                | Ty::Bool
                                | Ty::Text
                                | Ty::Ref
                                | Ty::UnknownInput
                        ) || matches!(&ty, Ty::Seq(item) if ({ normalizer_feedback::expect_condition(**item == Ty::Text, true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3141:61"); true }))) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3128:21", "record argument requires a scalar value or an acquired object reference"), None, None); } };
                    acquired.push(AdmittedConstant {
                        ty,
                        value: value.scalar()?,
                    });
                }
                let mut layout = BTreeMap::new();
                for (field, argument) in field_arguments {
                    let Some(value) = acquired.get(*argument) else {
                        normalizer_feedback::unreachable!(
                            "record field indices refer to checked constructor arguments"
                        );
                    };
                    normalizer_feedback::assert_invariant!(
                        layout.insert(field.clone(), value.clone()).is_none(),
                        "record constructor repeats a field"
                    );
                }
                self.local_object_layouts.insert(id, layout);
                Ok(Value::Term(Ty::Ref, b::heap_ref(id)))
            }
            Node::NewObject {
                nominal,
                fields,
                initializers,
            } => {
                let id = self.allocate_executable_object(nominal, fields)?;
                let reference = Value::Term(Ty::Ref, b::heap_ref(id));
                let mut path = path;
                for (field, operand) in initializers {
                    let Some((value, active)) = self.node_operand(operand, env, path)? else {
                        return Ok(Value::Term(Ty::Ref, b::lit_null()));
                    };
                    path = active;
                    let Some(slot) = self
                        .local_object_layouts
                        .get_mut(&id)
                        .and_then(|layout| layout.get_mut(field))
                    else {
                        normalizer_feedback::unreachable!(
                            "Java lowers each initializer with its declared field"
                        );
                    };
                    normalizer_feedback::assert_invariant!(
                        value.ty() == slot.ty,
                        "initializer disagrees with its field type"
                    );
                    slot.value = value.scalar()?;
                }
                Ok(reference)
            }
            Node::Construct {
                nominal,
                fields,
                initializer,
                args,
            } => {
                let checked = self.executable;
                let Some((name, function)) = checked.functions.get_key_value(initializer) else {
                    normalizer_feedback::unreachable!(
                        "a constructor invocation carries its compiled function key"
                    );
                };
                let id = self.allocate_executable_object(nominal, fields)?;
                let reference = Value::Term(Ty::Ref, b::heap_ref(id));
                let mut values = Vec::with_capacity(args.len() + 1);
                values.push(reference.clone());
                let mut path = path;
                for arg in args {
                    let Some((value, live)) = self.node_operand(arg, env, path)? else {
                        return Ok(Value::Term(Ty::Ref, b::lit_null()));
                    };
                    values.push(value);
                    path = live;
                }
                self.execute_call_frame(name, function, values, path.clone())?;
                if self.node_live_path(path).as_bool() == Some(false) {
                    Ok(Value::Term(Ty::Ref, b::lit_null()))
                } else {
                    Ok(reference)
                }
            }
            Node::OrderedRowIndex { rows, index } => {
                let Some((rows, index, path)) = self.node_pair(rows, index, env, path)? else {
                    return Ok(Value::Term(Ty::Ref, b::lit_null()));
                };
                let Value::Rows(rows) = rows else {
                    normalizer_feedback::unreachable!(
                        "source ordered row indexing has a bound relation"
                    );
                };
                normalizer_feedback::assert_invariant!(
                    index.ty() == Ty::Integer,
                    "ordered row index must be an exact integer"
                );
                self.index_acquired_rows(rows, index.scalar()?, &path)
            }
            Node::OrderedRowPresent { row, present } => {
                let Some((row, path)) = self.node_operand(row, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                let exists = self.observe_selected_row(&row.scalar()?, path.clone(), &|reference, _| {
                    self.row_presence(reference)
                        .ok_or_else(|| fail("presence check needs the acquired row selection"))
                })?;
                Ok(Value::Term(
                    Ty::Bool,
                    self.condition_under_path(
                        if *present { exists } else { b::not(exists) },
                        &path,
                    ),
                ))
            }
            Node::OrderedRowField {
                row,
                field,
                returns,
            } => {
                let Some((row, path)) = self.node_operand(row, env, path)? else {
                    return Ok(Value::Term(returns.clone(), b::lit_null()));
                };
                let value = self.observe_selected_row(&row.scalar()?, path, &|reference, active| {
                    let projected = self
                        .read_selected_field(reference, field, active)?
                        .ok_or_else(|| fail("projection needs its acquired selected row"))?;
                    normalizer_feedback::assert_invariant!(
                        projected.ty() == *returns,
                        "selected row field has the wrong projection type"
                    );
                    projected.scalar()
                })?;
                Ok(Value::Term(returns.clone(), value))
            }
            Node::ObjectField {
                object,
                field,
                returns,
            } => {
                let Some((value, path)) = self.node_operand(object, env, path)? else {
                    return Ok(Value::Term(returns.clone(), b::lit_null()));
                };
                if self.source_objects.is_entry_receiver(&value.scalar()?) {
                    let value = self.read_declared_state(std::slice::from_ref(field), &path)?;
                    normalizer_feedback::assert_invariant!(
                        value.ty() == *returns,
                        "entry state field does not match its declared type"
                    );
                    return Ok(value);
                }
                let choices = self.executable_object_accesses(value, path)?;
                let reads = choices.iter().map(|(path, reference)| (path, reference, field.as_str()));
                let observed = self.read_source_field_choices(reads, returns, || { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3473:82", None, None) })?;
                Ok(Value::Term(returns.clone(), observed))
            }
            Node::LocalReferenceEqual {
                left,
                right,
                different,
            } => {
                let Some((left, right, path)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                let a = left.scalar()?;
                let z = right.scalar()?;
                let left_record = matches!(left.ty(), Ty::Record(_));
                let right_record = matches!(right.ty(), Ty::Record(_));
                let equal = if left_record && ({ normalizer_feedback::expect_condition(z.is_null(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3490:47"); false }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3490:59", None, None) } else if right_record && ({ normalizer_feedback::expect_condition(a.is_null(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3493:43"); false }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3493:55", None, None) } else if left.ty() == Ty::Text && ({ normalizer_feedback::expect_condition(right.ty() == Ty::Text, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3496:52"); true }) {
                    if let Some(identity) = Self::interned_text_reference_equal(&a, &z) {
                        let test = if *different { b::not(identity) } else { identity };
                        return Ok(Value::Term(Ty::Bool, self.condition_under_path(test, &path)));
                    }
                    let a = math::text_content(&a);
                    let z = math::text_content(&z);
                    let contents_match = math::domains::text::equal_literal_choice(&a, &z)
                        .unwrap_or_else(|| self.order_execution_comparison(BinOpKind::Eq, a, z));
                    // Different contents rule out a shared reference. Equal
                    // contents require a separate proof of object identity.
                    need(
                        self.condition_under_path(contents_match, &path).as_bool() == Some(false),
                        "matching text contents require a reference identity contract",
                    )?;
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] text identity compares unequal contents in an unobserved path", None, None)
                } else {
                    let a = if left_record { self.record_reference(&a)? } else { a };
                    let z = if right_record { self.record_reference(&z)? } else { z };
                    self.source_reference_equality(a, z, *different)?
                };
                Ok(Value::Term(
                    Ty::Bool,
                    self.condition_under_path(equal, &path),
                ))
            }
            Node::AssignLocal { name, value } => {
                let Some((acquired, _)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Unit, b::lit_null()));
                };
                self.assign_local_value(env, name, acquired.clone())?;
                Ok(acquired)
            }
            Node::UpdateIntegerLocal {
                name,
                delta,
                yields_new,
                storage,
            } => {
                need(matches!(delta, -1 | 1), "increment expects a unit step")?;
                let path = self.node_live_path(path);
                if path.as_bool() == Some(false) {
                    return Ok(Value::Term(Ty::Integer, b::lit_null()));
                }
                let slot = env.get_mut(name).unwrap_or_else(|| {
                    normalizer_feedback::unreachable!("a source increment has a bound local slot")
                });
                normalizer_feedback::assert_invariant!(
                    slot.ty() == Ty::Integer,
                    "increment requires an integer local slot"
                );
                let old = slot.scalar()?;
                let advanced = b::add(old.clone(), b::lit_int(*delta));
                let new = if let Some(storage) = storage {
                    let (minimum, maximum) = storage.bounds();
                    let (endpoint, wrapped) = if *delta > 0 {
                        (maximum, minimum)
                    } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3547:28", None, None) };
                    b::case_when(vec![(b::eq(old.clone(), b::lit_int(endpoint)), b::lit_int(wrapped))], advanced)
                } else {
                    advanced
                };
                let new = self.normalize_execution_value(new);
                let value = Value::Term(Ty::Integer, new.clone());
                *slot = if self.preserve_exited_slots(&self.realtime_completion) {
                    (self.choose(
                        self.realtime_completion.continuing_guard(),
                        value,
                        slot.clone(),
                    )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_execution.rs:2228:1", None, None))
                } else {
                    value
                };
                Ok(Value::Term(
                    Ty::Integer,
                    if *yields_new { new } else { old },
                ))
            }
            Node::NewCell => {
                let id = self.heap.new_path_object().id();
                self.lexical_cells.insert(id);
                Ok(Value::Term(Ty::Ref, b::heap_ref(id)))
            }
            Node::ReadCell { cell } => {
                let Some((cell, path)) = self.node_operand(cell, env, path)? else {
                    normalizer_feedback::unreachable!(
                        "a source listener reads its bound cell on a continuing path"
                    );
                };
                let cell = self.checked_lexical_cell(cell)?;
                Ok(Value::Term(
                    Ty::Ref,
                    self.realtime_store
                        .read_with_initial(&cell, "$value", &path, b::lit_null()),
                ))
            }
            Node::AllocateClosure {
                function,
                captures,
                arity,
                unused_tail,
            } => {
                let program = self.executable;
                let (name, target) =
                    program
                        .functions
                        .get_key_value(function)
                        .unwrap_or_else(|| {
                            normalizer_feedback::unreachable!(
                                "a source closure carries its registered function key"
                            )
                        });
                normalizer_feedback::assert_invariant!(
                    ({ normalizer_feedback::expect_condition(unused_tail <= arity, true, "coverage blind spot: edde73a59:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3364:21"); true })
                        && ({ normalizer_feedback::expect_condition(captures.len().checked_add(*arity) == Some(target.signature.parameters.len()), true, "coverage blind spot: edde73a59:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3365:28"); true }),
                    "closure captures and invocation arity do not match its function"
                );
                let mut acquired = Vec::with_capacity(captures.len());
                let mut path = path;
                for (capture, formal) in captures.iter().zip(&target.signature.parameters) {
                    let Some((value, remaining)) = self.node_operand(capture, env, path)? else {
                        return Ok(Value::Term(Ty::Ref, b::lit_null()));
                    };
                    normalizer_feedback::assert_invariant!(
                        value.ty() == formal.ty,
                        "closure capture type disagrees with its function"
                    );
                    acquired.push(value);
                    path = remaining;
                }
                let id = self.heap.new_path_object().id();
                self.closure_captures.insert(
                    id,
                    CheckedClosure {
                        name: name.as_str(),
                        function: target,
                        captures: acquired,
                        unused_tail: *unused_tail,
                    },
                );
                Ok(Value::Term(Ty::Ref, b::heap_ref(id)))
            }
            Node::SameClosure { left, right } => {
                let Some((left, right, _)) = self.node_pair(left, right, env, path)? else {
                    normalizer_feedback::unreachable!("a source listener compares its bound cell and callback on a continuing path");
                };
                let left = self.checked_callback(left)?.1;
                let right = self.checked_callback(right)?.1;
                Ok(Value::Term(Ty::Bool, b::lit_bool(left == right)))
            }
            Node::InvokeClosure {
                callee,
                arguments,
                missing,
                returns,
            } => {
                let Some((value, path)) = self.node_operand(callee, env, path)? else {
                    return Ok(Value::Term(returns.clone(), b::lit_null()));
                };
                let Some((actuals, path)) = self.call_arguments(arguments, env, path, None)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3651:99", None, None) };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Ref,
                    "callback requires an acquired reference"
                );
                self.invoke_acquired_closure(value.scalar()?, &actuals, returns, missing, path)
            }
            Node::Var { name } => {
                let value = env.get(name).cloned().unwrap_or_else(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3661:70", None, None) });
                let value = match value {
                    Value::UnreadArgument(_) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3667:49", None, None) }
                    Value::PendingLocal => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3670:44", None, None),
                    Value::ConditionalLocal { initialized_on, value } => {
                        { if !(self.condition_under_path(initialized_on, &path).as_bool() == Some(true)) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3471:25", "source local must be initialized on every read path"), None, None); } };
                        *value
                    }
                    value => value,
                };
                // A merged slot can retain an older value for a handler or
                // a regional exit. An ordinary read sees only its live path.
                let project = |mut expression: Expr| {
                    while let Some((arms, fallback)) = expression.as_total_case_when() {
                        let mut selected = Some(fallback);
                        for (guard, branch) in arms {
                            match self.condition_under_path(guard.clone(), &path).as_bool() {
                                Some(false) => continue,
                                Some(true) => selected = Some(branch),
                                None => selected = None,
                            }
                            break;
                        }
                        let Some(selected) = selected else { break };
                        expression = selected.clone();
                    }
                    expression
                };
                Ok(match value {
                    Value::Term(ty, expression) => Value::Term(ty, project(expression)),
                    Value::DisplayedDecimal { value, display } => Value::DisplayedDecimal {
                        value: project(value),
                        display,
                    },
                    value => value,
                })
            }
            Node::Const(constant) => Ok(Value::Term(constant.ty.clone(), constant.value.clone())),
            Node::InitializeOnce {
                key,
                initializer,
                retry_exception,
                body,
                returns,
            } => self.initialize_once(key, initializer, retry_exception, body, returns, env, path),
            Node::DisplayedDecimalLiteral { exact, display } => Ok(Value::DisplayedDecimal {
                value: exact.value.clone(),
                display: DecimalDisplay {
                    text: b::lit_str(display),
                    negated: b::lit_str(&format!("-{display}")),
                    acquired_on: b::lit_bool(true),
                },
            }),
            Node::LetValue {
                name,
                initializer,
                body,
                returns,
            } => {
                let Some((value, live)) = self.node_operand(initializer, env, path)? else {
                    // No outcome can observe the lexical slot or evaluate
                    // the body. The recorded abrupt completion is untouched.
                    return Ok(Value::Term(returns.clone(), b::lit_null()));
                };
                let previous = env.insert(name.clone(), value);
                normalizer_feedback::assert_invariant!(
                    previous.is_none(),
                    "a scoped expression declares a fresh lexical slot"
                );
                let result = self.node(body, env, live);
                env.remove(name);
                result
            }
            Node::If {
                cond,
                then,
                otherwise,
            } => {
                let c = self.node(cond, env, path.clone())?;
                need(c.ty() == Ty::Bool, "if requires boolean")?;
                let condition = c.scalar()?;
                // Preserve the pair before path reduction picks one arm.
                // Looking up direct bindings does not evaluate either arm.
                let equal_extremum = (|| {
                    condition.as_binop()?;
                    let (Node::Var { name: then }, Node::Var { name: otherwise }) =
                        (then.as_ref(), otherwise.as_ref())
                    else {
                        return None;
                    };
                    let (yes, no) = (env.get(then)?, env.get(otherwise)?);
                    if { let condition = yes.ty() != Ty::Integer; if !condition { normalizer_feedback::expect_condition((no.ty() != Ty::Integer), false, "unobserved condition R278"); } condition } {
                        return None;
                    }
                    let domain = self.node_live_path(path.clone());
                    math::case_orientation::equal_input_extremum_binding(
                        &condition,
                        &yes.scalar().ok()?,
                        &no.scalar().ok()?,
                        &domain,
                        &self.execution_order(false),
                    )
                })();
                let value = self.conditional_value(
                    condition,
                    env,
                    path,
                    |engine, frame, active| engine.node(then, frame, active),
                    |engine, frame, active| engine.node(otherwise, frame, active),
                )?;
                Ok(equal_extremum
                    .map(|binding| Value::Term(Ty::Integer, binding))
                    .unwrap_or(value))
            }
            Node::EagerBoolean {
                operator,
                left,
                right,
            } => {
                use normalizer_ir::carrier::EagerBooleanOperator as Op;
                let Some((left, right, _)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                {
                    normalizer_feedback::expect_condition(
                        left.ty() == Ty::Bool,
                        true,
                        "unobserved condition R280",
                    );
                    normalizer_feedback::expect_condition(
                        right.ty() == Ty::Bool,
                        true,
                        "unobserved condition R281",
                    );
                };
                let (left, right) = (left.scalar()?, right.scalar()?);
                let value = match operator {
                    Op::And => b::and(left, right),
                    Op::Or => b::or(left, right),
                    Op::Xor => b::not(b::eq(left, right)),
                };
                Ok(Value::Term(Ty::Bool, self.normalize_execution_value(value)))
            }
            Node::And { left, right } | Node::Or { left, right } => {
                let and = matches!(n, Node::And { .. });
                let left = self.node(left, env, path.clone())?;
                normalizer_feedback::assert_invariant!(
                    left.ty() == Ty::Bool,
                    "logical left operand must be Boolean"
                );
                let test = self.condition_under_path(left.scalar()?, &path);
                if test.as_bool() == Some(!and) {
                    return Ok(Value::Term(Ty::Bool, test));
                }
                let active = if and {
                    test.clone()
                } else {
                    b::not(test.clone())
                };
                let right = self.node(right, env, math::normalize(b::and(path, active)))?;
                normalizer_feedback::assert_invariant!(
                    right.ty() == Ty::Bool,
                    "logical right operand must be Boolean"
                );
                let right = right.scalar()?;
                let predicate = if and {
                    b::and(test, right)
                } else {
                    b::or(test, right)
                };
                Ok(Value::Term(
                    Ty::Bool,
                    self.normalize_execution_value(predicate),
                ))
            }
            Node::NarrowInteger { storage, value } => {
                let Some((value, _)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3844:82", None, None) };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Integer,
                    "narrow integer storage requires an acquired integer"
                );
                let (min, max) = storage.bounds();
                let width = b::lit_int(max - min + 1);
                let offset = b::sub(value.scalar()?, b::lit_int(min));
                let residue = math::domains::integer_quotient::remainder_on_nonzero_path(
                    self.normalize_execution_value(offset),
                    width.clone(),
                );
                let written = b::add(residue.clone(), b::lit_int(min));
                let wrapped = b::case_when(
                    vec![(b::lt(residue, b::lit_int(0)), b::add(written.clone(), width))],
                    written,
                );
                Ok(Value::Term(Ty::Integer, self.normalize_execution_value(wrapped)))
            }
            Node::WordComplement { width, value } => {
                let Some((value, _)) = self.node_operand(value, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3866:82", None, None) };
                let complemented = signed_word(!literal_word_operand(value)?, *width);
                Ok(Value::Term(Ty::Integer, b::lit_int(complemented)))
            }
            Node::WordShift { width, operator, value, distance } => {
                let Some((value, distance, _)) = self.node_pair(value, distance, env, path)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3873:99", None, None) };
                let count_mask = match width {
                    WordWidth::Int32 => 31,
                    WordWidth::Int64 => 63,
                };
                let count = (literal_word_operand(distance)? & count_mask) as u32;
                let value = i128::from(signed_word(literal_word_operand(value)?, *width));
                let shifted = match operator {
                    SignedShift::Left => value << count,
                    SignedShift::Right => value >> count,
                };
                Ok(Value::Term(Ty::Integer, b::lit_int(signed_word(shifted, *width))))
            }
            Node::Neg { value } => {
                let Some((value, _)) = self.node_operand(value, env, path)? else {
                    return Ok(Value::Term(Ty::Integer, b::lit_null()));
                };
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Integer,
                    "negation requires an exact integer"
                );
                Ok(Value::Term(
                    Ty::Integer,
                    self.normalize_execution_value(b::neg(value.scalar()?)),
                ))
            }
            Node::Not { value } => {
                let v = self.node(value, env, path)?;
                need(v.ty() == Ty::Bool, "not type")?;
                Ok(Value::Term(Ty::Bool, b::not(v.scalar()?)))
            }
            Node::Eq { left, right }
            | Node::Gt { left, right }
            | Node::Lt { left, right }
            | Node::Ge { left, right }
            | Node::Le { left, right } => {
                let Some((l, r, path)) = self.node_pair(left, right, env, path)? else {
                    return Ok(Value::Term(Ty::Bool, b::lit_null()));
                };
                need(l.ty() == r.ty(), "binary type mismatch")?;
                need(l.ty() != Ty::Text, "text content cannot substitute reference identity; define the required comparison")?;
                { if !(matches!(l.ty(), Ty::Bool | Ty::Integer | Ty::Ref)) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3707:17", "composite equality is not declared"), None, None); } };
                let op = match n {
                    Node::Gt { .. } => BinOpKind::Gt,
                    Node::Lt { .. } => BinOpKind::Lt,
                    Node::Ge { .. } => BinOpKind::Ge,
                    Node::Le { .. } => BinOpKind::Le,
                    _ => BinOpKind::Eq,
                };
                {
                    if !(op == BinOpKind::Eq) {
                        normalizer_feedback::expect_condition(
                            l.ty() == Ty::Integer,
                            true,
                            "unobserved condition R282",
                        );
                    }
                };
                if let Some(value) = compare_integer_floor(op, &l, &r, &path) {
                    return Ok(Value::Term(Ty::Bool, value));
                }
                let (left, right) = (l.scalar()?, r.scalar()?);
                // Ordered operands are exact integers on this live path.
                // node_pair has recorded their observations and exceptional completions.
                if op != BinOpKind::Eq && left == right {
                    normalizer_feedback::assert_invariant!(
                        !left.may_observe_sql_unknown(),
                        "source ordered comparison only consumes acquired host integers"
                    );
                    return Ok(Value::Term(
                        Ty::Bool,
                        b::lit_bool(matches!(op, BinOpKind::Ge | BinOpKind::Le)),
                    ));
                }
                // The two exact integer values have been acquired on path.
                // A matching opposite test is evidence here even if a
                // projected integer is partial outside that path (for
                // example FIRST after an array bounds check). Do not make
                // the bare relation value total or reuse the proof elsewhere.
                let opposite = match op {
                    BinOpKind::Lt => Some(BinOpKind::Ge),
                    BinOpKind::Le => Some(BinOpKind::Gt),
                    BinOpKind::Gt => Some(BinOpKind::Le),
                    BinOpKind::Ge => Some(BinOpKind::Lt),
                    _ => None,
                };
                if let Some(opposite) = opposite.filter(|_| path.as_bool().is_none()) {
                    let inverse =
                        self.order_execution_comparison(opposite, left.clone(), right.clone());
                    let mut resolved = None;
                    path.for_each_conjunct(|guard| {
                        if guard == &inverse {
                            resolved = Some(false);
                        } else if matches!(guard.as_unary_op(), Some((math::UnaryOpKind::Not, test)) if test == &inverse) {
                            resolved = Some(true);
                        }
                    });
                    if let Some(bit) = resolved {
                        return Ok(Value::Term(Ty::Bool, b::lit_bool(bit)));
                    }
                }
                Ok(Value::Term(
                    Ty::Bool,
                    self.order_execution_comparison(op, left, right),
                ))
            }
        }
    }
    fn promote_native_decimal(value: Value) -> Value {
        match value {
            Value::Term(Ty::Integer, expr) | Value::IntegerFloor { value: expr, .. } => {
                Value::Term(Ty::Decimal, expr)
            }
            _ => normalizer_feedback::unreachable!(
                "checked widening requires an exact integer value"
            ),
        }
    }

    fn arithmetic_with_integer_floors(
        &self,
        op: Arithmetic,
        left: Value,
        right: Value,
        path: &Expr,
    ) -> Result<Value> {
        let left_certified = matches!(left, Value::IntegerFloor { .. });
        let right_certified = matches!(right, Value::IntegerFloor { .. });
        if left_certified || right_certified {
            let domain = self.normal_path(path.clone());
            let literal = |value: &Value| value.scalar().ok()?.as_lit()?.as_integer();
            let left_floor = left.certified_integer_floor(&domain);
            let lower = match op {
                Arithmetic::Add => left_floor
                    .zip(right.certified_integer_floor(&domain))
                    .map(|(left, right)| left + right),
                // A lower bound on the subtrahend is not enough. A literal's
                // exact value is both its lower and upper bound.
                Arithmetic::Sub => left_floor
                    .zip(literal(&right))
                    .map(|(left, right)| left - right),
                Arithmetic::Mul => {
                    let nonnegative = |term| literal(term).filter(|value| value >= &0.into());
                    left_floor
                        .zip(nonnegative(&right))
                        .or_else(|| {
                            right
                                .certified_integer_floor(&domain)
                                .zip(nonnegative(&left))
                        })
                        .map(|(floor, factor)| floor * factor)
                }
            };
            if let Some(lower) = lower {
                let value =
                    self.normalize_execution_value(op.build(left.scalar()?, right.scalar()?));
                return Ok(Value::IntegerFloor {
                    value,
                    evidence: IntegerFloor::Lower { lower, domain },
                });
            }
        }
        // The same acquired count is a total exact integer on this path.
        // Distinct SQL acquisition identities remain part of expression equality.
        if op == Arithmetic::Sub
            && matches!(left, Value::IntegerFloor { .. })
            && matches!(right, Value::IntegerFloor { .. })
            && left.scalar()? == right.scalar()?
        {
            let path = self.normal_path(path.clone());
            if ({
                normalizer_feedback::expect_condition(left.certified_integer_floor(&path).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4048:16");
                true
            }) && ({
                normalizer_feedback::expect_condition(right.certified_integer_floor(&path).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4049:20");
                true
            }) {
                return Ok(Value::Term(Ty::Integer, b::lit_int(0)));
            }
        }
        let (left, right) = (left.scalar()?, right.scalar()?);
        self.arithmetic_on_acquired_integers(op, left, right, path)
    }

    fn arithmetic_on_acquired_integers(
        &self,
        op: Arithmetic,
        left: Expr,
        right: Expr,
        path: &Expr,
    ) -> Result<Value> {
        // Only eliminate an operand after its read completed on this path.
        let acquired = |value: &Expr| {
            matches!(value.as_sym_var(), Some(SymVarOrigin::External { binding_id, .. })
                if self.source_objects.state_bindings.contains_key(binding_id))
                || self.acquired_number_receipt(value, path)
                || math::domains::relation::positional::field_projection(value).is_some_and(
                    |(root, index, field, kind)| {
                        if ({ if kind != math::Primitive::Number { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB kernel_execution:4337:28:4337:59:T", None, None) } else { false } })
                            || ({ if !self
                                .entry_context
                                .has_record_array_field(root, field, "number") { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN kernel_execution:4380:32:4382:79:T", None, None) } else { false } })
                        {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] record array binding has no numeric projection field", None, None);
                        }
                        let length =
                            crate::kernel_input::source_arrays::borrowed_array_length(root);
                        let bounds = b::and(
                            b::le(b::lit_int(0), index.clone()),
                            b::lt(index.clone(), length),
                        );
                        self.condition_under_path(bounds, path).as_bool() == Some(true)
                    },
                )
        };
        if op == Arithmetic::Sub {
            if let Some(difference) =
                math::normalize::cancel_acquired_integer_difference(&left, &right, |base| {
                    acquired(base)
                        || self.acquired_choice(base, path, Self::acquired_integer_choice_operand)
                })
            {
                return Ok(Value::Term(Ty::Integer, difference));
            }
        }
        if op == Arithmetic::Mul {
            let zero = b::lit_int(0);
            if (left == zero && acquired(&right)) || (right == zero && acquired(&left)) {
                // The product no longer needs the value. Its already
                // recorded call and unsuccessful completions still matter.
                return Ok(Value::Term(Ty::Integer, zero));
            }
        }
        Ok(Value::Term(
            Ty::Integer,
            self.normalize_execution_value(op.build(left, right)),
        ))
    }

    // The choice itself was already computed by the interpreter. Prove
    // that each live result and each reached guard is defined here before
    // removing the last reference to it.
    fn acquired_choice(
        &self,
        value: &Expr,
        path: &Expr,
        result_is_acquired: fn(&Self, &Expr, &Expr) -> bool,
    ) -> bool {
        let Some((arms, fallback)) = value.as_total_case_when() else {
            return false;
        };
        let mut remaining = path.clone();
        for (guard, selected) in arms {
            if !self.acquired_integer_choice_guard(guard, &remaining) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4110:71", None, None)
            }
            let (selected_path, later) = b::first_match_domains(remaining, guard);
            if ({
                normalizer_feedback::expect_condition(selected_path.as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4114:16");
                true
            }) && !result_is_acquired(self, selected, &selected_path)
            {
                return false;
            }
            if later.as_bool() == Some(false) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4119:47", None, None)
            }
            remaining = later;
        }
        result_is_acquired(self, fallback, &remaining)
    }

    fn decimal_to_signed_integer(
        &mut self,
        value: &Expr,
        path: Expr,
        (min, max): (i64, i64),
    ) -> Result<Expr> {
        self.map_acquired_decimal_cases(value, path, &mut |engine, value, _| {
            math::domains::decimal::to_saturated_integer_literal(value, min, max).ok_or_else(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4131:97", None, None) })
        })
    }

    /// Map values already acquired by a complete first-match CASE, keeping
    /// each operation within its original live domain.
    fn map_acquired_decimal_cases(
        &mut self,
        value: &Expr,
        path: Expr,
        apply: &mut impl FnMut(&mut Self, &Expr, Expr) -> Result<Expr>,
    ) -> Result<Expr> {
        self.budget();
        let Some((arms, fallback)) = value.as_total_case_when() else {
            return apply(self, value, path);
        };
        let mut remaining = path;
        let mut mapped = Vec::with_capacity(arms.len());
        for (test, arm) in arms {
            let guard = self.condition_under_path(test.clone(), &remaining);
            let (selected, later) = b::first_match_domains(remaining, &guard);
            if {
                normalizer_feedback::expect_condition(selected.as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4158:16");
                true
            } {
                let branch = self.map_acquired_decimal_cases(arm, selected, apply)?;
                if later.as_bool() == Some(false) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4160:51", None, None)
                }
                mapped.push((guard, branch));
            }
            remaining = later;
        }
        let default = self.map_acquired_decimal_cases(fallback, remaining, apply)?;
        Ok(b::case_when(mapped, default))
    }

    fn acquired_integer_choice_operand(&self, value: &Expr, path: &Expr) -> bool {
        value.as_lit().and_then(|lit| lit.as_integer()).is_some()
            || matches!(value.as_sym_var(), Some(SymVarOrigin::Parameter { name, primitive_type })
                if ({ normalizer_feedback::expect_condition(primitive_type == "integer", true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3957:20"); true }) && ({ normalizer_feedback::expect_condition(!name.starts_with('$'), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3957:51"); true }))
            || self.acquired_number_receipt(value, path)
            || self.acquired_choice(value, path, Self::acquired_integer_choice_operand)
    }

    fn acquired_integer_choice_guard(&self, guard: &Expr, path: &Expr) -> bool {
        if ({
            normalizer_feedback::expect_condition(guard.as_bool().is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4180:12");
            false
        }) || matches!(guard.as_sym_var(), Some(SymVarOrigin::Parameter { name, primitive_type })
                if ({ normalizer_feedback::expect_condition(primitive_type == "boolean", true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3965:20"); true }) && ({ normalizer_feedback::expect_condition(!name.starts_with('$'), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3965:51"); true }))
        {
            return true;
        }
        if let Some((math::UnaryOpKind::Not, operand)) = guard.as_unary_op() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4186:78", None, None)
        }
        match guard.as_binop() {
            Some((BinOpKind::And | BinOpKind::Or, left, right)) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4190:68", None, None) }
            Some((BinOpKind::Eq | BinOpKind::Ne | BinOpKind::Lt | BinOpKind::Le
                | BinOpKind::Gt | BinOpKind::Ge, left, right)) => {
                ({ normalizer_feedback::expect_condition(self.acquired_integer_choice_operand(left, path), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4196:17"); true })
                    && self.acquired_integer_choice_operand(right, path)
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4199:18", None, None),
        }
    }

    fn checked_wide_text_cast(&mut self, value: Expr) -> Result<(Expr, Expr)> {
        use math::domains::source_type_guard::{
            boxed_primitive_content, certified_text, is_native_text, widened_text_content,
        };
        if let Some((arms, fallback)) = value.as_total_case_when() {
            let mut failures = Vec::with_capacity(arms.len());
            let mut texts = Vec::with_capacity(arms.len());
            for (guard, arm) in arms {
                self.budget();
                let (failure, text) = self.checked_wide_text_cast(arm.clone())?;
                failures.push((guard.clone(), failure));
                texts.push((guard.clone(), text));
            }
            let (failure, text) = self.checked_wide_text_cast(fallback.clone())?;
            return Ok((
                self.normalize_execution_value(b::case_when(failures, failure)),
                self.normalize_execution_value(b::case_when(texts, text)),
            ));
        }
        if value.is_null() {
            return Ok((b::lit_bool(false), value));
        }
        if let Some(text) = widened_text_content(&value) {
            return Ok((b::lit_bool(false), text.clone()));
        }
        if matches!(value.as_sym_var(), Some(math::SymVarOrigin::Parameter { primitive_type, .. }) if primitive_type == "opaque_reference")
            || math::domains::source_type_guard::is_native_unknown_parameter(&value)
        {
            let is_text = is_native_text(value.clone());
            let is_null = b::eq(value.clone(), b::lit_null());
            return Ok((
                b::and(b::not(is_null), b::not(is_text.clone())),
                b::case_when(vec![(is_text, certified_text(value))], b::lit_null()),
            ));
        }
        if self.source_objects.nominal_owner(&value).is_some() {
            return Ok((b::not(self.source_object_null(&value)), b::lit_null()));
        }
        if boxed_primitive_content(&value).is_some() {
            return Ok((b::lit_bool(true), b::lit_null()));
        }
        Err(fail(
            "checked Java String cast requires an acquired reference value",
        ))
    }

    fn acquired_text_pattern(&self, value: Value) -> Result<(Expr, Value)> {
        let reference = value.scalar()?;
        if let Some((alternatives, fallback)) = reference.as_total_case_when() {
            let ty = value.ty();
            let mut guards = Vec::with_capacity(alternatives.len());
            let mut projections = Vec::with_capacity(alternatives.len());
            for (selected, alternative) in alternatives {
                let (guard, text) =
                    self.acquired_text_pattern(Value::Term(ty.clone(), alternative.clone()))?;
                guards.push((selected.clone(), guard));
                projections.push((selected.clone(), text.scalar()?));
            }
            let (guard, text) = self.acquired_text_pattern(Value::Term(ty, fallback.clone()))?;
            return Ok((
                b::case_when(guards, guard),
                Value::Term(Ty::Text, b::case_when(projections, text.scalar()?)),
            ));
        }
        let (guard, text) = if reference.is_null() {
            // No projection is consumed on an unmatched arm.
            (b::lit_bool(false), reference)
        } else if value.ty() == Ty::Text {
            let present = if intrinsically_present_text(&reference) {
                b::lit_bool(true)
            } else {
                b::ne(reference.clone(), b::lit_null())
            };
            (present, reference)
        } else if let Some(text) =
            math::domains::source_type_guard::widened_text_content(&reference)
        {
            (b::not(self.widened_text_null(text)), text.clone())
        } else if matches!(reference.as_sym_var(), Some(math::SymVarOrigin::Parameter { primitive_type, .. }) if primitive_type == "opaque_reference")
            || math::domains::source_type_guard::is_native_unknown_parameter(&reference)
        {
            use math::domains::source_type_guard::{certified_text, is_native_text};
            (is_native_text(reference.clone()), certified_text(reference))
        } else if self.source_objects.nominal_owner(&reference).is_some()
            || ({
                normalizer_feedback::expect_condition(math::domains::source_type_guard::boxed_primitive_content(&reference).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4239:16");
                true
            })
        {
            (b::lit_bool(false), b::lit_null())
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4242:16", None, None)
        };
        Ok((guard, Value::Term(Ty::Text, text)))
    }
}

// An exact equality with acquired non-null text proves the same value
// and tag on that path, including after the rejecting branch has exited.
fn native_text_equality_peer(value: &Expr, domain: &Expr) -> Option<Expr> {
    if !math::domains::source_type_guard::is_native_unknown_parameter(value) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4252:78", None, None)
    }
    let mut peer = None;
    domain.for_each_conjunct(|guard| {
        if let Some((BinOpKind::Eq, a, b)) = guard.as_binop() {
            if let Some(other) = [(a, b), (b, a)].into_iter().find_map(|(subject, operand)| {
                (subject == value
                    && matches!(
                        operand.as_sym_var(),
                        Some(SymVarOrigin::Parameter { primitive_type, .. }) if ({ normalizer_feedback::expect_condition(primitive_type == "text", true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4036:81"); true })
                    ))
                .then_some(operand)
            }) {
                peer = Some(other.clone());
            } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4028:13", None, None) }
        } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:3973:9", None, None) }
    });
    peer
}

// Apply the source host's proof before entering the unconstrained math cache.
fn compare_integer_floor(
    op: BinOpKind,
    left: &Value,
    right: &Value,
    domain: &Expr,
) -> Option<Expr> {
    fn against_literal(
        op: BinOpKind,
        subject: &Value,
        bound: &Expr,
        limit: &math::Integer,
        domain: &Expr,
    ) -> Option<Expr> {
        if let Value::Term(Ty::Integer, value) = subject {
            value.as_lit()?.as_integer()?;
            return Some(math::normalize(b::binop_public(
                op,
                value.clone(),
                bound.clone(),
            )));
        }
        let Value::IntegerFloor {
            evidence: IntegerFloor::Selected { condition, yes, no },
            ..
        } = subject
        else {
            let lower = &subject.certified_integer_floor(domain)?;
            let proof = match op {
                BinOpKind::Lt if lower >= limit => Some(false),
                BinOpKind::Le | BinOpKind::Eq if lower > limit => Some(false),
                BinOpKind::Gt if lower > limit => Some(true),
                BinOpKind::Ge if lower >= limit => Some(true),
                _ => None,
            };
            return proof.map(b::lit_bool);
        };
        let (yes_path, no_path) = b::first_match_domains(domain.clone(), condition);
        if yes_path.as_bool() == Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4306:46", None, None)
        }
        if no_path.as_bool() == Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4309:45", None, None)
        }
        let yes_cmp = against_literal(op, yes, bound, limit, &yes_path);
        let no_cmp = against_literal(op, no, bound, limit, &no_path);
        if ({ normalizer_feedback::expect_condition(yes_cmp.is_none(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4314:12"); false }) && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4314:33", None, None) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4314:50", None, None) }
        let compare = |value: &Value, proof: Option<Expr>| {
            proof.or_else(|| Some(b::binop_public(op, value.scalar().ok()?, bound.clone())))
        };
        Some(realtime_state::join_value(
            condition.clone(),
            compare(yes, yes_cmp)?,
            compare(no, no_cmp)?,
        ))
    }
    if domain.as_bool() == Some(false) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4326:40", None, None)
    }
    let compare = |op, subject: &Value, bound: &Value| {
        let Value::Term(Ty::Integer, bound) = bound else {
            return None;
        };
        let limit = bound.as_lit()?.as_integer()?;
        against_literal(op, subject, bound, &limit, domain)
    };
    compare(op, left, right).or_else(|| compare(op.swapped_comparison()?, right, left))
}

impl Engine<'_> {
    pub(super) fn has_observable_boundary(&self) -> bool {
        !self.project.heap_fields.is_empty()
            || !self.project.ports.is_empty()
            || !self.project.exceptions.is_empty()
    }

    pub(super) fn profile_metrics(&self, status: &str) -> String {
        format!(
            "phase=kernel_execution status={status} steps={} semantic_calls={} java_calls=0 node_visits={} branch_splits={} branch_collapses={} max_active_calls={} active_calls={} observable_boundary={} node_depth={} max_node_depth={}",
            self.steps,
            self.semantic_calls,
            self.node_visits,
            self.branch_splits,
            self.branch_collapses,
            self.max_active_calls,
            self.active.len(),
            self.has_observable_boundary(),
            self.node_depth,
            self.max_node_depth,
        )
    }
    pub(super) fn emit_stage_profile(&self, stage: &str, started: Instant, status: &str) {
        if crate::profile::enabled() {
            crate::profile::event(
                "kernel_execution.stage",
                &format!(
                    "stage={stage} elapsed_us={} {}",
                    started.elapsed().as_micros(),
                    self.profile_metrics(status),
                ),
            );
        }
    }
    pub(super) fn emit_profile_metrics(&self, status: &str) {
        if crate::profile::enabled() {
            crate::profile::event("kernel_execution.metrics", &self.profile_metrics(status));
        }
    }
    /// Preserve the acquired text's nullability after widening, including
    /// the original guard on each arm of a text choice.
    pub(super) fn widened_text_null(&self, text: &Expr) -> Expr {
        self.text_null_condition(text.clone(), false)
    }

    /// Test already acquired text within its original decision structure.
    fn text_null_condition(&self, value: Expr, different: bool) -> Expr {
        if let Some((arms, fallback)) = value.as_total_case_when() {
            let arms = arms
                .iter()
                .map(|(guard, value)| {
                    (
                        guard.clone(),
                        self.text_null_condition(value.clone(), different),
                    )
                })
                .collect();
            return b::case_when(arms, self.text_null_condition(fallback.clone(), different));
        }
        if intrinsically_present_text(&value) {
            return b::lit_bool(different);
        }
        if value.is_null() {
            return b::lit_bool(!different);
        }
        // Standard trim preserves null and produces text for every text
        // input. The input was already acquired; do not observe it again.
        if let Some(input) = math::domains::text::trim_input(&value) {
            return self.text_null_condition(input.clone(), different);
        }
        self.compare_first_text_to_null(&value, different)
            .unwrap_or_else(|| {
                self.order_execution_comparison(
                    if different {
                        BinOpKind::Ne
                    } else {
                        BinOpKind::Eq
                    },
                    value,
                    b::lit_null(),
                )
            })
    }

    /// Test an already acquired value in its original first-match partition.
    fn undefined_guard(&mut self, value: &Expr) -> Expr {
        self.budget();
        if let Some((arms, fallback)) = value.as_total_case_when() {
            let arms = arms
                .iter()
                .map(|(guard, arm)| (guard.clone(), self.undefined_guard(arm)))
                .collect();
            let fallback = self.undefined_guard(fallback);
            return b::case_when(arms, fallback);
        }
        // Each acquired non-union scalar and every successful arithmetic
        // or Boolean operation is defined. A widened typed-union symbol,
        // unlike those leaves, still needs the actual undefined comparison.
        if value.as_sym_var().is_some_and(|symbol| {
            matches!(
                symbol.primitive_type(),
                "integer" | math::domains::decimal::VALUE_TAG | "boolean" | "text" | "text?"
            )
        }) || value.as_binop().is_some()
            || ({
                if value.as_unary_op().is_some() {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB kernel_execution:4734:16:4734:45:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
            || ({
                if math::domains::decimal::is_decimal(value) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB kernel_execution:4735:16:4735:57:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
        {
            return b::lit_bool(false);
        }
        b::eq(value.clone(), b::lit_undefined())
    }

    /// Prove every reachable leaf of the once-acquired first-match value.
    fn prove_defined_partition(&mut self, value: &Expr, active: &Expr, domain: Expr) -> bool {
        self.budget();
        if domain.as_bool() == Some(false) {
            return true;
        }
        if let Some((arms, fallback)) = value.as_total_case_when() {
            let mut remaining = domain;
            for (test, arm) in arms {
                let (selected, rest) = b::first_match_domains(remaining, test);
                if !self.prove_defined_partition(arm, active, selected) {
                    return false;
                }
                remaining = rest;
            }
            return self.prove_defined_partition(fallback, active, remaining);
        }
        // An already tested Boolean CASE may be an opaque fact to the
        // implication engine. Select its arm only when the independent
        // value partition proves it; this is not a published rewrite.
        let restricted = self.project_partition_guard(active, &domain);
        let restricted = self.normalize_execution_value(b::and(domain, restricted));
        let undefined = self.undefined_guard(value);
        self.condition_under_path(b::not(undefined), &restricted)
            .as_bool()
            == Some(true)
    }

    fn project_partition_guard(&mut self, condition: &Expr, domain: &Expr) -> Expr {
        self.budget();
        if let Some((arms, fallback)) = condition.as_total_case_when() {
            for (test, arm) in arms {
                match self.condition_under_path(test.clone(), domain).as_bool() {
                    Some(true) => return self.project_partition_guard(arm, domain),
                    Some(false) => continue,
                    None => return condition.clone(),
                }
            }
            return self.project_partition_guard(fallback, domain);
        }
        if let Some((math::UnaryOpKind::Not, operand)) = condition.as_unary_op() {
            return b::not(self.project_partition_guard(operand, domain));
        }
        match condition.as_binop() {
            Some((math::BinOpKind::And, left, right)) => b::and(
                self.project_partition_guard(left, domain),
                self.project_partition_guard(right, domain),
            ),
            Some((math::BinOpKind::Or, left, right)) => b::or(
                self.project_partition_guard(left, domain),
                self.project_partition_guard(right, domain),
            ),
            _ => condition.clone(),
        }
    }

    /// This runs only after the active domain proved the original result
    /// is not undefined. Omitted arms cannot win on that domain.
    fn defined_value(&mut self, value: &Expr) -> Option<Expr> {
        self.budget();
        if let Some((arms, fallback)) = value.as_total_case_when() {
            let mut kept: Vec<_> = arms
                .iter()
                .filter_map(|(guard, arm)| self.defined_value(arm).map(|arm| (guard.clone(), arm)))
                .collect();
            let fallback = self
                .defined_value(fallback)
                .or_else(|| kept.pop().map(|(_, arm)| arm))?;
            return Some(if kept.is_empty() {
                fallback
            } else {
                b::case_when(kept, fallback)
            });
        }
        (value != &b::lit_undefined()).then(|| value.clone())
    }

    pub(super) fn condition_under_path(&self, condition: Expr, path: &Expr) -> Expr {
        let condition = self.normalize_execution_value(condition);
        let path = self.normalize_execution_value(self.normal_path(path.clone()));
        if b::path_implies(&path, &condition) {
            b::lit_bool(true)
        } else if b::path_implies(
            &path,
            &self.normalize_execution_value(b::not(condition.clone())),
        ) {
            b::lit_bool(false)
        } else {
            condition
        }
    }
    pub(super) fn acquired_number_receipt(&self, value: &Expr, path: &Expr) -> bool {
        enum Observation<'a> {
            Scalar(u64),
            CompletedScalar(&'a Expr),
            Field(u64, &'a str),
            ProjectedField(&'a Expr, &'a str),
        }

        // The caller already established exact numeric operand types.
        let observation = if let Some(SymVarOrigin::External {
            binding_id, path, ..
        }) = value.as_sym_var()
        {
            match path.as_slice() {
                [] => Observation::Scalar(*binding_id),
                [field] => Observation::Field(*binding_id, field),
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4455:22", None, None),
            }
        } else if value.as_call().is_some_and(|(key, _)| {
            math::domains::completion::output_name(&math::func_name(key)) == "completion.value"
        }) {
            Observation::CompletedScalar(value)
        } else if let Some((
            record,
            field,
            Some(math::Primitive::Number | math::Primitive::Composite),
        )) = math::domains::composite::field_projection(value)
        {
            Observation::ProjectedField(record, field)
        } else {
            return false;
        };

        let path = self.normal_path(path.clone());
        self.realtime_effects.events().iter().any(|event| {
            if let realtime_state::EffectOperation::Acquire {
                acquisition: realtime_state::Acquisition::Clock,
                binding_id,
            } = &event.operation
            {
                return matches!(observation, Observation::Scalar(binding) if binding == *binding_id)
                    && b::path_implies(&path, &event.guard);
            }
            let realtime_state::EffectOperation::Port {
                receipt,
                completion: spec,
                ..
            } = &event.operation
            else {
                return false;
            };
            // A bare numeric value is only minted for a nonthrowing source port.
            // For fields, prove a numeric declaration and the exact response
            // before attributing that observation to this occurrence.
            let field = match observation {
                Observation::Scalar(binding) => {
                    return receipt.binding_id() == binding
                        && matches!(spec.returns, Ty::Integer | Ty::Decimal)
                        && b::path_implies(&path, &event.guard)
                }
                Observation::CompletedScalar(value) => {
                    let response = receipt.response();
                    let acquired = b::and(event.guard.clone(), spec.normal_condition(response));
                    return matches!(spec.returns, Ty::Integer | Ty::Decimal)
                        && spec.is_normal_value(value, response)
                        && b::path_implies(&path, &acquired);
                }
                Observation::Field(binding, field) if ({ normalizer_feedback::expect_condition(receipt.binding_id() == binding, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4503:55"); true }) => field,
                Observation::ProjectedField(_, field) => field,
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4505:22", None, None),
            };
            let Ty::Record(fields) = &spec.returns else {
                return false;
            };
            if !matches!(fields.get(field), Some(Ty::Integer | Ty::Decimal)) {
                return false;
            }
            let response = receipt.response();
            match observation {
                // A direct field with this receipt identity was issued from
                // its bare completion root. Throwing ports project from
                // completion.value instead; external state has another ID.
                Observation::Field(..) => b::path_implies(&path, &event.guard),
                Observation::ProjectedField(record, _) if spec.is_normal_value(record, response) => {
                    let acquired = b::and(event.guard.clone(), spec.normal_condition(response));
                    b::path_implies(&path, &acquired)
                }
                _ => false,
            }
        })
    }

    fn unboxed_payload(&self, reference: &Expr, path: Expr) -> Result<Expr> {
        use math::domains::source_type_guard::boxed_primitive_content;

        if path.as_bool() == Some(false) {
            return Ok(b::lit_null());
        }
        if let Some(payload) = boxed_primitive_content(reference) {
            return Ok(payload.clone());
        }
        if let Some(name) = self.nullable_decimal_parameter(reference) {
            let present = self.condition_under_path(b::ne(reference.clone(), b::lit_null()), &path);
            need(
                present.as_bool() == Some(true),
                "nullable number must first be proved present",
            )?;
            return Ok(b::param(name, ScalarSymbolType::ExactDecimal));
        }
        let Some((arms, fallback)) = reference.as_total_case_when() else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "unboxing requires a known primitive payload on every normal path",
                None,
                None,
            );
        };
        let mut remaining = path;
        let mut projected = Vec::with_capacity(arms.len());
        for (guard, arm) in arms {
            let test = self.condition_under_path(guard.clone(), &remaining);
            match test.as_bool() {
                Some(false) => continue,
                Some(true) => {
                    let result = self.unboxed_payload(arm, remaining)?;
                    return Ok(self.normalize_execution_value(b::case_when(projected, result)));
                }
                None => {
                    let selected = math::normalize(b::and(remaining.clone(), test.clone()));
                    projected.push((test.clone(), self.unboxed_payload(arm, selected)?));
                    remaining = math::normalize(b::and(remaining, b::not(test)));
                }
            }
        }
        let fallback = self.unboxed_payload(fallback, remaining)?;
        Ok(self.normalize_execution_value(b::case_when(projected, fallback)))
    }

    pub(super) fn throw_source_on_path(&mut self, path: Expr, exception: &str) {
        let path = self.normalize_execution_value(self.normal_path(path));
        if path.as_bool() != Some(false) {
            // Completion is relative to the current action frame; paths
            // excluded before entering it do not become synthetic fallthrough.
            // Keep the absolute guard separately for observed exceptions.
            let guard = if b::path_implies(&self.action_path, &path) {
                b::lit_bool(true)
            } else {
                path.clone()
            };
            self.realtime_completion = self
                .realtime_completion
                .replace_continue_with_throw(guard, exception);
            self.realtime_throws.push(path);
        }
    }

    pub(super) fn acquire_source_state_root_id(&mut self, key: String) -> i64 {
        *self
            .state_roots
            .entry(key)
            .or_insert_with(|| self.heap.new_path_object().id())
    }

    pub(super) fn normal_path(&self, path: Expr) -> Expr {
        let Some(thrown) = self.realtime_throws.iter().cloned().reduce(b::or) else {
            return path;
        };
        let thrown = math::normalize(thrown);
        let normal = math::normalize(b::not(thrown.clone()));
        // If this path contains every normal completion, its intersection is the normal domain.
        if normal.size() < path.size() && b::conditions_cover_all(&[thrown, path.clone()]) {
            return normal;
        }
        math::normalize(b::and(path, normal))
    }
    pub(super) fn budget(&mut self) {
        // A finite source induction can still exceed the work budget. Never
        // publish a partial execution or treat the limit as a business exit.
        const MAX_EXECUTION_STEPS: usize = 1_000_000;
        if self.steps >= MAX_EXECUTION_STEPS {
            let entry = self.diagnostic_entry();
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Capacity,
                format_args!("execution step budget exhausted at {entry}"),
                Some(entry),
                None,
            );
        }
        self.steps += 1;
    }

    pub(super) fn execute_ir_body(
        &mut self,
        name: &str,
        f: &ExecutableFunction<'_>,
        args: Vec<Value>,
        path: Expr,
    ) -> Result<Value> {
        self.budget();
        self.semantic_calls += 1;
        let signature = &f.signature;
        {
            if !({
                normalizer_feedback::expect_condition(
                    (signature.parameters.len() == args.len()),
                    true,
                    "unobserved condition R287",
                );
                signature
                    .parameters
                    .iter()
                    .zip(&args)
                    .all(|(parameter, value)| parameter.ty == value.ty())
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4376:9", "executable argument type mismatch"), None, None);
            }
        };
        let frame = format!("semantic:{name}");
        if !self.active.insert(frame.clone()) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4633:47", None, None)
        }
        let mut env = signature
            .parameters
            .iter()
            .zip(args)
            .map(|(p, v)| (p.name.clone(), v))
            .collect();
        self.max_active_calls = self.max_active_calls.max(self.active.len());
        let value = self.node(f.body, &mut env, path).map_err(|error| {
            // Retain the original failure and add the reachable source chain.
            // This is diagnostic context only, never a fallback or retry.
            let context = format!("\ncontext=semantic:{name} source={}", f.source_path);
            error.replace(
                "\nresult=not-produced",
                &(context + "\nresult=not-produced"),
            )
        });
        self.active.remove(&frame);
        let value = value?;
        {
            if !(value.ty() == signature.returns) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4404:9", "semantic result type mismatch"), None, None);
            }
        };
        Ok(value)
    }
    pub(super) fn node(&mut self, n: &Node, env: &mut Env, path: Expr) -> Result<Value> {
        self.node_depth += 1;
        self.max_node_depth = self.max_node_depth.max(self.node_depth);
        self.budget();
        self.node_visits += 1;
        let path = self.normal_path(path);
        if crate::profile::selected("kernel_execution.node") {
            crate::profile::event(
                "kernel_execution.node",
                &format!(
                    "step={} node={:?} path={}",
                    self.steps,
                    n,
                    crate::format_expr_sql(&path)
                ),
            );
        }
        // Calls may nest far deeper than the other operations in this
        // interpreter. Keep their frame separate from the general dispatch.
        let result = match n {
            Node::Invoke { function, args } | Node::InvokeObject { function, args } => self
                .invoke_node(
                    function,
                    args,
                    env,
                    path,
                    matches!(n, Node::InvokeObject { .. }),
                ),
            _ => self.node_inner(n, env, path),
        };
        self.node_depth -= 1;
        result
    }
}

fn data_key(value: &Value) -> Result<String> {
    let scalar = value.scalar()?;
    let key = data_key_text(&scalar)?;
    normalizer_feedback::expect_condition(
        value.ty() == Ty::Text,
        true,
        "unobserved condition R289",
    );
    Ok(key.to_owned())
}

fn data_key_text(scalar: &Expr) -> Result<&str> {
    match scalar.as_lit() {
        Some(math::Lit::Str(key)) => Ok(key),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_execution.rs:4705:14", None, None),
    }
}
