//! Typed business object identities share the execution store. A borrowed
//! object's scalar content keeps its input origin, while writes to a fresh
//! object are projected only when its content crosses the entry boundary.
use super::*;
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_ir::carrier::Field;

const INLINE_STATE_RECORD: &str = "<inline-state-record>";

#[derive(Clone)]
enum Origin {
    Parameter {
        path: String,
        nullable: bool,
    },
    State {
        binding: u64,
        path: Vec<String>,
        nullable: bool,
    },
    Allocation,
    // An object acquired before the invocation is never presumed fresh
    // with respect to a borrowed input.
    Assembly,
    EntryReceiver,
}

enum BorrowedRoot<ParameterPath, StatePath> {
    Parameter(ParameterPath),
    State(u64, StatePath),
}

fn borrowed_root(origin: &Origin) -> Option<BorrowedRoot<&str, &[String]>> {
    match origin {
        Origin::Parameter { path, .. } => Some(BorrowedRoot::Parameter(path)),
        Origin::State { binding, path, .. } => Some(BorrowedRoot::State(*binding, path)),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:38:14", None, None),
    }
}

#[derive(Default)]
pub(super) struct SourceObjects {
    objects: BTreeMap<i64, (String, Origin)>,
    pub(super) startup_complete: bool,
    entry_receiver: Option<i64>,
    borrowed_fields: BTreeMap<(i64, String), i64>,
    executable_reference_fields: BTreeMap<(i64, String), (String, bool)>,
    parameter_record_writes: BTreeMap<i64, Expr>,
    pub(super) state_bindings: BTreeMap<u64, String>,
    pub(super) compared_parameters: BTreeMap<i64, String>,
    pub(super) compared_states: BTreeMap<i64, (u64, Vec<String>)>,
}
impl SourceObjects {
    pub(super) fn allows_scalar_write(&self, id: i64) -> bool {
        !(self.startup_complete
            && self
                .objects
                .get(&id)
                .is_some_and(|(_, origin)| matches!(origin, Origin::Assembly)))
    }

