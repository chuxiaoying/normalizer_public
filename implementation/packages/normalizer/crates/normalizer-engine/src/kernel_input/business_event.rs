//! Project source ports and settled host operations from online execution.
//! The settled action scope admits only fully awaited calls and explicit state writes.
use super::{
    business_entry::BusinessObservations,
    business_entry::EntryContext,
    realtime_state::{EffectOperation, EffectReceipt, FieldWriteTarget, TerminalOutcome},
    *,
};
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use serde_json::json;

// Guards use the same PERS grammar and precedence as every value.
pub(super) fn condition_text(expr: &Expr, ctx: &mut crate::FormatCtx) -> String {
    crate::formatting::sql::format_array_failure_union(expr, ctx)
        .unwrap_or_else(|| crate::format_expr_with_ctx(expr, ctx))
}

fn bind_receipt<'a>(
    receipt: &'a EffectReceipt,
    guard: &Expr,
    identities: &BTreeMap<u64, math::ObservationIdentity>,
    issued: &mut BTreeSet<u64>,
    ctx: &mut crate::FormatCtx,
) -> (&'a Expr, u64, String) {
    let binding_id = receipt.binding_id();
    let position = ctx.receipt_count();
    normalizer_feedback::assert_invariant!(
        issued.insert(binding_id),
        "operation receipt bindings are unique"
    );
    ctx.bind_business_event(
        binding_id,
        position,
        identities
            .get(&binding_id)
            .expect_invariant("an issued receipt retains its acquired identity")
            .clone(),
        guard.clone(),
    );
    (receipt.response(), binding_id, format!("$e_{position}"))
}

// Replace only the exact normal-condition conjuncts of an earlier closed
// receipt. The other conjuncts must alone prove issuance. Do not inspect
// inside CASE arms or treat SQL UNKNOWN as a Boolean value. The original
// ledger and evaluation domain are retained for argument/value rendering.
fn guarded_closed_return(
    guard: &Expr,
    issued_on: &Expr,
    response: &Expr,
    spec: &super::port_completion::PortSpec,
) -> Option<Expr> {
    normalizer_feedback::assert_invariant!(
        spec.exceptions.len() >= 2,
        "a closed port has multiple exception variants"
    );
    if guard.may_observe_sql_unknown() {
        raise(
            Unexpected,
            "coverage blind spot: normalizer-engine/src/kernel_input/business_event.rs:57:8",
            None,
            None,
        )
    }
    let without = |mut required: std::collections::HashSet<Expr>| {
        let mut terms = Vec::new();
        guard.for_each_conjunct(|term| {
            if !required.remove(term) {
                terms.push(term.clone());
            }
        });
        let remainder = terms
            .into_iter()
            .reduce(b::and)
            .unwrap_or_else(|| b::lit_bool(true));
        (required.is_empty() && b::path_implies(&remainder, issued_on)).then_some(remainder)
    };
    let normal = spec.normal_condition(response);
    let mut required = std::collections::HashSet::new();
    normal.for_each_conjunct(|term| {
        required.insert(term.clone());
    });
    // Depending on the earlier proof, the same closed condition may have
    // arrived as a grouped complement or as individual negated tags.
    let remainder = without(required).or_else(|| {
        without(
            spec.throw_variants(response)
                .into_iter()
                .map(|(_, tag)| b::not(tag))
                .collect(),
        )
    })?;
    let classes = spec
        .exceptions
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let success = math::domains::completion::closed_return(response.clone(), &classes);
    Some(if remainder.as_bool() == Some(true) {
        success
    } else {
        b::and(remainder, success)
    })
}

// A positive tag required by every path through a conjunction is proof;
// a tag under NOT, OR, or an unknown call is not.
fn requires_completion_tag(guard: &Expr, tag: &Expr) -> bool {
    guard == tag
        || matches!(guard.as_binop(), Some((BinOpKind::And, left, right))
        if requires_completion_tag(left, tag) || requires_completion_tag(right, tag))
}

// A settled null test can rule out a guarded terminal outcome without
// inspecting the CASE's inaccessible fallback (e.g. a nullable field read).
fn impossible_under_required_null(guard: &Expr) -> bool {
    fn null_identity(test: &Expr) -> Option<i64> {
        let (BinOpKind::Eq, left, right) = test.as_binop()? else {
            return None;
        };
        if left.is_null() {
            right.as_heap_ref()
        } else if right.is_null() {
            left.as_heap_ref()
        } else {
            None
        }
    }

    let mut required_nulls = Vec::new();
    let mut false_arm_nulls = Vec::new();
    guard.for_each_conjunct(|term| {
        if let Some(id) = null_identity(term) {
            required_nulls.push(id);
        }
        if let Some(([(test, first)], _)) = term.as_total_case_when() {
            if first.as_bool() == Some(false) {
                if let Some(id) = null_identity(test) {
                    false_arm_nulls.push(id);
                }
            }
        }
    });
    false_arm_nulls.iter().any(|id| required_nulls.contains(id))
}

fn native_failure_display_names(
    project: &Project,
    entry: &EntryContext,
) -> BTreeMap<String, String> {
    // Only shorten an established builtin failure identity, and only when
    // a competing nominal/exception declaration cannot resolve that suffix.
    let builtin = crate::exception_catalog::builtin_exception_names().collect::<BTreeSet<_>>();
    let scope = project
        .exceptions
        .keys()
        .chain(entry.types.keys())
        .map(String::as_str)
        .chain(builtin.iter().copied())
        .collect::<BTreeSet<_>>();
    builtin
        .into_iter()
        .filter_map(|identity| {
            let suffix = identity.rsplit('.').next()?;
            let unique = !scope
                .iter()
                .any(|other| *other != identity && other.rsplit('.').next() == Some(suffix));
            unique.then(|| (identity.into(), suffix.into()))
        })
        .collect()
}

fn eager_table_aggregate(node: &Expr, binding: u64) -> bool {
    eagerly_evaluates(node, &|value| {
        let Some((kind, relation, value, fallback)) = value.as_relation_aggregate() else {
            return false;
        };
        use math::RelationAggregateKind::{Count, Exists, FirstValue, NthValue, Sum};
        let one_table_reference = match kind {
            Count | Exists | NthValue | Sum => true,
            // A nullable selected value with a non-null fallback is
            // printed as both presence and FIRST over the same rows.
            FirstValue => {
                !value.is_some_and(|v| v.text_value_nullable() == Some(true))
                    || fallback.is_some_and(Expr::is_null)
            }
        };
        let input = match (kind, relation) {
            (NthValue, RelationExpr::Project { input, .. }) => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN business_event:190:64:190:69:L",
                None,
                None,
            ),
            _ => relation,
        };
        let physical = r::order_components(input).map_or(input, |(input, _)| input);
        let mut matches = false;
        physical.visit_acquisitions(&mut |read| matches |= read == binding);
        one_table_reference && matches
    })
}

/// A dependency of a short-circuit operand or a conditional output arm
/// is not evidence of unconditional evaluation.
fn eagerly_evaluates(node: &Expr, matches: &impl Fn(&Expr) -> bool) -> bool {
    if matches(node) {
        return true;
    }
    if let Some((op, left, right)) = node.as_binop() {
        return !matches!(op, BinOpKind::And | BinOpKind::Or)
            && (eagerly_evaluates(left, matches) || eagerly_evaluates(right, matches));
    }
    if let Some((_, operand)) = node.as_unary_op() {
        return eagerly_evaluates(operand, matches);
    }
    if let Some((guard, _)) = node.as_case_when().and_then(|arms| arms.first()) {
        return eagerly_evaluates(guard, matches);
    }
    node.as_array_lit()
        .is_some_and(|items| items.iter().any(|item| eagerly_evaluates(item, matches)))
}

/// A sole unconditional read is also fully accounted for when it
/// supplies one unconditional state's write value and nothing else.
fn inline_table_read_in_state_write(
    result: &ExecutionResult,
    returned: Option<&Expr>,
) -> Option<u64> {
    use super::realtime_state::{Acquisition, EffectEvent};
    let [EffectEvent {
        guard: acquire_guard,
        operation:
            EffectOperation::Acquire {
                acquisition: Acquisition::Sql { sources, .. },
                binding_id,
            },
        ..
    }, EffectEvent {
        guard: write_guard,
        operation:
            EffectOperation::StateWrite {
                target: FieldWriteTarget::EntryState(_),
                value,
            },
        ..
    }] = result.realtime_effects.events()
    else {
        return None;
    };
    // The first event cannot depend on an earlier SQL write.
    if acquire_guard.as_bool() != Some(true)
        || write_guard.as_bool() != Some(true)
        || sources.len() != 1
        || !result.temporal_definitions.is_empty()
        || !eager_table_aggregate(value, *binding_id)
    {
        return None;
    }

    let count = |expression: &Expr| {
        let mut count = 0;
        expression.walk(&mut |node| {
            let relation = node.as_relation().or_else(|| {
                node.as_relation_aggregate()
                    .map(|(_, relation, _, _)| relation)
            });
            if let Some(relation) = relation {
                relation.visit_acquisitions(&mut |id| count += usize::from(id == *binding_id));
            }
        });
        count
    };
    (count(value) == 1
        && returned.is_none_or(|value| count(value) == 0)
        && result.terminal.as_slice().iter().all(|alternative| {
            matches!(&alternative.outcome, TerminalOutcome::Return(value) if ({ if count(value) == 0 { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN business_event:278:78:278:95:F", None, None) } }))
                && count(&alternative.guard) == 0
        }))
    .then_some(*binding_id)
}

/// The inline expression must itself account for the one actual SQL read.
/// Do not use a conditional result, a repeated use, or a dropped result as
/// evidence that the read can be moved to the return expression.
fn inline_table_read(
    result: &ExecutionResult,
    returned: &Expr,
    publication: Option<&super::temporal_graph::Publication>,
) -> Option<u64> {
    use super::realtime_state::{Acquisition, EffectEvent};
    let [EffectEvent {
        guard,
        operation:
            EffectOperation::Acquire {
                acquisition: Acquisition::Sql { .. },
                binding_id,
            },
        ..
    }] = result.realtime_effects.events()
    else {
        return None;
    };
    // The sole event has no earlier write to depend on.
    if guard.as_bool() != Some(true) {
        return None;
    }
    let matches_snapshot = |node: &Expr| {
        let mut matches = false;
        if let Some(relation) = node.as_relation().or_else(|| {
            node.as_relation_aggregate()
                .map(|(_, relation, _, _)| relation)
        }) {
            relation.visit_acquisitions(&mut |id| matches |= id == *binding_id);
        }
        matches
    };
    use crate::formatting::sql::scoped_relation::{Operand, Slot};
    fn operands(slot: &Slot) -> [&Operand; 2] {
        let Slot::Choice { members, empty, .. } = slot;
        [members, empty]
    }
    let slots = publication.map_or(&[][..], |scope| scope.slots.as_slice());
    let mut total = 0;
    returned.walk(&mut |node| total += usize::from(matches_snapshot(node)));
    for operand in slots.iter().flat_map(operands) {
        if let Operand::Computed { value, .. } = operand {
            value.walk(&mut |node| total += usize::from(matches_snapshot(node)));
        }
    }
    if total != 1 {
        return None;
    }
    if eager_table_aggregate(returned, *binding_id) {
        return Some(*binding_id);
    }
    let scope = publication?;
    let [slot @ Slot::Choice { guard, .. }] = slots else {
        return None;
    };
    if guard.as_bool() != Some(true)
        || !eagerly_evaluates(returned, &|part| {
            matches!(part.as_sym_var(),
                Some(SymVarOrigin::Temporal { binding_id, .. })
                    if ({ if scope.aliases.get(binding_id) == Some(&0) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN business_event:346:24:346:65:F", None, None) } }))
        })
    {
        return None;
    }
    // Source and fallback are evaluated in the sole choice's outer domain.
    operands(slot)
        .into_iter()
        .any(|operand| {
            if let Operand::Computed {
                value,
                dependencies,
            } = operand
            {
                if !dependencies.is_empty() {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN business_event:356:16:356:39:F",
                        None,
                        None,
                    );
                }
                eager_table_aggregate(value, *binding_id)
            } else {
                false
            }
        })
        .then_some(*binding_id)
}

fn publish_inline_table_read(
    id: u64,
    acquisitions: &mut BTreeMap<String, serde_json::Value>,
    ctx: &mut crate::FormatCtx,
) {
    let label = ctx
        .acquisition_name(id)
        .expect_invariant("published SQL acquisition");
    acquisitions.remove(label);
    ctx.inline_table_acquisition(id);
}

pub(super) fn observations(
    project: &Project,
    entry: &EntryContext,
    result: &ExecutionResult,
    names: BTreeMap<String, String>,
) -> Result<BusinessObservations> {
    let states = result
        .source_state_bindings
        .iter()
        .map(|(&id, root)| (id, entry.qualified("E", root)))
        .collect::<BTreeMap<_, _>>();
    let arrays = entry.scalar_array_symbols();
    let identities = entry.source_identity_names(result);
    let heap_keys = entry.source_identity_keys(result, &identities);
    let mut names = names;
    let alternatives = &result.terminal;
    let projected_record = result.source_record_return.as_deref();
    // The Java boundary snapshots the declared, noncyclic record on each
    // normal return. Validate and render the merged contents,
    // not the internal reference token. Throws remain distinct.
    let returned = projected_record
        .map(|fields| b::array_lit(fields.iter().map(|(_, field)| field.clone()).collect()))
        .or_else(|| alternatives.value_on_normal_exit(&result.realtime_effects));
    let mut add_declared_paths = |expression: &Expr| {
        expression.walk(&mut |part| {
            if let Some(SymVarOrigin::Parameter { name, .. }) = part.as_sym_var() {
                if let Some(display) = entry.source_parameter_path(name) {
                    names.insert(name.clone(), display);
                }
            }
        });
    };
    if let Some(value) = &returned {
        add_declared_paths(value);
    }
    for alternative in alternatives.as_slice() {
        add_declared_paths(&alternative.guard);
        match &alternative.outcome {
            TerminalOutcome::Return(value)
            | TerminalOutcome::ThrowValue(realtime_state::DirectThrow { value, .. })
            | TerminalOutcome::Throw {
                payload: Some(value),
                ..
            } => add_declared_paths(value),
            TerminalOutcome::Throw { payload: None, .. } => {}
        }
    }
    for event in result.realtime_effects.events() {
        add_declared_paths(&event.guard);
        for arg in event.arguments() {
            add_declared_paths(arg);
        }
    }
    let mut ctx =
        crate::FormatCtx::for_business(names.clone(), states, &result.source_state_bindings);
    ctx.set_business_identities(identities.clone(), heap_keys.clone());
    ctx.set_failure_display_names(native_failure_display_names(project, entry));
    ctx.set_scalar_arrays(arrays.clone());
    ctx.set_record_arrays(entry.record_array_symbols());
    ctx.set_nested_arrays(entry.nested_array_symbols());
    let mut issued = BTreeSet::new();
    let mut effects = Vec::new();
    let mut acquisitions = BTreeMap::new();
    let inline_write_read = inline_table_read_in_state_write(result, returned.as_ref());
    let mut acquisition_names = (0..).filter_map(|index| {
        let label = format!("$a_{index}");
        (!entry.environment.contains_key(&label)).then_some(label)
    });
    let effect_guards = result
        .realtime_effects
        .events()
        .iter()
        .filter(|event| !matches!(event.operation, EffectOperation::Acquire { .. }))
        .map(|event| &event.guard)
        .collect::<Vec<_>>();
    let mut tables = result.source_tables.clone();
    let mut sql_exceptions = BTreeSet::new();
    let mut temporal_receipts = BTreeMap::new();
    let mut total_port_receipts = BTreeSet::new();
    let mut receipt_throw_partitions = Vec::new();
    let validate_output_ids = |expr: &Expr,
                               issued: &BTreeSet<u64>,
                               temporals: Option<&BTreeMap<u64, usize>>,
                               reference_assignment: Option<&str>,
                               nested_reference_write: bool,
                               returned_references: &BTreeMap<i64, usize>|
     -> Result<()> {
        let mut closed = true;
        let mut heap_operands: BTreeMap<i64, (usize, usize)> = returned_references
            .iter()
            .map(|(&id, &count)| (id, (0, count)))
            .collect();
        if let Some(domain) = reference_assignment {
            let mut pending = vec![expr];
            while let Some(value) = pending.pop() {
                if let Some((arms, fallback)) = value.as_total_case_when() {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_event.rs:225:76", None, None)
                }
                let Some(id) = value.as_heap_ref() else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_event.rs:230:57", None, None)
                };
                if domain == "number[]" {
                    let parameter = result
                        .source_identity_parameters
                        .get(&id)
                        .is_some_and(|name| arrays.contains(name));
                    if !parameter {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_event.rs:239:31", None, None);
                    }
                }
                heap_operands.entry(id).or_default().1 += 1;
            }
        }
        expr.walk(&mut |node| {
            if let Some(relation) = node.as_relation()
                .or_else(|| node.as_relation_aggregate().map(|(_, relation, _, _)| relation))
            {
                relation.visit_acquisitions(&mut |id| { closed &= issued.contains(&id); });
            }
            if let Some((source, _, field, ty)) = math::domains::relation::positional::field_projection(node) {
                let domain = if ty == math::Primitive::Boolean { "bool" } else { "number" };
                closed &= entry.has_record_array_field(source, field, domain);
            }
            if let Some((math::RelationAggregateKind::NthValue, super::RelationExpr::RecordProjection { source, field }, _, _)) =
                node.as_relation_aggregate()
            {
                closed &= entry.has_record_array_field(source, field, "number");
            }
            if let Some(id) = node.as_heap_ref() {
                closed &= identities.contains_key(&id);
                heap_operands.entry(id).or_default().0 += 1;
            }
            if let Some((math::BinOpKind::Eq | math::BinOpKind::Ne, left, right)) = node.as_binop()
            {
                let allowed = |value: &Expr, other: &Expr| {
                    value.is_null()
                        || value
                            .as_heap_ref()
                            .is_some_and(|id| identities.contains_key(&id))
                        || (match value.as_sym_var() {
                            Some(SymVarOrigin::Parameter {
                                name,
                                primitive_type,
                            }) => {
                                if primitive_type == "opaque_reference" {
                                    let nullable_input = other.is_null()
                                        && entry.source_parameter_domain(name).is_some_and(|domain| {
                                            domain == "number?"
                                                || domain.strip_suffix('?')
                                                    .is_some_and(|nominal| entry.nominal_fields(nominal).is_some())
                                        });
                                    normalizer_feedback::assert_invariant!(
                                        entry.parameter_type(name) == Some("unknown") || ({ normalizer_feedback::expect_condition(nullable_input, true, "coverage blind spot: edde73a59:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_event.rs:277:90"); true }),
                                        "opaque comparison needs an open input or a declared nullable input compared with null"
                                    );
                                    true
                                } else {
                                    false
                                }
                            }
                            _ => false,
                        })
                };
                if allowed(left, right) && allowed(right, left) {
                    for id in [left, right].iter().filter_map(|value| value.as_heap_ref()) {
                        heap_operands.entry(id).or_default().1 += 1;
                    }
                }
            }
            if let Some(origin) = node.as_sym_var() {
                closed &= match origin {
                    SymVarOrigin::Parameter { name, .. } => names.contains_key(name),
                    SymVarOrigin::External { binding_id, path, .. } => issued.contains(binding_id)
                        || result.source_state_bindings.get(binding_id)
                            .is_some_and(|root| entry.source_state_path(root, path)),
                    SymVarOrigin::Temporal { binding_id, primitive_type } =>
                        matches!(primitive_type.as_str(), "integer" | b::RECORD_TEMPORAL_TAG)
                        && temporals.is_some_and(|names| names.contains_key(binding_id)),
                };
            }
        });
        if nested_reference_write {
            let mut values = vec![expr];
            while let Some(value) = values.pop() {
                if let Some(id) = value.as_heap_ref() {
                    heap_operands.entry(id).or_default().1 += 1;
                } else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_event.rs:317:24", None, None)
                }
            }
        }
        // Bare source identities are public at checked reference-valued
        // fields and in identity tests, not as arbitrary heap handles.
        need(
            ({
                normalizer_feedback::expect_condition(closed, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_event.rs:328:13");
                true
            }) && heap_operands
                .values()
                .all(|(actual, allowed)| actual == allowed),
            "unbound local or external value in settled output",
        )
    };
    let validate_ids =
        |expr: &Expr, issued: &BTreeSet<u64>, temporals: Option<&BTreeMap<u64, usize>>| {
            validate_output_ids(expr, issued, temporals, None, false, &BTreeMap::new())
        };
    let event_identities = result
        .realtime_effects
        .observation_identities()
        .collect::<BTreeMap<_, _>>();
    let mut closed_ports = BTreeMap::new();
    for event in result.realtime_effects.events() {
        validate_ids(&event.guard, &issued, None)?;
        let (reference_assignment, nested_reference_write) = match &event.operation {
            EffectOperation::StateWrite { target: FieldWriteTarget::EntryState(path), .. } => {
                match path.split_first() {
                    Some((root, [])) => (entry.reference_state_root_domain(root), false),
                    Some((root, fields)) => (None, matches!(entry.state_shape_at(root, fields), Ok(None))),
                    None => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_event.rs:350:29", None, None),
                }
            }
            _ => (None, false),
        };
        for arg in event.arguments() {
            validate_output_ids(
                arg,
                &issued,
                None,
                reference_assignment,
                nested_reference_write,
                &BTreeMap::new(),
            )?;
        }
        // Port/state guard text is rendered before registering any receipt.
        // SQL uses its original expression formatter after projecting the SQL item.
        let condition = (!matches!(&event.operation, EffectOperation::Sql { .. })
            && event.guard.as_bool() != Some(true))
        .then(|| {
            let mut receipts = BTreeSet::new();
            event.guard.walk(&mut |node| {
                if let Some(SymVarOrigin::External { binding_id, .. }) = node.as_sym_var() {
                    receipts.insert(*binding_id);
                }
            });
            let guard = receipts
                .into_iter()
                .rev()
                .fold(event.guard.clone(), |guard, id| {
                    let Some((issued_on, response, spec)) = closed_ports.get(&id).copied() else {
                        return guard;
                    };
                    guarded_closed_return(&guard, issued_on, response, spec).unwrap_or(guard)
                });
            condition_text(&guard, &mut ctx)
        });
        let (label, mut item) = match &event.operation {
            EffectOperation::Acquire {
                acquisition,
                binding_id,
            } => {
                use super::realtime_state::Acquisition;
                let label = acquisition_names
                    .next()
                    .expect_invariant("finite source names leave an acquisition label available");
                // A cut in the published S sequence orders only events
                // that can actually occur with this observation. Keep the
                // absolute index of the last co-occurring earlier action;
                // an earlier disjoint action does not advance this cut.
                let action_position = || {
                    let co_occurs = |guard: &&Expr| {
                        math::normalize(b::and(event.guard.clone(), (**guard).clone())).as_bool()
                            != Some(false)
                    };
                    let earlier = effect_guards[..effects.len()].iter().rposition(co_occurs);
                    let later = effect_guards[effects.len()..].iter().any(co_occurs);
                    (earlier.is_some() || later).then(|| earlier.map_or(0, |i| i + 1))
                };
                let mut item = match acquisition {
                    Acquisition::Clock => {
                        let mut read = json!({
                            "kind": "acquisition", "operation": "N.currentTimeMillis", "type": "number"
                        });
                        if let Some(position) = action_position() {
                            read["afterS"] = json!(position);
                        }
                        read
                    }
                    Acquisition::Sql { sources, after } => {
                        let after = after
                            .iter()
                            .map(|(receipt, guard)| {
                                let Some(receipt) = ctx.receipt_name(*receipt) else {
                                    normalizer_feedback::unreachable!(
                                        "SQL acquisition dependencies name earlier ledger receipts"
                                    );
                                };
                                validate_ids(guard, &issued, None)?;
                                let mut dependency = json!({"result": receipt});
                                if guard.as_bool() != Some(true) {
                                    dependency["when"] = json!(condition_text(guard, &mut ctx));
                                }
                                Ok(dependency)
                            })
                            .collect::<Result<Vec<_>>>()?;
                        let source = if sources.len() == 1 {
                            json!(sources.first().expect_invariant("single SQL source"))
                        } else {
                            json!(sources)
                        };
                        let mut acquisition = json!({"kind": "acquisition", "source": source});
                        if inline_write_read != Some(*binding_id) {
                            if let Some(position) = action_position() {
                                acquisition["afterS"] = json!(position);
                            }
                        }
                        if !after.is_empty() {
                            acquisition["after"] = json!(after);
                        }
                        acquisition
                    }
                };
                if let Some(guard) = condition {
                    item["when"] = json!(guard);
                }
                {
                    if !(issued.insert(*binding_id)) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_event.rs:414:17", "duplicate environment acquisition identity"), None, None);
                    }
                };
                ctx.bind_acquisition(
                    *binding_id,
                    label.clone(),
                    event_identities
                        .get(binding_id)
                        .expect_invariant("an issued receipt retains its acquired identity")
                        .clone(),
                    event.guard.clone(),
                    matches!(acquisition, Acquisition::Sql { sources, .. } if sources.len() > 1),
                );
                if inline_write_read == Some(*binding_id) {
                    ctx.inline_table_acquisition(*binding_id);
                } else {
                    acquisitions.insert(label, item);
                }
                continue;
            }
            EffectOperation::Sql {
                statement: sql,
                receipt,
            } => {
                let (response, binding_id, receipt) = bind_receipt(
                    receipt,
                    &event.guard,
                    &event_identities,
                    &mut issued,
                    &mut ctx,
                );
                let mut item = ctx.with_business_evaluation_guard(&event.guard, |ctx| {
                    sql.project(event.arguments(), &receipt, &mut tables, ctx)
                })?;
                if event.guard.as_bool() != Some(true) {
                    item["when"] = json!(crate::format_expr_with_ctx(&event.guard, &mut ctx));
                }
                // Atomic SQL writes have one declared failure type, so its
                // complement names this exact receipt's normal completion.
                let failed = math::domains::completion::is_throw(response.clone(), sql.exception());
                let normal = math::normalize(b::not(failed));
                ctx.bind_normal_completion(binding_id, normal.clone());
                ctx.display_business_observation(
                    normal,
                    format!("completion.is_return({receipt})"),
                );
                ctx.display_business_observation(
                    math::domains::completion::value(response.clone(), math::Primitive::Number),
                    receipt.clone(),
                );
                sql_exceptions.insert(sql.exception());
                effects.push(item);
                continue;
            }
            EffectOperation::Port {
                id,
                receipt,
                completion: spec,
                declaration,
                source_identity,
            } => {
                let name = entry.external_type(id, &spec.returns)?;
                let (response, binding_id, output) = bind_receipt(
                    receipt,
                    &event.guard,
                    &event_identities,
                    &mut issued,
                    &mut ctx,
                );
                if spec.exceptions.len() > 1 {
                    closed_ports.insert(binding_id, (&event.guard, response, spec.as_ref()));
                }
                let variants = spec.throw_variants(response);
                if variants.len() > 1 {
                    // Only declared tags of this issued occurrence share a partition.
                    receipt_throw_partitions.push(
                        variants
                            .iter()
                            .map(|(_, failed)| failed.clone())
                            .collect::<Vec<_>>(),
                    );
                }
                if event.guard.as_bool() == Some(true) && !spec.throwing() {
                    total_port_receipts.insert(binding_id);
                    if !result.temporal_definitions.is_empty() {
                        temporal_receipts.insert(binding_id, (output.clone(), name));
                    }
                }
                if spec.returns != Ty::Unit {
                    let value = spec.tagged_value(response)?;
                    ctx.display_business_observation(value, output.clone());
                }
                let normal = spec.normal_condition(response);
                if normal.as_bool().is_none() {
                    ctx.bind_normal_completion(binding_id, normal.clone());
                    ctx.display_business_observation(
                        normal,
                        format!("completion.is_return({output})"),
                    );
                }
                let args = ctx.with_business_evaluation_guard(&event.guard, |ctx| {
                    event
                        .arguments()
                        .iter()
                        .enumerate()
                        .map(|(position, arg)| {
                            let parameter = declaration
                                .parameters
                                .get(position)
                                .ok_or("missing port parameter")?;
                            if let (Ty::Record(fields), Some(values)) =
                                (parameter, arg.as_array_lit())
                            {
                                normalizer_feedback::assert_invariant!(
                                    values.len() == fields.len(),
                                    "a checked port argument preserves its declared record fields"
                                );
                                let named = fields
                                    .keys()
                                    .cloned()
                                    .zip(values.iter().cloned())
                                    .collect::<Vec<_>>();
                                return Ok(crate::formatting::sql::business_value::format_record(
                                    arg, &named, ctx,
                                ));
                            }
                            Ok(crate::format_expr_with_ctx(arg, ctx))
                        })
                        .collect::<Result<Vec<_>>>()
                })?;
                let endpoint = if let Some(endpoint) = source_identity {
                    endpoint.clone()
                } else {
                    declaration.endpoint.clone()
                };
                (
                    "call",
                    json!({"external":endpoint,"args":args,"returns":name,"result":output}),
                )
            }
            EffectOperation::StateWrite { target, value } => {
                let value = match value.as_bool() {
                    Some(literal) => json!(literal),
                    None => json!(ctx.with_business_evaluation_guard(&event.guard, |ctx| {
                        crate::formatting::sql::business_value::format_value(value, ctx)
                    })),
                };
                let target = match target {
                    FieldWriteTarget::EntryState(path) => entry.state_name(path)?,
                    FieldWriteTarget::Parameter(path) => entry
                        .source_parameter_path(path)
                        .ok_or_else(|| fail("field write needs a declared parameter path"))?,
                };
                ("write", json!({"target":target,"value":value}))
            }
            EffectOperation::ParameterRecordWrite { target, fields, .. } => {
                let target = entry
                    .source_parameter_path(target)
                    .ok_or_else(|| fail("record write needs a declared parameter path"))?;
                let named = fields
                    .iter()
                    .cloned()
                    .zip(event.arguments().iter().cloned())
                    .collect::<Vec<_>>();
                let value = ctx.with_business_evaluation_guard(&event.guard, |ctx| {
                    crate::formatting::sql::business_value::format_record(
                        &b::array_lit(event.arguments().to_vec()),
                        &named,
                        ctx,
                    )
                });
                ("write", json!({"target":target,"value":value}))
            }
            EffectOperation::ArrayWrite { root, index, value } => {
                (need(
                    arrays.contains(root),
                    "array write needs a declared P or E root",
                )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/business_event.rs:496:1", None, None));
                let Some(name) = names.get(root) else {
                    normalizer_feedback::unreachable!(
                        "a borrowed array write uses its acquired parameter or state name"
                    );
                };
                let value = ctx.with_business_evaluation_guard(&event.guard, |ctx| {
                    crate::formatting::sql::business_value::format_value(value, ctx)
                });
                (
                    "write",
                    json!({"target":format!("{name}[{index}]"),"value":value}),
                )
            }
        };
        if let Some(guard) = condition {
            item["when"] = json!(guard);
        }
        let mut wrapper = json!({});
        wrapper[label] = item;
        effects.push(wrapper);
    }

    let publication = if result.temporal_definitions.is_empty() {
        super::temporal_graph::Publication::default()
    } else {
        // Validate the receipts this choice/fold actually reads. An
        // unrelated guarded action cannot make an acquired fallback partial.
        entry.publish_temporals(result, returned.as_ref(), &names, |id, path| {
            entry.acquired_state_path(result, id, path).or_else(|| {
                let (receipt, ty) = temporal_receipts.get(&id)?;
                let leaf = entry.declared_field_type(ty, path.iter().map(String::as_str))?;
                matches!(leaf, "number" | "bool" | "text" | "text?").then(|| {
                    std::iter::once(receipt.as_str())
                        .chain(path.iter().map(String::as_str))
                        .collect::<Vec<_>>()
                        .join(".")
                })
            })
        })?
    };
    let temporal_names = &publication.aliases;

    struct ObservedThrow {
        class: Option<String>,
        direct_type: Option<&'static str>,
        payload: Option<Expr>,
        object: Option<Expr>,
        guard: Expr,
    }
    let record_payload_fields = |class: &str, object: Option<&Expr>| {
        project.record_exception(class, entry).or_else(|| {
            object?;
            project.local_exception_fields(class, entry)
        })
    };
    let mut exceptions: Vec<ObservedThrow> = Vec::new();
    for alternative in alternatives.as_slice() {
        validate_ids(&alternative.guard, &issued, None)?;
        match &alternative.outcome {
            TerminalOutcome::Throw {
                class,
                payload,
                object,
            } => {
                if impossible_under_required_null(&alternative.guard) {
                    continue;
                }
                // A source exception object can carry its identity for catch
                // and rethrow without requiring a published value payload.
                if let Some(value) = payload {
                    let valid = if let Some(fields) = record_payload_fields(class, object.as_ref())
                    {
                        value
                            .as_array_lit()
                            .is_some_and(|values| values.len() == fields.len())
                    } else {
                        crate::exception_catalog::native_text_exception_type(class)
                            || project.text_exception(class)
                    };
                    need(valid, "exception payload outside closed typed entry")?;
                    if let Some((message, cause)) =
                        math::domains::completion::error_payload_parts(value)
                    {
                        if cause
                            .as_heap_ref()
                            .is_some_and(|id| result.native_failure_causes.contains_key(&id))
                        {
                            // A certified freshly allocated cause is published
                            // as a constructor, never as a bare heap identity.
                            validate_ids(message, &issued, None)?;
                        } else {
                            validate_ids(value, &issued, None)?;
                        }
                    } else {
                        validate_ids(value, &issued, None)?;
                    }
                } else {
                    normalizer_feedback::expect_condition(
                        project.type_only_exception(
                            crate::exception_catalog::java_completion_class(class),
                        ),
                        true,
                        "unobserved condition R361",
                    );
                }
                if let Some(prior) = exceptions.iter_mut().find(|prior| {
                    prior.class.as_deref() == Some(class)
                        && &prior.payload == payload
                        && &prior.object == object
                }) {
                    prior.guard =
                        math::normalize(b::or(prior.guard.clone(), alternative.guard.clone()));
                } else {
                    exceptions.push(ObservedThrow {
                        class: Some(class.clone()),
                        direct_type: None,
                        payload: payload.clone(),
                        object: object.clone(),
                        guard: alternative.guard.clone(),
                    });
                }
            }
            TerminalOutcome::ThrowValue(realtime_state::DirectThrow { value, ty }) => {
                validate_ids(value, &issued, None)?;
                let inferred = direct_thrown_type(value);
                let direct_type = if inferred != "unknown" {
                    inferred
                } else {
                    match ty {
                        Ty::Bool => "bool",
                        Ty::Integer | Ty::Decimal => "number",
                        Ty::Text => "text",
                        Ty::UnknownInput => "unknown",
                        _ => normalizer_feedback::unreachable!(
                            "nonliteral classless throws retain an admitted primitive domain"
                        ),
                    }
                };
                if let Some(prior) = exceptions.iter_mut().find(|prior| {
                    prior.direct_type == Some(direct_type) && prior.payload.as_ref() == Some(value)
                }) {
                    prior.guard =
                        math::normalize(b::or(prior.guard.clone(), alternative.guard.clone()));
                } else {
                    exceptions.push(ObservedThrow {
                        class: None,
                        direct_type: Some(direct_type),
                        payload: Some(value.clone()),
                        object: None,
                        guard: alternative.guard.clone(),
                    });
                }
            }

            TerminalOutcome::Return(value) => {
                if projected_record.is_none() {
                    validate_ids(value, &issued, Some(temporal_names))?;
                }
            }
        }
    }
    let completion_classes = result
        .realtime_effects
        .total_failure_contracts()
        .collect::<BTreeMap<_, _>>();
    let public_guards = crate::canonical_names::CanonicalNames {
        heap: &heap_keys,
        completion_classes: Some(&completion_classes),
        external: Some(ctx.observation_identities()),
        total_temporals: None,
        acquired_lengths: Some(&result.acquired_lengths),
        temporals: None,
    };
    for ObservedThrow { guard, .. } in &mut exceptions {
        let stable_guard = math::normalize_with(guard.clone(), &public_guards);
        let stable_guard =
            if stable_guard.has_case_when() && entry.uses_total_boolean_projection(&stable_guard) {
                math::normalize_with(stable_guard, entry)
            } else {
                stable_guard
            };
        *guard = math::normalize::canonical_terminal_guard(stable_guard);
    }
    exceptions.retain(|throw| throw.guard.as_bool() != Some(false));
    // PERS-05 applies equally to typed payloads and to type-only exits.
    // A proof about two tags concerns the same acquired receipt only.
    let reorderable = exceptions.iter().enumerate().all(
        |(
            i,
            ObservedThrow {
                guard: left_guard, ..
            },
        )| {
            exceptions[i + 1..].iter().all(
                |ObservedThrow {
                     guard: right_guard, ..
                 }| {
                    let tagged_disjoint = receipt_throw_partitions.iter().any(|tags| {
                        tags.iter().any(|left| {
                            requires_completion_tag(left_guard, left)
                                && tags.iter().any(|right| {
                                    left != right && requires_completion_tag(right_guard, right)
                                })
                        })
                    });
                    tagged_disjoint
                        || math::normalize(b::and(left_guard.clone(), right_guard.clone()))
                            .as_bool()
                            == Some(false)
                        || b::total_boolean_inputs_imply(left_guard, &b::not(right_guard.clone()))
                },
            )
        },
    );
    if reorderable {
        let identities = ctx.observation_identities();
        let public = crate::canonical_names::CanonicalNames {
            heap: &heap_keys,
            completion_classes: None,
            external: Some(identities),
            total_temporals: None,
            acquired_lengths: Some(&result.acquired_lengths),
            temporals: None,
        };
        exceptions.sort_by_cached_key(|throw| {
            (
                throw
                    .class
                    .clone()
                    .or_else(|| throw.direct_type.map(str::to_owned))
                    .expect_invariant("every published throw has a nominal or direct type"),
                throw.payload.as_ref().map(|value| {
                    if let Some((message, cause)) =
                        math::domains::completion::error_payload_parts(value)
                    {
                        if let Some(nominal) = cause
                            .as_heap_ref()
                            .and_then(|id| result.native_failure_causes.get(&id))
                        {
                            let public_construction = b::array_lit(vec![b::lit_str(nominal)]);
                            let public_payload = math::domains::completion::error_payload(
                                message.clone(),
                                public_construction,
                            );
                            return math::canonical_order_key(&public_payload, &public);
                        }
                    }
                    math::canonical_order_key(value, &public)
                }),
                math::canonical_order_key(&throw.guard, &public),
            )
        });
    }
    if returned.is_none() {
        if let [ObservedThrow {
            payload: Some(payload),
            guard: condition,
            ..
        }] = exceptions.as_slice()
        {
            if ({
                if condition.as_bool() == Some(true) {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB business_event:1110:16:1110:49:F",
                        None,
                        None,
                    )
                }
            }) {
                if let Some(id) = inline_table_read(result, payload, None) {
                    publish_inline_table_read(id, &mut acquisitions, &mut ctx);
                }
            }
        }
    }
    fn direct_thrown_type(value: &Expr) -> &'static str {
        match value.as_lit() {
            Some(math::Lit::Null) => "null",
            Some(math::Lit::Undefined) => "undefined",
            Some(math::Lit::Str(_) | math::Lit::StrUnits(_) | math::Lit::InternedText(_)) => "text",
            Some(math::Lit::Bool(_)) => "bool",
            Some(math::Lit::Int(_) | math::Lit::BigInt(_)) => "number",
            None if matches!(
                math::domains::decimal::view(value),
                Some(math::domains::decimal::View::Literal(..))
            ) =>
            {
                "number"
            }
            None => "unknown",
        }
    }
    let throws: Vec<_> = exceptions
        .into_iter()
        .map(
            |ObservedThrow {
                 class: name,
                 direct_type,
                 payload,
                 object,
                 guard: cond,
             }| {
                let guard = if name
                    .as_ref()
                    .is_some_and(|name| sql_exceptions.contains(&name.as_str()))
                {
                    crate::format_expr_with_ctx(&cond, &mut ctx)
                } else {
                    condition_text(&cond, &mut ctx)
                };
                fn allows_null_text(value: &Expr) -> bool {
                    ({
                        if value.is_null() {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB business_event:1153:21:1153:36:T",
                                None,
                                None,
                            )
                        } else {
                            false
                        }
                    }) || value.text_value_nullable() == Some(true)
                        || value.as_case_when().is_some_and(|branches| {
                            branches.iter().any(|(_, value)| allows_null_text(value))
                        })
                }
                let payload_type = payload.as_ref().map(|value| {
                    if let Some(direct_type) = direct_type {
                        return direct_type.into();
                    }
                    if math::domains::completion::error_payload_parts(value).is_some() {
                        return "tuple".into();
                    }
                    if let Some(name) = name.as_ref() {
                        if record_payload_fields(name, object.as_ref()).is_some() {
                            return name.clone();
                        }
                        let text = project.text_exception(name)
                            || crate::exception_catalog::native_text_exception_type(name);
                        if text {
                            // Choose the acquired payload's IR type, not the
                            // constructor's registered message carrier.
                            return if value.is_null() {
                                "null"
                            } else if allows_null_text(value) {
                                "text?"
                            } else {
                                "text"
                            }
                            .into();
                        }
                        if let Some(ty) = project
                            .exceptions
                            .get(name)
                            .filter(|ty| ty.as_str() != "unit")
                        {
                            return ty.clone();
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB business_event:1181:32:1181:40:F",
                                None,
                                None,
                            )
                        }
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB business_event:1166:28:1166:38:F",
                            None,
                            None,
                        )
                    }
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] thrown value lacks a published class layout",
                        None,
                        None,
                    )
                });
                let declared_type = name
                    .as_deref()
                    .map(|identity| {
                        if identity == crate::exception_catalog::JAVA_CAST_TYPE_MISMATCH {
                            "TypeMismatch".to_owned()
                        } else {
                            ctx.failure_display_name(identity).to_owned()
                        }
                    })
                    .or_else(|| payload_type.clone())
                    .unwrap_or_else(|| "unknown".into());
                let mut record = json!({"type":declared_type});
                if guard != "true" {
                    record["when"] = json!(guard);
                }
                if let Some(value) = payload {
                    let rendered_payload = ctx.with_business_evaluation_guard(&cond, |ctx| {
                        if let Some((message, cause)) =
                            math::domains::completion::error_payload_parts(&value)
                        {
                            let message = crate::format_expr_with_ctx(message, ctx);
                            let cause = if let Some(nominal) = cause
                                .as_heap_ref()
                                .and_then(|id| result.native_failure_causes.get(&id))
                            {
                                format!("NEW {} {{}}", ctx.failure_display_name(nominal))
                            } else {
                                crate::format_expr_with_ctx(cause, ctx)
                            };
                            return format!(r#"{{"message": {message}, "cause": {cause}}}"#);
                        }
                        if let Some((class, fields)) = name.as_ref().and_then(|class| {
                            record_payload_fields(class, object.as_ref())
                                .map(|fields| (class, fields))
                        }) {
                            if let Some(reference) = object.as_ref() {
                                if let Some(id) = reference.as_heap_ref() {
                                    if identities.contains_key(&id) {
                                        normalizer_feedback::raise(
                                            normalizer_feedback::PanicKind::Unexpected,
                                            "[盲点暴力改写] DFE event-return-issued-reference",
                                            None,
                                            None,
                                        );
                                    }
                                } else {
                                    normalizer_feedback::raise(
                                        normalizer_feedback::PanicKind::Unexpected,
                                        "[盲点暴力改写] DFF exception-record-local-id",
                                        None,
                                        None,
                                    );
                                }
                            } else {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFF exception-record-reference",
                                    None,
                                    None,
                                );
                            }
                            let values = value
                                .as_array_lit()
                                .expect_invariant("checked exception record");
                            let pairs = fields
                                .keys()
                                .zip(values)
                                .map(|(field, value)| {
                                    format!("{field}: {}", crate::format_expr_with_ctx(value, ctx))
                                })
                                .collect::<Vec<_>>();
                            let class = ctx.failure_display_name(class);
                            return if pairs.is_empty() {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFE event-return-empty-record",
                                    None,
                                    None,
                                )
                            } else {
                                format!("NEW {class} {{ {} }}", pairs.join(", "))
                            };
                        }
                        crate::format_expr_with_ctx(&value, ctx)
                    });
                    record["payload"] = json!(rendered_payload);
                    if let Some(ty) = payload_type.filter(|ty| ty != &declared_type) {
                        record["payload_type"] = json!(ty);
                    }
                }
                record
            },
        )
        .collect();
    let returned = if let Some(returned) = returned {
        let mut references = BTreeMap::new();
        let layout = entry.nominal_fields(entry.return_type().trim_end_matches('?'));
        if let Some((fields, layout)) = projected_record.zip(layout) {
            for (field, value) in fields {
                let Some(domain) = layout.get(field) else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] published exception payload has no field layout",
                        None,
                        None,
                    );
                };
                let nominal = domain.trim_end_matches('?');
                if entry.nominal_fields(nominal).is_none() {
                    continue;
                }
                let mut leaves = vec![value];
                while let Some(value) = leaves.pop() {
                    if let Some((arms, fallback)) = value.as_total_case_when() {
                        leaves.extend(arms.iter().map(|(_, value)| value));
                        leaves.push(fallback);
                    } else if let Some(id) = value.as_heap_ref() {
                        if result
                            .source_identity_parameters
                            .get(&id)
                            .and_then(|name| entry.parameter_type(name))
                            .is_some_and(|declared| declared.trim_end_matches('?') == nominal)
                        {
                            *references.entry(id).or_insert(0) += 1;
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFE event-scene-parameter-identity-mismatch",
                                None,
                                None,
                            );
                        }
                    }
                }
            }
        }
        validate_output_ids(
            &returned,
            &issued,
            Some(temporal_names),
            None,
            false,
            &references,
        )?;
        // Supply settled observation identities to normalization, without
        // using the renderer's receipt ordinals as ordering keys.
        let mut reads_total_integer_field = false;
        if temporal_names.is_empty() {
            returned.walk(&mut |value| {
                if let Some(SymVarOrigin::External {
                    binding_id,
                    path,
                    primitive_type,
                }) = value.as_sym_var()
                {
                    reads_total_integer_field |= primitive_type == "integer"
                        && !path.is_empty()
                        && total_port_receipts.contains(binding_id);
                }
            });
        }
        let normal_domain = math::normalize(
            alternatives
                .as_slice()
                .iter()
                .filter(|alternative| matches!(&alternative.outcome, TerminalOutcome::Return(_)))
                .fold(b::lit_bool(false), |domain, alternative| {
                    b::or(domain, alternative.guard.clone())
                }),
        );
        let returned = if completion_classes.is_empty()
            && temporal_names.is_empty()
            && !reads_total_integer_field
            && !returned.has_heap_ref()
            && result.acquired_lengths.is_empty()
        {
            returned
        } else {
            let observation_identities = ctx.observation_identities();
            super::temporal_graph::validate_reads_in_domain(
                &returned,
                &normal_domain,
                &result.temporal_definitions,
            )?;
            let normalized = math::normalize_with(
                returned,
                &crate::canonical_names::CanonicalNames {
                    heap: &heap_keys,
                    completion_classes: Some(&completion_classes),
                    external: Some(observation_identities),
                    total_temporals: Some(&publication.total),
                    acquired_lengths: Some(&result.acquired_lengths),
                    temporals: Some(temporal_names),
                },
            );
            super::temporal_graph::validate_reads_in_domain(
                &normalized,
                &normal_domain,
                &result.temporal_definitions,
            )?;
            normalized
        };
        let returned = if entry.return_type() == "bool" {
            math::normalize::compact_total_input_boolean_value(returned, &math::DefaultSortContext)
        } else {
            returned
        };
        let projected_inputs = (entry.uses_total_boolean_projection(&returned)
            || entry.uses_total_boolean_projection(&normal_domain))
        .then_some(entry as &dyn math::SortContext);
        let returned = math::normalize::canonicalize_boolean_case_in_domain(
            returned,
            &normal_domain,
            projected_inputs,
        );
        let returned = math::normalize::normalize_protected_return_choice(returned);
        if throws.is_empty() {
            if let Some(id) = inline_table_read(result, &returned, Some(&publication)) {
                publish_inline_table_read(id, &mut acquisitions, &mut ctx);
            }
        }
        ctx.set_temporal_names(publication.aliases);
        ctx.set_relation_slots(publication.slots);
        Some(
            ctx.with_business_evaluation_guard(&normal_domain, |ctx| -> Result<_> {
                Ok(if let Some(fields) = projected_record {
                    if !returned
                        .as_array_lit()
                        .is_some_and(|values| values.len() == fields.len())
                    {
                        normalizer_feedback::unreachable!(
                            "normalization preserves the projected array and its field count"
                        );
                    }
                    crate::formatting::sql::business_value::format_record(&returned, fields, ctx)
                } else if entry.return_type() == "void" {
                    need(returned.is_null(), "non-void return in void event")?;
                    "void".into()
                } else {
                    crate::formatting::sql::business_value::format_value(&returned, ctx)
                })
            })?,
        )
    } else {
        // The terminal alternatives were proved exhaustive; without a
        // return, every alternative is an observed business throw.
        None
    };
    Ok(BusinessObservations {
        tables,
        returned,
        effects,
        acquisitions,
        throws,
    })
}