    pub(super) fn parameter_record_was_written(&self, identity: i64, path: &Expr) -> bool {
        self.parameter_record_writes
            .get(&identity)
            .is_some_and(|guard| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:66:34", None, None) })
    }

    pub(super) fn allocation_owner(&self, reference: &Expr) -> Option<&str> {
        let (owner, origin) = self.objects.get(&reference.as_heap_ref()?)?;
        matches!(origin, Origin::Allocation).then_some(owner.as_str())
    }

    pub(super) fn dispatch_owner(&self, reference: &Expr) -> Option<&str> {
        let (owner, origin) = self.objects.get(&reference.as_heap_ref()?)?;
        matches!(origin, Origin::Allocation | Origin::Assembly).then_some(owner.as_str())
    }

    pub(super) fn is_entry_receiver(&self, value: &Expr) -> bool {
        value
            .as_heap_ref()
            .and_then(|id| self.objects.get(&id))
            .is_some_and(|(_, origin)| matches!(origin, Origin::EntryReceiver))
    }

    pub(super) fn nominal_owner(&self, reference: &Expr) -> Option<&str> {
        self.objects
            .get(&reference.as_heap_ref()?)
            .map(|(name, _)| name.as_str())
    }

    pub(super) fn borrowed_parameter(&self, reference: &Expr) -> Option<(&str, &str)> {
        let (owner, Origin::Parameter { path, .. }) =
            self.objects.get(&reference.as_heap_ref()?)?
        else {
            return None;
        };
        Some((owner, path))
    }

    pub(super) fn borrowed_state_field(
        &self,
        reference: &Expr,
        field: &str,
    ) -> Option<Vec<String>> {
        let (_, Origin::State { binding, path, .. }) =
            self.objects.get(&reference.as_heap_ref()?)?
        else {
            return None;
        };
        Some(
            std::iter::once(self.state_bindings.get(binding)?.clone())
                .chain(path.iter().cloned())
                .chain(std::iter::once(field.to_owned()))
                .collect(),
        )
    }

    // Fresh local allocations cannot equal an identity acquired from the
    // entry snapshot. Private heap IDs alone do not prove this relation.
    fn fresh_and_acquired(&self, left: &Expr, right: &Expr) -> bool {
        let origin = |value: &Expr| {
            value
                .as_heap_ref()
                .and_then(|id| self.objects.get(&id))
                .map(|(_, origin)| origin)
        };
        matches!(
            (origin(left), origin(right)),
            (
                Some(Origin::Allocation),
                Some(
                    Origin::Parameter { .. }
                        | Origin::State { .. }
                        | Origin::Assembly
                        | Origin::EntryReceiver
                )
            ) | (
                Some(
                    Origin::Parameter { .. }
                        | Origin::State { .. }
                        | Origin::Assembly
                        | Origin::EntryReceiver
                ),
                Some(Origin::Allocation)
            )
        )
    }

    pub(super) fn heap_binding_keys(&self) -> BTreeMap<i64, math::HeapBindingIdentity> {
        // Array identities are registered in the comparison ledger rather
        // than the nominal-object table.
        let mut bindings: BTreeMap<_, _> = self
            .compared_parameters
            .iter()
            .map(|(&id, path)| {
                (
                    id,
                    math::HeapBindingIdentity::Parameter(
                        path.split('.').map(str::to_owned).collect(),
                    ),
                )
            })
            .collect();
        bindings.extend(self.compared_states.iter().map(|(&id, (binding, path))| {
            let mut fields = vec![self
                .state_bindings
                .get(binding)
                .expect_invariant("a compared state retains its source binding")
                .clone()];
            fields.extend(path.iter().cloned());
            (id, math::HeapBindingIdentity::EntrySnapshot(fields))
        }));
        bindings.extend(self.objects.iter().filter_map(|(&id, (_, origin))| {
            let identity = match origin {
                Origin::Parameter { path, .. } => math::HeapBindingIdentity::Parameter(
                    path.split('.').map(str::to_owned).collect(),
                ),
                Origin::State { binding, path, .. } => {
                    let mut fields = vec![self.state_bindings.get(binding)?.clone()];
                    fields.extend(path.iter().cloned());
                    math::HeapBindingIdentity::EntrySnapshot(fields)
                }
                Origin::Allocation | Origin::Assembly | Origin::EntryReceiver => return None,
            };
            Some((id, identity))
        }));
        bindings
    }

    fn knows_reference_operand(&self, value: &Expr) -> bool {
        value.is_null()
            || self.owns(value)
            || ({
                normalizer_feedback::expect_condition(Self::is_open_parameter(value), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:193:16");
                false
            })
            || math::domains::source_type_guard::widened_text_content(value).is_some()
            || math::domains::source_type_guard::boxed_primitive_content(value).is_some()
    }

    fn is_open_parameter(value: &Expr) -> bool {
        matches!(value.as_sym_var(), Some(SymVarOrigin::Parameter { primitive_type, .. })
            if ({ normalizer_feedback::expect_condition(primitive_type == "opaque_reference", true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:198:16"); true }))
    }

    pub(super) fn has_complete_reference_partition(&self, value: &Expr) -> bool {
        value.as_total_case_when().is_some_and(|(arms, fallback)| {
            ({ normalizer_feedback::expect_condition(arms.iter()
                .all(|(_, identity)| self.knows_reference_operand(identity)), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:205:13"); true })
                && self.knows_reference_operand(fallback)
        })
    }

    pub(super) fn owns(&self, reference: &Expr) -> bool {
        reference
            .as_heap_ref()
            .is_some_and(|id| self.objects.contains_key(&id))
    }
}

impl Engine<'_> {
    fn install_borrowed_executable_layout(
        &mut self,
        id: i64,
        nominal: &str,
        origin: BorrowedRoot<String, Vec<String>>,
        nullable: bool,
        fields: &BTreeMap<String, String>,
    ) -> Result<()> {
        let context = self.entry_context;
        let mut installed = BTreeMap::new();
        for (field, domain) in fields {
            let optional_parameter = matches!(&origin, BorrowedRoot::Parameter(_))
                && context
                    .types
                    .get(nominal)
                    .is_some_and(|record| record.optional_fields.contains(field));
            let optional_union = optional_parameter
                .then(|| domain.strip_suffix(" | undefined"))
                .flatten();
            let scalar = match optional_union.unwrap_or(domain) {
                "number" if context.dense_state_numbers => {
                    Some((Ty::Decimal, ScalarSymbolType::ExactDecimal))
                }
                "number" => Some((Ty::Integer, ScalarSymbolType::Integer)),
                "bool" => Some((Ty::Bool, ScalarSymbolType::Boolean)),
                "text" => Some((Ty::Text, ScalarSymbolType::Text)),
                "text?" => Some((Ty::Text, ScalarSymbolType::NullableText)),
                "unknown" => Some((Ty::UnknownInput, ScalarSymbolType::OpaqueReference)),
                _ => None,
            };
            let constant = if let Some((ty, kind)) = scalar {
                let (ty, kind) = if optional_union.is_some() {
                    (
                        Ty::Union(vec![ty, Ty::Undefined]),
                        ScalarSymbolType::TypedUnion,
                    )
                } else {
                    (ty, kind)
                };
                let value = match &origin {
                    BorrowedRoot::Parameter(path) => b::param(format!("{path}.{field}"), kind),
                    BorrowedRoot::State(binding, path) => b::sym_e_path(
                        *binding,
                        path.iter()
                            .cloned()
                            .chain(std::iter::once(field.clone()))
                            .collect(),
                        kind,
                    ),
                };
                AdmittedConstant { ty, value }
            } else {
                let target = domain.trim_end_matches('?');
                (need(
                    context.nominal_fields(target).is_some(),
                    "undeclared borrowed reference layout",
                )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/source_objects.rs:223:1", None, None));
                self.source_objects
                    .executable_reference_fields
                    .insert((id, field.clone()), (target.into(), target != domain));
                AdmittedConstant {
                    ty: Ty::Ref,
                    value: b::lit_null(),
                }
            };
            installed.insert(field.clone(), constant);
        }
        let origin = match origin {
            BorrowedRoot::Parameter(path) => Origin::Parameter { path, nullable },
            BorrowedRoot::State(binding, path) => Origin::State {
                binding,
                path,
                nullable,
            },
        };
        self.source_objects
            .objects
            .insert(id, (nominal.into(), origin));
        self.local_object_layouts.insert(id, installed);
        Ok(())
    }

    pub(super) fn bind_executable_state_object(
        &mut self,
        id: i64,
        binding: u64,
        nominal: &str,
        fields: &BTreeMap<String, String>,
    ) -> Result<Value> {
        if !self.local_object_layouts.contains_key(&id) {
            (self.install_borrowed_executable_layout(
                id,
                nominal,
                BorrowedRoot::State(binding, Vec::new()),
                false,
                fields,
            )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/source_objects.rs:263:1", None, None));
        }
        Ok(Value::Term(Ty::Ref, b::heap_ref(id)))
    }

    pub(super) fn bind_inline_state_object(
        &mut self,
        id: i64,
        binding: u64,
        fields: &BTreeMap<String, Field>,
        dense_numbers: bool,
    ) -> Value {
        if !self.local_object_layouts.contains_key(&id) {
            self.install_inline_state_layout(id, binding, Vec::new(), fields, dense_numbers);
        }
        Value::Term(Ty::Ref, b::heap_ref(id))
    }

    fn install_inline_state_layout(
        &mut self,
        id: i64,
        binding: u64,
        path: Vec<String>,
        fields: &BTreeMap<String, Field>,
        dense_numbers: bool,
    ) {
        let mut layout = BTreeMap::new();
        for (field, shape) in fields {
            let mut field_path = path.clone();
            field_path.push(field.clone());
            let (ty, value) = match shape {
                Field::Record(fields) => {
                    let child = self.heap.new_path_object().id();
                    self.install_inline_state_layout(
                        child,
                        binding,
                        field_path,
                        fields,
                        dense_numbers,
                    );
                    (Ty::Ref, b::heap_ref(child))
                }
                // These leaves are acquired only by the guarded state-read
                // operation, not installed as required object slots.
                Field::Optional(_) => normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFN source_objects:347:39:347:47:L",
                    None,
                    None,
                ),
                Field::Leaf(domain) => {
                    let (ty, scalar) = super::actions::adapter_state_domain(domain, dense_numbers);
                    (ty, b::sym_e_path(binding, field_path, scalar))
                }
            };
            layout.insert(field.clone(), AdmittedConstant { ty, value });
        }
        let origin = Origin::State {
            binding,
            path,
            nullable: false,
        };
        self.source_objects
            .objects
            .insert(id, (INLINE_STATE_RECORD.into(), origin));
        self.local_object_layouts.insert(id, layout);
    }

    pub(super) fn observe_stored_reference(&mut self, value: &Expr) -> Result<()> {
        if value.is_null() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:348:28", None, None)
        }
        if let Some((arms, fallback)) = value.as_total_case_when() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:351:68", None, None)
        }
        let id = value
            .as_heap_ref()
            .ok_or_else(|| fail("a state record write needs an acquired reference"))?;
        let origin = self
            .source_objects
            .objects
            .get(&id)
            .and_then(|(_, origin)| borrowed_root(origin));
        match origin {
            Some(BorrowedRoot::Parameter(path)) => {
                self.source_objects.compared_parameters.insert(id, path.to_owned());
            }
            Some(BorrowedRoot::State(binding, path)) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:365:57", None, None) }
            None => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:368:21", None, None),
        }
        Ok(())
    }

    pub(super) fn observe_parameter_record_write(
        &mut self,
        guard: Expr,
        root: &str,
        field: &str,
        value: Expr,
    ) -> Result<()> {
        let nominal = self
            .entry_context
            .source_parameter_field_type(root, field)
            .ok_or_else(|| fail("record write needs a declared parameter field"))?
            .trim_end_matches('?');
        let fields = self
            .entry_context
            .nominal_fields(nominal)
            .ok_or_else(|| fail("record write needs a declared record layout"))?;
        for (active, reference) in self.local_object_choices(Value::Term(Ty::Ref, value), guard)? {
            {
                if !(self.source_objects.allocation_owner(&reference) == Some(nominal)) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:379:13", "record write needs a fresh object with the declared parameter field type"), None, None);
                }
            };
            let mut snapshot = Vec::with_capacity(fields.len());
            for (name, domain) in fields {
                {
                    if !(matches!(domain.as_str(), "number" | "bool" | "text" | "text?")) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:385:17", "record write needs a layout of observable scalar fields"), None, None);
                    }
                };
                let value = self
                    .read_guarded_source_scalar(&reference, name, &active)?
                    .scalar()?;
                {
                    if !(({ normalizer_feedback::expect_condition(domain != "text", true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:404:21"); true }) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:386:222", None, None)) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:392:17", "record write needs initialized text fields"), None, None); }
                };
                snapshot.push((name.clone(), value));
            }
            let id = reference
                .as_heap_ref()
                .expect_invariant("an acquired record has a reference");
            let write = self.source_objects.parameter_record_writes.entry(id);
            write
                .and_modify(|earlier| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:414:39", None, None) })
                .or_insert_with(|| active.clone());
            self.realtime_effects.write_parameter_record(
                active,
                format!("{root}.{field}"),
                snapshot,
            );
        }
        Ok(())
    }

    pub(super) fn borrowed_record_state_value(
        &mut self,
        value: &Value,
        nominal: &str,
        path: &Expr,
    ) -> Result<Expr> {
        need(
            value.ty() == Ty::Ref,
            "record state assignment requires an acquired reference",
        )?;
        let mut choices = self.local_object_choices(value.clone(), path.clone())?;
        for (guard, reference) in &choices {
            let null = self.source_object_null(reference);
            {
                if !(({
                    normalizer_feedback::expect_condition(!reference.is_null(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:438:17");
                    true
                }) && ({
                    normalizer_feedback::expect_condition(self.condition_under_path(null, guard).as_bool() == Some(false), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:415:222");
                    true
                })) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:424:13", "record state assignment requires a non-null reference"), None, None);
                }
            };
            let id = reference.as_heap_ref().unwrap_invariant();
            let Some((owner, origin)) = self.source_objects.objects.get(&id) else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "record state assignment needs an acquired source object",
                    None,
                    None,
                );
            };
            need(
                owner == nominal,
                "record state assignment needs its declared nominal type",
            )?;
            match borrowed_root(origin) {
                Some(BorrowedRoot::Parameter(path)) => {
                    self.source_objects.compared_parameters.insert(id, path.to_owned());
                }
                Some(BorrowedRoot::State(binding, path)) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:449:61", None, None) }
                None => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:452:25", None, None),
            }
        }
        let (_, fallback) = choices
            .pop()
            .expect_invariant("a live reference has an acquired choice");
        Ok(if choices.is_empty() {
            fallback
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:456:52", None, None)
        })
    }

    fn acquire_declared_child(&mut self, parent: i64, field: &str) -> Result<()> {
        let slot = (parent, field.to_owned());
        let Some((nominal, nullable)) = self
            .source_objects
            .executable_reference_fields
            .get(&slot)
            .cloned()
        else {
            return Ok(());
        };
        if self.source_objects.borrowed_fields.contains_key(&slot) {
            return Ok(());
        }
        let origin = match self
            .source_objects
            .objects
            .get(&parent)
            .map(|(_, origin)| origin)
        {
            Some(Origin::Parameter { path, .. }) => {
                BorrowedRoot::Parameter(format!("{path}.{field}"))
            }
            Some(Origin::State { binding, path, .. }) => BorrowedRoot::State(
                *binding,
                path.iter()
                    .cloned()
                    .chain(std::iter::once(field.to_owned()))
                    .collect(),
            ),
            // The sole slot installer registers this exact borrowed owner
            // before returning; failed installation stops execution.
            _ => normalizer_feedback::unreachable!("registered child slot has no borrowed owner"),
        };
        let fields = self
            .entry_context
            .nominal_fields(&nominal)
            .unwrap_or_else(|| {
                normalizer_feedback::unreachable!(
                    "registered borrowed child must retain its checked nominal layout"
                )
            })
            .clone();
        let child = self.heap.new_path_object().id();
        self.install_borrowed_executable_layout(child, &nominal, origin, nullable, &fields)?;
        self.source_objects.borrowed_fields.insert(slot, child);
        self.local_object_layouts
            .get_mut(&parent)
            .and_then(|layout| layout.get_mut(field))
            .unwrap_or_else(|| {
                normalizer_feedback::unreachable!(
                    "registered borrowed child must retain its parent field slot"
                )
            })
            .value = b::heap_ref(child);
        Ok(())
    }

    pub(super) fn executable_assembly_object(&mut self, identity: &str, nominal: &str) -> Value {
        let id = self.acquire_source_state_root_id(format!("assembly:{identity}"));
        if let std::collections::btree_map::Entry::Vacant(slot) =
            self.source_objects.objects.entry(id)
        {
            slot.insert((nominal.to_owned(), Origin::Assembly));
            self.local_object_layouts.insert(id, BTreeMap::new());
        }
        Value::Term(Ty::Ref, b::heap_ref(id))
    }

    pub(super) fn register_executable_allocation(&mut self, identity: i64, nominal: &str) {
        self.source_objects
            .objects
            .insert(identity, (nominal.to_owned(), Origin::Allocation));
    }

    pub(super) fn bind_executable_parameter(
        &mut self,
        name: &str,
        nominal: &str,
        fields: &BTreeMap<String, String>,
        nullable: bool,
    ) -> Result<Value> {
        let id = self.heap.new_path_object().id();
        (self.install_borrowed_executable_layout(
            id,
            nominal,
            BorrowedRoot::Parameter(name.to_owned()),
            nullable,
            fields,
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/source_objects.rs:356:1",
                None,
                None,
            )
        });
        Ok(Value::Term(Ty::Ref, b::heap_ref(id)))
    }

    /// The certified invocation's live This is one acquired identity, not a
    /// new object or a copy of its business state.
    pub(super) fn source_entry_receiver_id(&mut self, owner: &str) -> i64 {
        if let Some(id) = self.source_objects.entry_receiver {
            id
        } else {
            let id = self.heap.new_path_object().id();
            self.source_objects
                .objects
                .insert(id, (owner.into(), Origin::EntryReceiver));
            self.source_objects.entry_receiver = Some(id);
            id
        }
    }

    pub(super) fn source_object_null(&mut self, reference: &Expr) -> Expr {
        let origin = reference.as_heap_ref().and_then(|id| {
            self.source_objects
                .objects
                .get(&id)
                .map(|(_, origin)| (id, origin))
        });
        match origin {
            Some((
                id,
                Origin::Parameter {
                    path,
                    nullable: true,
                },
            )) => {
                self.source_objects
                    .compared_parameters
                    .insert(id, path.clone());
            }
            Some((
                id,
                Origin::State {
                    binding,
                    path,
                    nullable: true,
                },
            )) => {
                self.source_objects
                    .compared_states
                    .insert(id, (*binding, path.clone()));
            }
            _ => return b::lit_bool(false),
        }
        b::eq(reference.clone(), b::lit_null())
    }

    pub(super) fn read_guarded_source_scalar(
        &mut self,
        reference: &Expr,
        field: &str,
        path: &Expr,
    ) -> Result<Value> {
        // Field access, port snapshots and result snapshots already separate
        // heap-backed receivers from null or unsupported source values.
        let Some(id) = reference.as_heap_ref() else {
            normalizer_feedback::unreachable!(
                "checked source receiver is not an acquired heap object"
            );
        };
        let (source_owner, source_origin) = self
            .source_objects
            .objects
            .get(&id)
            .expect_invariant("an acquired field receiver retains its source identity");
        if matches!(source_origin, Origin::EntryReceiver) {
            if {
                normalizer_feedback::expect_condition(self.local_object_layouts[&id].contains_key(field), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:640:16");
                true
            } {
                return self.read_source_field_on_path(reference, field, path);
            }
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:643:13", None, None)
            };
        }
        if matches!(source_origin, Origin::Allocation) {
            return self.read_source_field_on_path(reference, field, path);
        }
        let fixed_state_root =
            matches!(source_origin, Origin::State { path, .. } if path.is_empty());
        let source_owner = source_owner.clone();
        self.acquire_declared_child(id, field)?;
        let initial = self.read_source_field_on_path(reference, field, path)?;
        let path = self.normal_path(path.clone());
        let identities =
            self.matching_source_write_aliases(reference, field, &path, &source_owner)?;
        let value = self.realtime_store.read_matching_with_initial(
            field,
            &path,
            initial.scalar()?,
            |candidate| {
                if candidate == reference {
                    Some(b::lit_bool(true))
                } else {
                    candidate
                        .as_heap_ref()
                        .and_then(|id| identities.get(&id).cloned())
                }
            },
        );
        Ok(Value::Term(initial.ty(), value))
    }

    fn matching_source_write_aliases(
        &mut self,
        reference: &Expr,
        field: &str,
        path: &Expr,
        source_owner: &str,
    ) -> Result<BTreeMap<i64, Expr>> {
        let optional_parameter = self.source_objects.borrowed_parameter(reference).is_some()
            && self
                .entry_context
                .types
                .get(source_owner)
                .is_some_and(|record| record.optional_fields.contains(field));
        if optional_parameter {
            // Both value and presence use the same store and identity test.
            // Distinct heap IDs alone do not prove that two borrowed roots
            // are disjoint; an unresolved live write remains unsupported.
            let candidates: BTreeSet<_> = self
                .realtime_store
                .entries()
                .iter()
                .filter(|entry| entry.has_field(field) && entry.reference != *reference)
                .filter(|entry| !b::path_implies(path, &b::not(entry.guard.clone())))
                .filter_map(|entry| entry.reference.as_heap_ref())
                .filter(|id| {
                    self.source_objects
                        .objects
                        .get(id)
                        .is_some_and(|(_, origin)| {
                            matches!(origin, Origin::Parameter { .. } | Origin::State { .. })
                        })
                })
                .collect();
            let mut identities = BTreeMap::new();
            for candidate_id in candidates {
                let candidate = b::heap_ref(candidate_id);
                let same =
                    self.source_reference_equality(reference.clone(), candidate.clone(), false)?;
                match self.condition_under_path(same.clone(), path).as_bool() {
                    Some(true) => {
                        need(
                            self.source_objects.objects[&candidate_id].0 == source_owner,
                            "optional borrowed field needs a compatible cross-root field contract",
                        )?;
                        identities.insert(candidate_id, b::lit_bool(true));
                    }
                    Some(false) => {}
                    None => {
                        // An unresolved identity between two top-level P
                        // bindings sharing this exact field contract is a
                        // conditional write, not evidence of disjointness.
                        let matches_entry_root = |object: &Expr| {
                            self.source_objects.borrowed_parameter(object).is_some_and(
                                |(owner, parameter)| {
                                    owner == source_owner
                                        && self.entry_context.parameters.contains_key(parameter)
                                },
                            )
                        };
                        need(
                            matches_entry_root(reference) && matches_entry_root(&candidate),
                            "optional borrowed field needs a cross-root alias contract",
                        )?;
                        identities.insert(candidate_id, same);
                    }
                }
            }
            return Ok(identities);
        }
        let mut identities = BTreeMap::new();
        let candidates = self
            .realtime_store
            .entries()
            .iter()
            .filter(|entry| entry.has_field(field) && entry.reference != *reference)
            .filter(|entry| !b::path_implies(path, &b::not(entry.guard.clone())))
            .filter_map(|entry| entry.reference.as_heap_ref())
            .filter(|other| {
                self.source_objects
                    .objects
                    .get(other)
                    .is_some_and(|(owner, origin)| {
                        if !matches!(origin, Origin::State { .. } | Origin::Parameter { .. }) {
                            return false;
                        }
                        normalizer_feedback::expect_condition(
                            !self.entry_context.dense_state_numbers,
                            true,
                            "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:669:28",
                        );
                        owner == source_owner
                    })
            })
            .collect::<BTreeSet<_>>();
        for other in candidates {
            let candidate = b::heap_ref(other);
            self.check_borrowed_identity(reference, &candidate)?;
            identities.insert(other, b::eq(reference.clone(), candidate));
        }
        Ok(identities)
    }

    pub(super) fn borrowed_optional_field_presence(
        &mut self,
        reference: &Expr,
        field: &str,
        path: &Expr,
    ) -> Result<Option<Expr>> {
        let Some((nominal, parameter)) = self.source_objects.borrowed_parameter(reference) else {
            return Ok(None);
        };
        if !self
            .entry_context
            .types
            .get(nominal)
            .is_some_and(|record| record.optional_fields.contains(field))
        {
            return Ok(None);
        }
        let (nominal, parameter) = (nominal.to_owned(), parameter.to_owned());
        let initial = math::domains::composite::field_presence(
            b::param(parameter, ScalarSymbolType::OpaqueReference),
            field,
        );
        let identities = self.matching_source_write_aliases(reference, field, path, &nominal)?;
        // In this carrier every recorded object field assignment makes its
        // key present. In particular an explicit undefined is not deletion.
        let present = self
            .realtime_store
            .entries()
            .iter()
            .filter(|entry| entry.has_field(field))
            .filter_map(|entry| {
                let identity = if entry.reference == *reference {
                    b::lit_bool(true)
                } else {
                    identities.get(&entry.reference.as_heap_ref()?)?.clone()
                };
                Some(b::and(entry.guard.clone(), identity))
            })
            .fold(initial, b::or);
        Ok(Some(present))
    }

    pub(super) fn read_query_field(
        &self,
        reference: &Expr,
        name: &str,
        path: &Expr,
    ) -> Result<Value> {
        let Some((owner, origin)) = reference
            .as_heap_ref()
            .and_then(|id| self.source_objects.objects.get(&id))
        else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:705:14", None, None)
        };
        match origin {
            Origin::Allocation => {}
            Origin::Parameter { nullable: false, .. } => {
                let may_be_written = self.realtime_store.entries().iter().any(|entry| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:711:87", None, None) });
                need(!may_be_written, "query field requires an unchanged parameter value")?;
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:722:18", None, None),
        }
        let value = self.read_source_field_on_path(reference, name, path)?;
        {
            if !(matches!(value.ty(), Ty::Integer | Ty::Bool | Ty::Text)) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:687:9", "query field requires a scalar field"), None, None);
            }
        };
        Ok(value)
    }

    fn read_source_field_on_path(
        &self,
        reference: &Expr,
        name: &str,
        path: &Expr,
    ) -> Result<Value> {
        // Every caller forwards a reference already paired with its heap ID.
        let Some(id) = reference.as_heap_ref() else {
            normalizer_feedback::unreachable!(
                "source field read requires its checked heap reference"
            );
        };
        let initial = self
            .local_object_layouts
            .get(&id)
            .expect_invariant("an acquired field receiver retains its layout")
            .get(name)
            .ok_or_else(|| fail("unknown executable field"))?;
        let value = if self.source_objects.allocation_owner(reference).is_some() {
            self.realtime_store
                .read_with_initial(reference, name, path, initial.value.clone())
        } else {
            initial.value.clone()
        };
        Ok(Value::Term(initial.ty.clone(), value))
    }

    pub(super) fn source_reference_equality(
        &mut self,
        mut left: Expr,
        mut right: Expr,
        different: bool,
    ) -> Result<Expr> {
        // Both operands have been evaluated. Ordering the two comparison
        // partitions by their guard keys never changes source evaluation
        // order or the first-match order within either partition.
        let left_partition = self.source_objects.has_complete_reference_partition(&left);
        let right_partition = self.source_objects.has_complete_reference_partition(&right);
        if left_partition && right_partition {
            let order = self.execution_order(true);
            let key = |(guard, _): &(Expr, Expr)| math::canonical_order_key(guard, &order);
            let a = left.as_case_when().unwrap_invariant().iter().map(key);
            let z = right.as_case_when().unwrap_invariant().iter().map(key);
            if a.cmp(z).is_gt() {
                std::mem::swap(&mut left, &mut right);
            }
        }
        let selected = match (left.as_total_case_when(), right.as_total_case_when()) {
            (Some(arms), _)
                if ({
                    normalizer_feedback::expect_condition(left_partition, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:781:20");
                    true
                }) && (self.source_objects.knows_reference_operand(&right)
                    || ({
                        normalizer_feedback::expect_condition(right_partition, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:782:80");
                        true
                    })) =>
            {
                Some((arms, &right, true))
            }
            (None, Some(arms))
                if ({
                    normalizer_feedback::expect_condition(right_partition, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:787:20");
                    true
                }) && ({
                    normalizer_feedback::expect_condition(self.source_objects.knows_reference_operand(&left), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:787:39");
                    true
                }) =>
            {
                Some((arms, &left, false))
            }
            _ => None,
        };
        if let Some(((arms, fallback), other, selected_left)) = selected {
            // A certified partition has only atomic identity arms. Two
            // partitions therefore recurse at most twice, with each pair
            // subject to the ordinary execution-work budget.
            let mut compare = |value: &Expr| {
                self.budget();
                let (a, z) = if selected_left {
                    (value, other)
                } else {
                    (other, value)
                };
                self.source_reference_equality(a.clone(), z.clone(), different)
            };
            let mut result = Vec::with_capacity(arms.len() + 1);
            for (guard, value) in arms {
                result.push((guard.clone(), compare(value)?));
            }
            let fallback = compare(fallback)?;
            return Ok(self.normalize_execution_value(b::case_when(result, fallback)));
        }
        self.compare_reference_roots(left, right, different)
    }

    fn entry_receiver_cannot_alias(&self, receiver: &Expr, other: &Expr) -> bool {
        if !self.source_objects.is_entry_receiver(receiver) {
            return false;
        }
        // The entry receiver has its exact assembled type. A closed source
        // layout declares a concrete type with no source superclass.
        self.source_objects
            .nominal_owner(receiver)
            .zip(self.source_objects.nominal_owner(other))
            .is_some_and(|(receiver, other)| {
                receiver != other && self.entry_context.executable_layouts.contains_key(other)
            })
    }

    fn compare_reference_roots(
        &mut self,
        mut left: Expr,
        mut right: Expr,
        different: bool,
    ) -> Result<Expr> {
        use math::domains::source_type_guard::{boxed_primitive_content, widened_text_content};
        let boxed_peer = boxed_primitive_content(&left)
            .map(|_| &right)
            .or_else(|| boxed_primitive_content(&right).map(|_| &left));
        if let Some(peer) = boxed_peer {
            {
                if !(({ normalizer_feedback::expect_condition(peer.is_null(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:842:17"); true }) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:842:35", None, None) || widened_text_content(peer).is_some()) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:803:13", "reference comparison of boxed primitives needs an identity contract"), None, None); }
            };
            return Ok(b::lit_bool(different));
        }
        let text_pair = widened_text_content(&left)
            .map(|text| (text, &right))
            .or_else(|| widened_text_content(&right).map(|text| (text, &left)));
        if let Some((text, nominal)) = text_pair {
            {
                if !(nominal.is_null()
                    || ({
                        normalizer_feedback::expect_condition(self.source_objects.owns(nominal), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:795:41");
                        true
                    }))
                {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:813:13", "reference comparison of widened text needs an identity contract"), None, None);
                }
            };
            let nominal_null = b::or(
                b::lit_bool(nominal.is_null()),
                self.source_object_null(nominal),
            );
            let equal = b::and(self.widened_text_null(text), nominal_null);
            return Ok(if different {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:857:36", None, None)
            } else {
                equal
            });
        }
        // Both local allocations and statically proved assembly sites have
        // exact allocation identities. This proves nothing about a borrowed
        // reference's aliasing; the observation rules below still govern it.
        if let Some(result) = math::normalize::fold_allocated_reference_comparison(
            &left,
            &right,
            different,
            |value| self.source_objects.dispatch_owner(value).is_some(),
        ) {
            return Ok(result);
        }
        let null_peer = if left.is_null() && self.source_objects.owns(&right) {
            Some(&right)
        } else if right.is_null() && self.source_objects.owns(&left) {
            Some(&left)
        } else {
            None
        };
        if let Some(peer) = null_peer {
            let is_null = self.source_object_null(peer);
            return Ok(if different { b::not(is_null) } else { is_null });
        }
        if self.source_objects.fresh_and_acquired(&left, &right)
            || (SourceObjects::is_open_parameter(&left)
                && self.source_objects.allocation_owner(&right).is_some())
            || (SourceObjects::is_open_parameter(&right)
                && self.source_objects.allocation_owner(&left).is_some())
            || self.entry_receiver_cannot_alias(&left, &right)
            || ({
                normalizer_feedback::expect_condition(self.entry_receiver_cannot_alias(&right, &left), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:887:16");
                false
            })
        {
            return Ok(b::lit_bool(different));
        }
        self.check_borrowed_identity(&left, &right)?;
        let kind = if different {
            math::BinOpKind::Ne
        } else {
            math::BinOpKind::Eq
        };
        let names = self.execution_order(true);
        if math::canonical_order_ordered_comparison(kind, &left, &right, &names).is_some() {
            std::mem::swap(&mut left, &mut right);
        }
        Ok(if different {
            b::ne(left, right)
        } else {
            b::eq(left, right)
        })
    }

    pub(super) fn check_borrowed_identity(&mut self, a: &Expr, b: &Expr) -> Result<()> {
        if a == b {
            return Ok(());
        }
        let origin = |value: &Expr| {
            let id = value.as_heap_ref()?;
            self.source_objects
                .objects
                .get(&id)
                .map(|(_, origin)| (id, origin))
        };
        let roots = match (origin(a), origin(b)) {
            (Some((_, Origin::Allocation)), _)
            | (_, Some((_, Origin::Allocation)))
            | (None, None) => return Ok(()),
            (Some((left_id, left)), Some((right_id, right))) => borrowed_root(left)
                .zip(borrowed_root(right))
                .map(|(left, right)| vec![(left_id, left), (right_id, right)]),
            // A wide Java parameter may denote this nominal input object.
            // Bind the typed acquisition and leave the alias test symbolic.
            (Some((id, origin)), None) if ({ normalizer_feedback::expect_condition(SourceObjects::is_open_parameter(b), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:928:43"); true }) => {
                borrowed_root(origin).map(|root| vec![(id, root)])
            }
            (None, Some((id, origin))) if ({ normalizer_feedback::expect_condition(SourceObjects::is_open_parameter(a), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:931:43"); true }) => {
                borrowed_root(origin).map(|root| vec![(id, root)])
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:934:18", None, None),
        }
        .ok_or_else(|| fail("borrowed identity comparison requires an alias contract"))?;
        // A different borrowed ID describes a different acquisition path,
        // not necessarily a different Java object.
        for (id, origin) in roots {
            match origin {
                BorrowedRoot::Parameter(path) => {
                    self.source_objects
                        .compared_parameters
                        .insert(id, path.to_owned());
                }
                BorrowedRoot::State(binding, path) => {
                    self.source_objects
                        .compared_states
                        .insert(id, (binding, path.to_vec()));
                }
            }
        }
        Ok(())
    }

    fn check_source_content_cycle(
        &self,
        root: &Expr,
        id: i64,
        path: &Expr,
        active: &mut BTreeSet<i64>,
        completed: &mut BTreeSet<i64>,
    ) -> Result<()> {
        let Some((_, Origin::Allocation)) = self.source_objects.objects.get(&id) else {
            return Ok(());
        };
        if completed.contains(&id) {
            return Ok(());
        }
        if !active.insert(id) {
            return Err(format!("[NORM-CYCLIC-CONTENT-EXIT] kind=ABORT location={} problem=cyclic content at the return boundary",
                self.selected_entry.id));
        }
        let references = self
            .local_object_layouts
            .get(&id)
            .ok_or("missing checked result layout")?
            .iter()
            .filter(|(_, field)| field.ty == Ty::Ref)
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        for field in references {
            let value = self.read_source_field_on_path(root, &field, path)?;
            for (active_guard, reference) in self.local_object_choices(value, path.clone())? {
                if let Some(child) = reference.as_heap_ref() {
                    self.check_source_content_cycle(
                        &reference,
                        child,
                        &active_guard,
                        active,
                        completed,
                    )?;
                }
            }
        }
        active.remove(&id);
        completed.insert(id);
        Ok(())
    }

    fn publish_returned_parameter_child(
        &mut self,
        reference: &Expr,
        field: &str,
        value: &Expr,
        declared: &str,
    ) {
        let (Some(parent), Some(child)) = (reference.as_heap_ref(), value.as_heap_ref()) else {
            return;
        };
        // A projected field that still denotes this acquired input slot can
        // retain its reference. Do not read its contents, or derive a path
        // for a replacement value merely because the field name matches.
        if self
            .source_objects
            .borrowed_fields
            .get(&(parent, field.to_owned()))
            != Some(&child)
        {
            return;
        }
        let Some((nominal, path)) = self.source_objects.borrowed_parameter(value) else {
            return;
        };
        if self.entry_context.source_parameter_domain(path) != Some(declared)
            || nominal != declared.trim_end_matches('?')
        {
            return;
        }
        self.source_objects
            .compared_parameters
            .insert(child, path.to_owned());
    }

    pub(super) fn snapshot_executable_result(
        &mut self,
        value: &Value,
    ) -> Result<Option<Vec<(String, Expr)>>> {
        let terminal = self
            .realtime_completion
            .replace_continue(realtime_state::Completion::Return(value.scalar()?))
            .terminal_alternatives()
            .ok_or_else(|| fail("record snapshot requires complete execution"))?;
        let mut references = Vec::new();
        for item in terminal.as_slice() {
            if let realtime_state::TerminalOutcome::Return(value) = &item.outcome {
                references.extend((self.local_object_choices(
                    Value::Term(Ty::Ref, value.clone()),
                    item.guard.clone(),
                )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:951:35", None, None)));
            }
        }
        // A read-only result can retain the identity of the acquired state
        // record. Synthesizing its fields would change the public value.
        if !references.is_empty() && self.realtime_effects.events().is_empty() {
            let states = references
                .iter()
                .map(|(_, reference)| {
                    let id = reference.as_heap_ref()?;
                    let (owner, origin) = self.source_objects.objects.get(&id)?;
                    match origin {
                        Origin::State { binding, path, nullable: false } if ({ normalizer_feedback::expect_condition(owner == INLINE_STATE_RECORD, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_objects.rs:1025:77"); true }) => {
                            Some((id, (*binding, path.clone())))
                        }
                        _ => None,
                    }
                })
                .collect::<Option<Vec<_>>>();
            if let Some(states) = states {
                self.source_objects.compared_states.extend(states);
                return Ok(None);
            }
        }
        let fields = self.entry_context.executable_return_layout()?;
        if references.is_empty() {
            return Ok(None);
        }
        // Forward an acquired nullable parameter by identity. Reading its
        // fields here would invent a dereference on the normal null path.
        let forwarded = references
            .iter()
            .map(|(_, reference)| {
                let id = reference.as_heap_ref()?;
                let (_, origin) = self.source_objects.objects.get(&id)?;
                let (_, path) = self.source_objects.borrowed_parameter(reference)?;
                matches!(origin, Origin::Parameter { nullable: true, .. })
                    .then(|| (id, path.to_owned()))
            })
            .collect::<Option<Vec<_>>>();
        if let Some(forwarded) = forwarded {
            self.source_objects.compared_parameters.extend(forwarded);
            return Ok(None);
        }
        for (guard, reference) in &references {
            let id = reference
                .as_heap_ref()
                .ok_or_else(|| fail("record result requires a non-null acquired object"))?;
            self.check_source_content_cycle(
                reference,
                id,
                guard,
                &mut BTreeSet::new(),
                &mut BTreeSet::new(),
            )?;
        }
        let metadata = self
            .entry_context
            .nominal_fields(self.entry_context.return_type())
            .unwrap_or_else(|| {
                normalizer_feedback::unreachable!(
                    "an executable return layout has its declared nominal fields"
                )
            })
            .clone();
        let projected = fields
            .iter()
            .map(|field| {
                let mut values = references
                    .iter()
                    .map(|(guard, reference)| {
                        let observed = self.read_guarded_source_scalar(reference, field, guard)?;
                        let value = observed.scalar()?;
                        if observed.ty() == Ty::Ref {
                            if let Some(declared) = metadata.get(field) {
                                self.publish_returned_parameter_child(
                                    reference, field, &value, declared,
                                );
                            }
                        }
                        if metadata.get(field).is_some_and(|kind| kind == "text") {
                            need(
                                !value.is_null(),
                                "nonnullable record text field was not initialized",
                            )?;
                        }
                        Ok((guard.clone(), value))
                    })
                    .collect::<Result<Vec<_>>>()?;
                let (_, last) = values
                    .pop()
                    .expect_invariant("snapshot has a normal domain");
                let result = if values.is_empty() {
                    last
                } else {
                    b::case_when(values, last)
                };
                Ok((field.clone(), self.normalize_execution_value(result)))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(projected))
    }
}
