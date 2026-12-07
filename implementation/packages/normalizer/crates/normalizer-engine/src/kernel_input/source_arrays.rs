//! Indexed operations on a directly bound exact-integer array. A Java alias
//! retains the original base relation; indexed writes share its store.
use super::*;
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};

#[derive(Clone, PartialEq)]
pub(super) enum LocalIntArray {
    Concrete(ConcreteLocalArray),
    Selection {
        guard: Expr,
        yes: std::rc::Rc<Self>,
        no: std::rc::Rc<Self>,
    },
    Unreachable,
}

#[derive(Clone, PartialEq)]
pub(super) enum ConcreteLocalArray {
    Initialized {
        values: std::rc::Rc<[Expr]>,
        identity: i64,
    },
    Zeroed {
        length: Expr,
        identity: i64,
    },
    Projection {
        source: String,
        field: String,
        identity: i64,
    },
}

impl LocalIntArray {
    pub(super) fn select_symbolic(guard: Expr, yes: Self, no: Self) -> Self {
        if yes == no {
            return yes;
        }
        Self::Selection {
            guard,
            yes: yes.into(),
            no: no.into(),
        }
    }

    pub(super) fn length_expr(&self) -> Expr {
        match self {
            Self::Selection { guard, yes, no } => {
                b::case_when(vec![(guard.clone(), yes.length_expr())], no.length_expr())
            }
            Self::Concrete(array) => array.length_expr(),
            Self::Unreachable => raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/source_arrays.rs:47:1",
                None,
                None,
            ),
        }
    }

    fn concrete(&self) -> &ConcreteLocalArray {
        match self {
            Self::Concrete(array) => array,
            // Consumers dispatch selections before asking for an identity.
            // Failed allocations and operands have no continuing value and
            // are excluded by node_operand or the action's continuing path.
            Self::Selection { .. } | Self::Unreachable => {
                normalizer_feedback::unreachable!(
                    "a live local array observation has a concrete identity"
                )
            }
        }
    }
}

impl ConcreteLocalArray {
    fn length_expr(&self) -> Expr {
        match self {
            Self::Initialized { values, .. } => b::lit_int(values.len() as i64),
            Self::Zeroed { length, .. } => length.clone(),
            Self::Projection { source, .. } => borrowed_array_length(source),
        }
    }

    fn closed_length(&self) -> Option<i64> {
        match self {
            Self::Initialized { values, .. } => Some(values.len() as i64),
            Self::Zeroed { length, .. } => literal_integer(length),
            Self::Projection { .. } => None,
        }
    }

    pub(super) fn reference(&self) -> Expr {
        match self {
            Self::Initialized { identity, .. }
            | Self::Zeroed { identity, .. }
            | Self::Projection { identity, .. } => b::heap_ref(*identity),
        }
    }

    fn initial_value(&self, index: i64) -> Expr {
        // Literal reads check bounds before selecting a slot. Symbolic reads
        // enumerate initialized slots or previously written in-bounds slots.
        match self {
            Self::Initialized { values, .. } => values[index as usize].clone(),
            _ => self.initial_symbolic_value(&b::lit_int(index)),
        }
    }

    fn initial_symbolic_value(&self, index: &Expr) -> Expr {
        match self {
            Self::Zeroed { .. } => b::lit_int(0),
            Self::Projection { source, field, .. } => {
                if index.as_lit().and_then(math::Lit::as_integer).is_some_and(|n| n == 0.into()) {
                    r::relation_first_value(
                        RelationExpr::base(source, "r"),
                        b::row_value(format!("r.{field}")),
                        b::lit_null(),
                    )
                } else {
                    r::relation_nth_value(
                        RelationExpr::RecordProjection { source: source.clone(), field: field.clone() },
                        index.clone(),
                    )
                }
            }
            Self::Initialized { .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:123:41", None, None) }
        }
    }
}

fn literal_integer(value: &Expr) -> Option<i64> {
    match value.as_lit() {
        Some(math::Lit::Int(value)) => Some(*value),
        _ => None,
    }
}

fn array_root(value: Value) -> Result<(String, Expr)> {
    let Value::Sequence {
        item: Ty::Integer,
        name,
        null,
        ..
    } = value
    else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:144:10", None, None)
    };
    Ok((name, null))
}

fn initial_array(root: &str) -> RelationExpr {
    RelationExpr::borrowed_sequence(root)
}

pub(super) fn borrowed_array_length(root: &str) -> Expr {
    r::relation_count(initial_array(root))
}

/// Pure length used by relation operands. No dereference failure can be
/// invented inside a relation expression; presence must already be proved.
pub(super) fn proved_sequence_length(value: &Value, active: &Expr) -> Result<Expr> {
    if let Some(length) = value.materialized_array_length() {
        return Ok(length);
    }
    if let Value::Sequence { name, null, .. } = value {
        need(
            b::path_implies(active, &math::normalize(b::not(null.clone()))),
            "length requires an acquired non-null sequence",
        )?;
        return Ok(borrowed_array_length(name));
    }
    Err(fail("length requires an acquired non-null sequence"))
}

fn bounds_failure(root: &str, index: i64) -> Expr {
    if index < 0 {
        return b::lit_bool(true);
    }
    let length = borrowed_array_length(root);
    if index == 0 {
        b::eq(length, b::lit_int(0))
    } else {
        b::le(length, b::lit_int(index))
    }
}

fn original_slot(root: &str, index: i64) -> Expr {
    let relation = initial_array(root);
    if index == 0 {
        r::relation_first_value(relation, b::acquired_integer_row("value"), b::lit_null())
    } else {
        math::normalize(r::relation_nth_value(relation, b::lit_int(index)))
    }
}

fn guarded_slot_delta(arms: &[(Expr, Expr)], original: &Expr, path: &Expr) -> Expr {
    // The fallback is the unchanged slot. Each write guard proves the slot
    // exists, so keep every old-slot read inside its corresponding guard.
    let deltas = arms.iter().map(|(guard, written)| {
        let mut pending = Vec::new();
        guard.for_each_conjunct(|term| {
            if { normalizer_feedback::expect_condition(!b::path_implies(path, term), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:187:16"); true } {
                pending.push(term.clone());
            }
        });
        let guard = pending.into_iter().fold(b::lit_bool(true), b::and);
        (guard, b::sub(written.clone(), original.clone()))
    });
    b::case_when(deltas.collect(), b::lit_int(0))
}

impl Engine<'_> {
    pub(super) fn wide_array_reference(&mut self, value: Value, nominal: &str) -> Result<Expr> {
        match value {
            Value::LocalIntArray(LocalIntArray::Concrete(array)) => {
                let reference = array.reference();
                self.register_executable_allocation(
                    reference
                        .as_heap_ref()
                        .expect_invariant("an acquired local array has an identity"),
                    nominal,
                );
                Ok(reference)
            }
            Value::LocalIntArray(LocalIntArray::Selection { guard, yes, no }) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:210:82", None, None) }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:225:18", None, None),
        }
    }

    /// Carry acquired arrays through the same guarded completion expressions
    /// as other references. The stored layout still points to the original
    /// array slots, including all writes made by either frame.
    pub(super) fn array_return_reference(&mut self, value: Value) -> Result<Expr> {
        let reference = match &value {
            Value::LocalIntArray(LocalIntArray::Concrete(array)) => array.reference(),
            Value::LocalIntArray(LocalIntArray::Selection { guard, yes, no }) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:237:82", None, None) }
            Value::Sequence { item: Ty::Integer, .. } | Value::SelectedArray { .. } =>
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:243:17", None, None),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:244:18", None, None),
        };
        let identity = reference
            .as_heap_ref()
            .expect_invariant("array return has a reference");
        self.returned_arrays.entry(identity).or_insert(value);
        Ok(reference)
    }

    pub(super) fn returned_array(
        &mut self,
        reference: &Expr,
        arrays: &BTreeMap<i64, Value>,
    ) -> Result<Value> {
        self.budget();
        if let Some(identity) = reference.as_heap_ref() {
            return arrays
                .get(&identity)
                .cloned()
                .ok_or_else(|| fail("array return reference has no acquired layout"));
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:236:9", None, None)
        }
    }

    pub(super) fn source_local_array_initializer(
        &mut self,
        values: Vec<Value>,
    ) -> Result<LocalIntArray> {
        let entries = values
            .into_iter()
            .map(|value| {
                (need(
                    value.ty() == Ty::Integer,
                    "expected Java int for local array",
                )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/source_arrays.rs:197:1", None, None));
                value.scalar()
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(LocalIntArray::Concrete(ConcreteLocalArray::Initialized {
            values: entries.into(),
            identity: self.heap.new_object().id(),
        }))
    }

    pub(super) fn allocate_integer_array(
        &mut self,
        size: Value,
        path: Expr,
        negative_length: &str,
    ) -> Result<LocalIntArray> {
        normalizer_feedback::assert_invariant!(
            size.ty() == Ty::Integer,
            "expected Java int for local array"
        );
        let size = self.normalize_execution_value(size.scalar()?);
        self.allocate_array_for_acquired_size(&size, path, negative_length)
    }

    fn allocate_array_for_acquired_size(
        &mut self,
        size: &Expr,
        path: Expr,
        negative_length: &str,
    ) -> Result<LocalIntArray> {
        let path = self.node_live_path(path);
        if path.as_bool() == Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:314:42", None, None)
        }
        if let Some((arms, fallback)) = size.as_total_case_when() {
            self.budget();
            // The dimension has already been evaluated. Preserve first-match
            // order and keep each allocation on its own live guard.
            let mut remaining = path;
            let mut alternatives = Vec::with_capacity(arms.len());
            for (guard, length) in arms {
                self.budget();
                let selected = b::and(remaining.clone(), guard.clone());
                let array =
                    self.allocate_array_for_acquired_size(length, selected, negative_length)?;
                if {
                    normalizer_feedback::expect_condition(!matches!(array, LocalIntArray::Unreachable), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:327:20");
                    true
                } {
                    alternatives.push((guard.clone(), array));
                }
                remaining = b::and(remaining, b::not(guard.clone()));
            }
            let fallback =
                self.allocate_array_for_acquired_size(fallback, remaining, negative_length)?;
            let fallback = if matches!(fallback, LocalIntArray::Unreachable) {
                alternatives.pop().map_or(fallback, |(_, array)| array)
            } else {
                fallback
            };
            return Ok(alternatives
                .into_iter()
                .rev()
                .fold(fallback, |no, (guard, yes)| {
                    LocalIntArray::select_symbolic(guard, yes, no)
                }));
        }
        if let Some(closed) = size.as_lit().and_then(math::Lit::as_integer) {
            normalizer_feedback::assert_invariant!(
                i32::try_from(closed).is_ok(),
                "local array operand exceeds Java int range"
            );
        }
        let negative = self.condition_under_path(b::lt(size.clone(), b::lit_int(0)), &path);
        self.throw_source_on_path(b::and(path, negative.clone()), negative_length);
        if negative.as_bool() == Some(true) {
            return Ok(LocalIntArray::Unreachable);
        }
        Ok(LocalIntArray::Concrete(ConcreteLocalArray::Zeroed {
            length: size.clone(),
            identity: self.heap.new_object().id(),
        }))
    }

    pub(super) fn snapshot_local_choice(
        &mut self,
        array: &LocalIntArray,
        path: &Expr,
    ) -> Result<Vec<Expr>> {
        self.budget();
        if let LocalIntArray::Selection { guard, yes, no } = array {
            return match self.condition_under_path(guard.clone(), path).as_bool() {
                Some(true) => self.snapshot_local_choice(yes, path),
                Some(false) => self.snapshot_local_choice(no, path),
                None => {
                    let a =
                        self.snapshot_local_choice(yes, &b::and(path.clone(), guard.clone()))?;
                    let other = self
                        .snapshot_local_choice(no, &b::and(path.clone(), b::not(guard.clone())))?;
                    need(a == other, "conditional local array choice needs a closed candidate snapshot for each path")?;
                    Ok(a)
                }
            };
        }
        let array = array.concrete();
        if let ConcreteLocalArray::Projection { source, .. } = array {
            let empty = b::eq(borrowed_array_length(source), b::lit_int(0));
            if {
                normalizer_feedback::expect_condition(self.condition_under_path(empty, path).as_bool() == Some(true), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:382:16");
                true
            } {
                return Ok(Vec::new());
            }
        }
        let reference = array.reference();
        let length = array
            .closed_length()
            .ok_or_else(|| fail("local member choice needs a closed candidate snapshot"))?;
        let positions = self.source_local_array_positions(array, &reference);
        let remaining_zeroes =
            matches!(array, ConcreteLocalArray::Zeroed { .. }) && (positions.len() as i64) < length;
        let mut values = Vec::new();
        if remaining_zeroes {
            values.push(b::lit_int(0));
        }
        for slot in positions {
            self.budget();
            values.push(self.read_local_array_slot(array, &reference, slot, path));
        }
        // An explicit choice observes possible acquired values. The local
        // array itself still has its original identity and slot order.
        let order = self.execution_order(values.iter().any(Expr::has_heap_ref));
        values.sort_by_cached_key(|value| math::canonical_order_key(value, &order));
        values.dedup();
        Ok(values)
    }

    fn source_array_identity(&mut self, root: &str) -> i64 {
        self.acquire_source_state_root_id(format!("array:{root}"))
    }

    fn source_array_reference(&mut self, root: &str) -> Expr {
        b::heap_ref(self.source_array_identity(root))
    }

    fn observed_array_reference(&mut self, name: &str) -> Expr {
        let identity = self.source_array_identity(name);
        let state = self
            .source_objects
            .state_bindings
            .iter()
            .find_map(|(&binding, root)| (source_state_symbol(root) == name).then_some(binding));
        if let Some(binding) = state {
            self.source_objects
                .compared_states
                .insert(identity, (binding, Vec::new()));
        } else {
            self.source_objects
                .compared_parameters
                .insert(identity, name.to_owned());
        }
        b::heap_ref(identity)
    }

    pub(super) fn borrowed_array_reference_value(&mut self, value: &Value) -> Result<Expr> {
        match value {
            Value::Sequence { item: Ty::Integer, name, .. } => Ok(self.observed_array_reference(name)),
            Value::SelectedArray { guard, yes, no } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:432:56", None, None),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:436:18", None, None),
        }
    }

    pub(super) fn borrowed_array_from_reference(&self, reference: &Expr) -> Result<Value> {
        if let Some(id) = reference.as_heap_ref() {
            let (name, null) = if let Some(name) = self.source_objects.compared_parameters.get(&id)
            {
                let null = if self.entry_context.parameter_type(name) == Some("number[]?") {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:443:92", None, None)
                } else {
                    b::lit_bool(false)
                };
                (name.clone(), null)
            } else {
                let (binding, _) = self
                    .source_objects
                    .compared_states
                    .get(&id)
                    .expect_invariant("a stored array reference retains its source");
                let root = &self.source_objects.state_bindings[binding];
                (source_state_symbol(root), b::lit_bool(false))
            };
            return Ok(Value::Sequence {
                item: Ty::Integer,
                name,
                null,
            });
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:409:9", None, None)
        }
    }

    pub(super) fn nullable_source_array_root(&mut self, root: &str) -> Expr {
        let id = self.source_array_identity(root);
        self.source_objects
            .compared_parameters
            .insert(id, root.into());
        b::eq(b::heap_ref(id), b::lit_null())
    }

    pub(super) fn source_nonnull_array_path(&mut self, path: Expr, null: Expr) -> Expr {
        self.throw_source_on_path(b::and(path.clone(), null), "java.lang.NullPointerException");
        self.normal_path(path)
    }

    fn local_text_array_length(&mut self, reference: &Expr, path: Expr) -> Result<Expr> {
        if path.as_bool() == Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:480:42", None, None)
        }
        if reference.is_null() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:483:32", None, None)
        }
        if let Some(id) = reference.as_heap_ref() {
            let elements = self
                .local_array_elements
                .get(&id)
                .ok_or_else(|| fail("unknown local text array reference"))?;
            return Ok(b::lit_integer(math::Integer::from(elements.len())));
        }
        let (arms, fallback) = reference
            .as_total_case_when()
            .ok_or_else(|| fail("text array length needs an acquired array"))?;
        let mut remaining = path;
        let mut lengths = Vec::with_capacity(arms.len());
        for (test, selected) in arms {
            let (active, rest) = b::first_match_domains(remaining, test);
            lengths.push((
                test.clone(),
                self.local_text_array_length(selected, active)?,
            ));
            remaining = rest;
        }
        Ok(b::case_when(
            lengths,
            self.local_text_array_length(fallback, remaining)?,
        ))
    }

    pub(super) fn acquired_array_length(&mut self, array: Value, path: Expr) -> Result<Expr> {
        if let Some(length) = array.materialized_array_length() {
            return Ok(length);
        }
        match array {
            Value::Term(Ty::Seq(item), reference) if ({ normalizer_feedback::expect_condition(*item == Ty::Text, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:509:54"); true }) =>
                self.local_text_array_length(&reference, path),
            Value::Term(Ty::Seq(_), reference) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:511:51", None, None),
            Value::Sequence { name, null, .. } => {
                let length = borrowed_array_length(&name);
                if null.as_bool() == Some(false) {
                    self.source_relations.acquired_lengths.insert(length.clone());
                }
                self.source_nonnull_array_path(path, null);
                Ok(length)
            }
            Value::SelectedArray { guard, yes, no } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:520:56", None, None),
            _ => normalizer_feedback::unreachable!(
                "the Java adapter emits length only for an acquired array or row relation"
            ),
        }
    }

    pub(super) fn acquired_array_null(array: &Value) -> Result<Expr> {
        match array {
            Value::Sequence { null, .. } => Ok(null.clone()),
            Value::LocalIntArray(_) => Ok(b::lit_bool(false)),
            Value::SelectedArray { guard, yes, no } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:535:56", None, None),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:539:18", None, None),
        }
    }

    pub(super) fn acquired_array_identity_eq(
        &mut self,
        left: &Value,
        right: &Value,
    ) -> Result<Expr> {
        match (left, right) {
            (Value::SelectedArray { guard, yes, no }, _) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:545:61", None, None),
            (_, Value::SelectedArray { guard, yes, no }) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:549:61", None, None),
            (Value::LocalIntArray(left), Value::LocalIntArray(right)) => self.local_array_identity_eq(left, right),
            (Value::Sequence { item: Ty::Integer, name: left, .. },
                Value::Sequence { item: Ty::Integer, name: right, .. }) =>
                self.borrowed_array_identity_eq(left, right),
            (Value::LocalIntArray(_), Value::Sequence { item: Ty::Integer, .. })
            | (Value::Sequence { item: Ty::Integer, .. }, Value::LocalIntArray(_)) =>
                Ok(b::lit_bool(false)),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:560:18", None, None),
        }
    }

    fn array_roots_may_alias(&self, left: &str, right: &str) -> bool {
        if left == right {
            return true;
        }
        let arrays = self.entry_context.scalar_array_symbols();
        if !arrays.contains(left)
            || ({
                normalizer_feedback::expect_condition(!arrays.contains(right), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:569:38");
                false
            })
        {
            return false;
        }
        let components = &self.entry_context.integral_array_components;
        let component = |root: &str| {
            if let Some(state) = root.strip_prefix(SOURCE_STATE_PREFIX) {
                components.states.get(state)
            } else {
                components.parameters.get(root)
            }
        };
        component(left)
            .zip(component(right))
            .is_none_or(|(left, right)| left == right)
    }

    pub(super) fn source_array_may_have_writes(&self, root: &str, path: &Expr) -> bool {
        let identity = |name| {
            self.state_roots
                .get(&format!("array:{name}"))
                .copied()
                .map(b::heap_ref)
        };
        self.realtime_effects.events().iter().any(|event| {
            let realtime_state::EffectOperation::ArrayWrite { root: other, .. } = &event.operation
            else {
                return false;
            };
            if !self.array_roots_may_alias(root, other)
                || b::path_implies(path, &b::not(event.guard.clone()))
            {
                return false;
            }
            if root == other { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:600:30", None, None) }
            let (first, second) = if root <= other {
                (root, other.as_str())
            } else {
                (other.as_str(), root)
            };
            // Only trust distinctness on the overlap of the read and write.
            // Without both acquired identities a same-typed root may alias.
            identity(first).zip(identity(second)).is_none_or(|(a, z)| {
                let overlap = b::and(path.clone(), event.guard.clone());
                !b::path_implies(&overlap, &b::not(b::eq(a, z)))
            })
        })
    }

    pub(super) fn borrowed_array_identity_eq(&mut self, left: &str, right: &str) -> Result<Expr> {
        self.array_alias_guard(left, right)
            .ok_or_else(|| fail("array comparison requires compatible acquired array identities"))
    }

    // Compatible acquired arrays may denote the same object across P and E.
    // Keep each root's public identity when comparing them.
    fn array_alias_guard(&mut self, left: &str, right: &str) -> Option<Expr> {
        if left == right {
            return Some(b::lit_bool(true));
        }
        if !self.array_roots_may_alias(left, right) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:628:53", None, None)
        }
        let (left, right) = if left <= right {
            (left, right)
        } else {
            (right, left)
        };
        Some(b::eq(
            self.observed_array_reference(left),
            self.observed_array_reference(right),
        ))
    }

    fn array_slot_sources(&mut self, root: &str, index: i64) -> Vec<(Expr, Expr)> {
        let roots: Vec<_> = self
            .source_array_writes
            .iter()
            .filter_map(|(name, indices)| indices.contains(&index).then(|| name.clone()))
            .collect();
        roots
            .into_iter()
            .filter_map(|other| {
                let aliases = self.array_alias_guard(root, &other)?;
                Some((self.source_array_reference(&other), aliases))
            })
            .collect()
    }

    fn check_source_bounds(&mut self, root: &str, index: i64, path: &Expr, bounds: &str) -> Expr {
        let fails = math::normalize(bounds_failure(root, index));
        self.throw_source_on_path(b::and(path.clone(), fails.clone()), bounds);
        math::normalize(b::and(path.clone(), b::not(fails)))
    }

    pub(super) fn store_owned_integer_array(
        &mut self,
        array: &LocalIntArray,
        index: Value,
        value: Value,
        path: Expr,
        out_of_bounds: &str,
    ) -> Result<()> {
        let path = self.normal_path(path);
        if path.as_bool() == Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:669:42", None, None)
        }
        (need(
            value.ty() == Ty::Integer,
            "array store requires an exact integer",
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/source_arrays.rs:400:1",
                None,
                None,
            )
        });
        if let LocalIntArray::Selection { guard, yes, no } = array {
            self.budget();
            (self.store_owned_integer_array(
                yes,
                index.clone(),
                value.clone(),
                b::and(path.clone(), guard.clone()),
                out_of_bounds,
            )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/source_arrays.rs:409:1", None, None));
            return self.store_owned_integer_array(
                no,
                index,
                value,
                b::and(path, b::not(guard.clone())),
                out_of_bounds,
            );
        }
        (need(
            index.ty() == Ty::Integer,
            "array subscript must be an exact integer",
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/source_arrays.rs:421:1",
                None,
                None,
            )
        });
        let index = self.normalize_execution_value(index.scalar()?);
        // Index arms have already been evaluated. Reuse their first-match
        // domains to touch only the actual candidate slots, even for a
        // large Zeroed identity. Nothing here re-runs index or RHS code.
        if let Some((arms, fallback)) = index.as_total_case_when() {
            let mut remaining = path;
            for (guard, selected) in arms {
                self.budget();
                let branch =
                    self.normalize_execution_value(b::and(remaining.clone(), guard.clone()));
                (self.store_owned_integer_array(
                    array,
                    Value::Term(Ty::Integer, selected.clone()),
                    value.clone(),
                    branch,
                    out_of_bounds,
                )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/source_arrays.rs:438:1", None, None));
                remaining =
                    self.normalize_execution_value(b::and(remaining, b::not(guard.clone())));
                if remaining.as_bool() == Some(false) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:716:55", None, None)
                }
            }
            return self.store_owned_integer_array(
                array,
                Value::Term(Ty::Integer, fallback.clone()),
                value,
                remaining,
                out_of_bounds,
            );
        }
        let array = array.concrete();
        let live = self.local_array_in_bounds(array, &index, path, out_of_bounds);
        if live.as_bool() == Some(false) {
            return Ok(());
        }
        let reference = array.reference();
        let value = value.scalar()?;
        if let Some(length) = array
            .closed_length()
            .filter(|_| literal_integer(&index).is_none())
        {
            // Each real slot receives one guarded write in the already
            // acquired interpreter domain. This never repeats the index,
            // RHS, or any of their effects, and spends the ordinary budget.
            for slot in 0..length {
                self.budget();
                let equal = b::eq(index.clone(), b::lit_int(slot));
                let guard = self.normalize_execution_value(b::and(live.clone(), equal));
                if guard.as_bool() != Some(false) {
                    self.realtime_store.store_index(
                        guard,
                        reference.clone(),
                        b::lit_int(slot),
                        value.clone(),
                    );
                }
            }
        } else {
            self.realtime_store
                .store_index(live, reference, index, value);
        }
        Ok(())
    }

    pub(super) fn store_array(
        &mut self,
        array: Value,
        index: Value,
        rhs: Value,
        path: Expr,
        bounds: &str,
    ) -> Result<()> {
        if let Value::Sequence {
            item: Ty::Ref,
            name,
            null,
        } = array
        {
            return self.check_reference_array_store(&name, null, index, rhs, path, bounds);
        }
        self.store_integer_array(array, index, rhs, path, bounds)
    }

    pub(super) fn store_integer_array(
        &mut self,
        array: Value,
        index: Value,
        rhs: Value,
        path: Expr,
        bounds: &str,
    ) -> Result<()> {
        // The RHS operand supplies the continuing path after all three operands.
        (need(
            rhs.ty() == Ty::Integer,
            "source array update requires an exact integer value",
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/source_arrays.rs:497:1",
                None,
                None,
            )
        });
        if let Value::SelectedArray { guard, yes, no } = array {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:785:64", None, None)
        }
        if let Value::LocalIntArray(local) = array {
            return self.store_owned_integer_array(&local, index, rhs, path, bounds);
        }
        let (root, null) = array_root(array)?;
        let path = self.source_nonnull_array_path(path, null);
        if path.as_bool() == Some(false) {
            return Ok(());
        }
        normalizer_feedback::assert_invariant!(
            index.ty() == Ty::Integer,
            "array subscript must be an exact integer"
        );
        let index = index.scalar()?;
        let path = self.normal_path(path);
        let Some(index) = literal_integer(&index) else {
            let live = self.array_in_bounds(&borrowed_array_length(&root), &index, path, bounds);
            // A failing access needs no write target. Require a concrete
            // position only when a borrowed array slot can actually change.
            return need(
                live.as_bool() == Some(false),
                "array subscript must be a constant",
            );
        };
        normalizer_feedback::assert_invariant!(
            i32::try_from(index).is_ok(),
            "array subscript outside Java int range"
        );
        let value = rhs.scalar()?;
        let guard = self.check_source_bounds(&root, index, &path, bounds);
        if guard.as_bool() != Some(false) {
            let identity = self.source_array_reference(&root);
            self.realtime_store.store_guarded(
                guard.clone(),
                identity,
                index.to_string(),
                value.clone(),
            );
            self.source_array_writes
                .entry(root.clone())
                .or_default()
                .insert(index);
            self.realtime_effects.write_array(guard, root, index, value);
        }
        Ok(())
    }

    fn check_reference_array_store(
        &mut self,
        root: &str,
        null: Expr,
        index: Value,
        rhs: Value,
        path: Expr,
        bounds: &str,
    ) -> Result<()> {
        let path = self.source_nonnull_array_path(path, null);
        if path.as_bool() == Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:845:42", None, None)
        }
        need(
            index.ty() == Ty::Integer,
            "reference array subscript must be an exact integer",
        )?;
        let index = index.scalar()?;
        let outside = b::or(
            b::lt(index.clone(), b::lit_int(0)),
            b::ge(index, borrowed_array_length(root)),
        );
        let outside = self.condition_under_path(outside, &path);
        self.throw_source_on_path(b::and(path.clone(), outside), bounds);
        let path = self.node_live_path(path);
        if path.as_bool() == Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:857:42", None, None)
        }

        // The acquired array root carries the component contract; a local
        // covariant view cannot replace it with the view's declared type.
        let component = self
            .entry_context
            .parameter_type(root)
            .and_then(|source| source.trim_end_matches('?').strip_suffix("[]"))
            .ok_or_else(|| fail("reference array store needs an acquired source component"))?
            .to_owned();
        let value = rhs.scalar()?;
        let incompatible =
            self.reference_array_component_mismatch(&value, &rhs.ty(), &component)?;
        let incompatible = self.condition_under_path(incompatible, &path);
        self.throw_source_on_path(
            b::and(path.clone(), incompatible),
            "java.lang.ArrayStoreException",
        );
        let live = self.node_live_path(path);
        if live.as_bool() != Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:875:42", None, None)
        }
        Ok(())
    }

    fn reference_array_component_mismatch(
        &mut self,
        value: &Expr,
        ty: &Ty,
        component: &str,
    ) -> Result<Expr> {
        use math::domains::source_type_guard::{boxed_primitive_content, widened_text_content};

        if value.is_null() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:893:28", None, None)
        }
        if let Some(owner) = self.source_objects.nominal_owner(value) {
            // The source record profile supports closed nominal layouts.
            // A nullable source object can still contribute a null reference.
            return Ok(if owner == component {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:899:45", None, None)
            } else {
                b::not(self.source_object_null(value))
            });
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:815:9", None, None)
        }
    }

    pub(super) fn read_record_array_field(
        &mut self,
        array: Value,
        index: Value,
        path: Expr,
        field: &str,
        returns: &Ty,
    ) -> Result<Value> {
        let Value::Sequence {
            item: Ty::Ref,
            name,
            null,
        } = array
        else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:930:72", None, None)
        };
        let primitive = match returns {
            Ty::Integer => math::Primitive::Number,
            Ty::Bool => math::Primitive::Boolean,
            _ => normalizer_feedback::unreachable!("the adapter types an indexed record field"),
        };
        let index = self.normalize_execution_value(index.scalar()?);
        let active = self.source_nonnull_array_path(path, null);
        let outside = if let Some(position) = literal_integer(&index) {
            bounds_failure(&name, position)
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:942:16", None, None)
        };
        let outside = self.condition_under_path(outside, &active);
        self.throw_source_on_path(
            b::and(active, outside),
            "java.lang.ArrayIndexOutOfBoundsException",
        );
        Ok(Value::Term(
            returns.clone(),
            math::domains::relation::positional::field_at(&name, index, field, primitive),
        ))
    }

    pub(super) fn read_integer_array(
        &mut self,
        array: Value,
        index: Value,
        path: Expr,
        bounds: &str,
    ) -> Result<Value> {
        if let Value::SelectedArray { guard, yes, no } = array {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:966:64", None, None)
        }
        if let Value::LocalIntArray(local) = array {
            (need(
                index.ty() == Ty::Integer,
                "array subscript must be an exact integer",
            )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/source_arrays.rs:600:1", None, None));
            return self.read_owned_integer_array(&local, index.scalar()?, path, bounds);
        }
        let (root, null) = array_root(array)?;
        let path = self.source_nonnull_array_path(path, null);
        if path.as_bool() == Some(false) {
            return Ok(Value::Term(Ty::Integer, b::lit_null()));
        }
        (need(
            index.ty() == Ty::Integer,
            "array subscript must be an exact integer",
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/source_arrays.rs:611:1",
                None,
                None,
            )
        });
        let expression = math::normalize(index.scalar()?);
        let path = self.normal_path(path);
        let Some(index) = literal_integer(&expression) else {
            // A noncompact exact integer can still participate in the
            // same bounds proof. Never truncate it to a machine subscript.
            let exact_integer = expression
                .as_lit()
                .is_none_or(|value| value.as_integer().is_some());
            need(exact_integer, "array subscript must be an exact integer")?;
            return self.read_symbolic_array_slot(&root, expression, path, bounds);
        };
        let guard = self.check_source_bounds(&root, index, &path, bounds);
        if guard.as_bool() == Some(false) {
            return Ok(Value::Term(Ty::Integer, b::lit_null()));
        }
        let sources = self.array_slot_sources(&root, index);
        let slot = self.realtime_store.read_matching_with_initial(
            &index.to_string(),
            &guard,
            original_slot(&root, index),
            |reference| {
                sources
                    .iter()
                    .find(|(identity, _)| identity == reference)
                    .map(|(_, aliases)| aliases.clone())
            },
        );
        Ok(Value::Term(Ty::Integer, slot))
    }

    fn local_array_in_bounds(
        &mut self,
        array: &ConcreteLocalArray,
        index: &Expr,
        path: Expr,
        out_of_bounds: &str,
    ) -> Expr {
        if let ConcreteLocalArray::Projection { source, .. } = array {
            if literal_integer(index) == Some(0) {
                // The first position exists exactly when the complete
                // projection's source has a row.
                let outside = b::not(r::relation_exists(RelationExpr::base(source, "r")));
                let outside = self.condition_under_path(outside, &path);
                self.throw_source_on_path(b::and(path.clone(), outside), out_of_bounds);
                return self.normal_path(path);
            }
        }
        self.array_in_bounds(&array.length_expr(), index, path, out_of_bounds)
    }

    fn array_in_bounds(
        &mut self,
        length: &Expr,
        index: &Expr,
        path: Expr,
        out_of_bounds: &str,
    ) -> Expr {
        if literal_integer(length).is_some_and(|length| {
            length == 0 || literal_integer(index).is_some_and(|slot| !(0..length).contains(&slot))
        }) || self
            .condition_under_path(b::eq(length.clone(), b::lit_int(0)), &path)
            .as_bool()
            == Some(true)
        {
            self.throw_source_on_path(path, out_of_bounds);
            return b::lit_bool(false);
        }
        let outside = b::or(
            b::lt(index.clone(), b::lit_int(0)),
            b::ge(index.clone(), length.clone()),
        );
        let outside = self.condition_under_path(outside, &path);
        self.throw_source_on_path(b::and(path.clone(), outside), out_of_bounds);
        self.normal_path(path)
    }

    pub(super) fn read_owned_integer_array(
        &mut self,
        array: &LocalIntArray,
        index: Expr,
        path: Expr,
        out_of_bounds: &str,
    ) -> Result<Value> {
        if let LocalIntArray::Selection { guard, yes, no } = array {
            return self.observe_array_selection(guard, yes, no, path, |engine, arm, domain| {
                engine.read_owned_integer_array(arm, index.clone(), domain, out_of_bounds)
            });
        }
        let array = array.concrete();
        let live = self.local_array_in_bounds(array, &index, path, out_of_bounds);
        if live.as_bool() == Some(false) {
            return Ok(Value::Term(Ty::Integer, b::lit_null()));
        }
        Ok(self.read_owned_integer_array_in_bounds(array, index, live))
    }

    /// Read the earliest position on a certified local array range. A slice
    /// without an explicit upper bound extends to the selected array's end.
    pub(super) fn first_owned_integer_array(
        &mut self,
        array: &LocalIntArray,
        index: &Expr,
        upper: Option<&Expr>,
        fallback: &Value,
        path: Expr,
    ) -> Result<Value> {
        if let LocalIntArray::Selection { guard, yes, no } = array {
            return self.observe_array_selection(guard, yes, no, path, |engine, arm, domain| {
                engine.first_owned_integer_array(arm, index, upper, fallback, domain)
            });
        }
        let array = array.concrete();
        let length = array.length_expr();
        let end = upper.unwrap_or(&length);
        let available = self.condition_under_path(b::lt(index.clone(), end.clone()), &path);
        if available.as_bool() == Some(false) {
            return Ok(fallback.clone());
        }
        let live = self.normal_path(b::and(path, available.clone()));
        let index = super::kernel_execution::project_normal_return(index.clone(), &live);
        let value = self.read_owned_integer_array_in_bounds(array, index, live);
        if available.as_bool() == Some(true) {
            Ok(value)
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:1114:16", None, None)
        }
    }

    fn read_owned_integer_array_in_bounds(
        &mut self,
        array: &ConcreteLocalArray,
        index: Expr,
        live: Expr,
    ) -> Value {
        let reference = array.reference();
        let value = if let Some(slot) = literal_integer(&index) {
            self.read_local_array_slot(array, &reference, slot, &live)
        } else if array.closed_length().is_none() {
            self.realtime_store.read_index(
                &reference,
                &index,
                &live,
                array.initial_symbolic_value(&index),
            )
        } else {
            let positions = self.source_local_array_positions(array, &reference);
            let mut arms = Vec::new();
            for position in positions {
                self.budget();
                let selected = b::eq(index.clone(), b::lit_int(position));
                let domain = math::normalize(b::and(live.clone(), selected.clone()));
                if domain.as_bool() == Some(false) {
                    continue;
                }
                arms.push((
                    selected,
                    self.read_local_array_slot(array, &reference, position, &domain),
                ));
            }
            let fallback = match array {
                ConcreteLocalArray::Initialized { .. } => {
                    arms.pop()
                        .unwrap_or_else(|| {
                            normalizer_feedback::unreachable!(
                                "an initialized array has a live slot on its in-bounds domain"
                            )
                        })
                        .1
                }
                ConcreteLocalArray::Zeroed { .. } => b::lit_int(0),
                ConcreteLocalArray::Projection { .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:1156:58", None, None) }
            };
            self.normalize_execution_value(b::case_when(arms, fallback))
        };
        Value::Term(Ty::Integer, value)
    }

    pub(super) fn local_array_identity_eq(
        &mut self,
        left: &LocalIntArray,
        right: &LocalIntArray,
    ) -> Result<Expr> {
        self.budget();
        if left == right {
            return Ok(b::lit_bool(true));
        }
        let result = match (left, right) {
            (LocalIntArray::Selection { guard, yes, no }, _) => b::case_when(
                vec![(guard.clone(), self.local_array_identity_eq(yes, right)?)],
                self.local_array_identity_eq(no, right)?,
            ),
            (_, LocalIntArray::Selection { guard, yes, no }) => b::case_when(
                vec![(guard.clone(), self.local_array_identity_eq(left, yes)?)],
                self.local_array_identity_eq(left, no)?,
            ),
            _ => {
                let left = left.concrete();
                let right = right.concrete();
                // These references come from actual simulated allocations.
                // Their contents and the order of allocation do not decide
                // equality, and no internal address is published.
                b::lit_bool(left.reference() == right.reference())
            }
        };
        Ok(self.normalize_execution_value(result))
    }

    fn read_local_array_slot(
        &self,
        array: &ConcreteLocalArray,
        reference: &Expr,
        slot: i64,
        domain: &Expr,
    ) -> Expr {
        let initial = array.initial_value(slot);
        self.realtime_store
            .read_index(reference, &b::lit_int(slot), domain, initial)
    }

    fn source_local_array_positions(
        &self,
        array: &ConcreteLocalArray,
        reference: &Expr,
    ) -> BTreeSet<i64> {
        match array {
            ConcreteLocalArray::Initialized { values, .. } => (0..values.len() as i64).collect(),
            // Only written positions can depart from zero, even when the
            // allocated array would be too large to enumerate.
            ConcreteLocalArray::Zeroed { .. } => {
                self.realtime_store
                    .entries()
                    .iter()
                    .filter(|entry| entry.reference == *reference)
                    .map(|entry| {
                        let index = entry.index();
                        literal_integer(index).expect_invariant(
                            "closed array writes are assigned to enumerated index slots"
                        )
                    })
                    .collect()
            }
            ConcreteLocalArray::Projection { .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:1229:54", None, None) }
        }
    }

    // The selection has already been evaluated. Dispatch only the current
    // observation, preserving the original array identity in each arm.
    pub(super) fn observe_array_selection<T>(
        &mut self,
        guard: &Expr,
        yes: &T,
        no: &T,
        path: Expr,
        mut observe: impl FnMut(&mut Self, &T, Expr) -> Result<Value>,
    ) -> Result<Value> {
        self.budget();
        let mut on = |array, path| -> Result<Option<Value>> {
            // Even without prior throws, the caller path can exclude this identity arm.
            let path = self.normalize_execution_value(self.normal_path(path));
            if path.as_bool() == Some(false) {
                return Ok(None);
            }
            let value = observe(self, array, path.clone())?;
            Ok((self.normal_path(path).as_bool() != Some(false)).then_some(value))
        };
        let yes_value = on(yes, b::and(path.clone(), guard.clone()))?;
        let no_value = on(no, b::and(path, b::not(guard.clone())))?;
        match (yes_value, no_value) {
            (Some(yes), Some(no)) => self.choose(guard.clone(), yes, no),
            (Some(value), None) | (None, Some(value)) => Ok(value),
            (None, None) => Ok(Value::Term(Ty::Integer, b::lit_null())),
        }
    }

    fn read_symbolic_array_slot(
        &mut self,
        root: &str,
        index: Expr,
        path: Expr,
        bounds: &str,
    ) -> Result<Value> {
        let outside = b::or(
            b::lt(index.clone(), b::lit_int(0)),
            b::ge(index.clone(), borrowed_array_length(root)),
        );
        self.throw_source_on_path(b::and(path.clone(), outside), bounds);
        let live = self.normal_path(path);
        if live.as_bool() == Some(false) {
            return Ok(Value::Term(Ty::Integer, b::lit_null()));
        }
        let original = r::relation_nth_value(initial_array(root), index.clone());
        let positions: BTreeSet<_> = self
            .source_array_writes
            .values()
            .flatten()
            .copied()
            .collect();
        let mut arms = Vec::new();
        for position in positions {
            let selected = b::eq(index.clone(), b::lit_int(position));
            let active = math::normalize(b::and(live.clone(), selected.clone()));
            if active.as_bool() == Some(false) {
                continue;
            }
            let sources = self.array_slot_sources(root, position);
            let initial = original_slot(root, position);
            let updated = self.realtime_store.read_matching_with_initial(
                &position.to_string(),
                &active,
                initial.clone(),
                |reference| {
                    sources
                        .iter()
                        .find(|(identity, _)| identity == reference)
                        .map(|(_, alias)| alias.clone())
                },
            );
            if updated != initial {
                arms.push((selected, updated));
            }
        }
        // The index selections are disjoint. The fallback is the original
        // slot of the same snapshot on the already checked normal domain.
        let value = if arms.is_empty() {
            original
        } else {
            b::case_when(arms, original)
        };
        Ok(Value::Term(Ty::Integer, math::normalize(value)))
    }

    pub(super) fn iterate_integer_array(
        &mut self,
        array: Value,
        item: &str,
        body: &[actions::Action],
        frame: &mut Env,
        returns: &Ty,
    ) -> Result<()> {
        let Value::LocalIntArray(array) = array else {
            let (_, null) = array_root(array)?;
            let live = self.source_nonnull_array_path(self.action_path.clone(), null);
            if live.as_bool() == Some(false) {
                return Ok(());
            }
            return Err(crate::preprocess::required(
                "NORM-LOOP",
                self.selected_entry.id,
                "iteration over an input array requires a closed evaluation of its body",
                "保留输入数组及循环体，给出可整体求值的等价规则。",
            )
            .into());
        };
        if let LocalIntArray::Selection { guard, yes, no } = array {
            return self.action_alternatives(guard, frame, None, |engine, taken, local| {
                let selected = if taken { &yes } else { &no };
                engine.iterate_integer_array(
                    Value::LocalIntArray((**selected).clone()),
                    item,
                    body,
                    local,
                    returns,
                )
            });
        }
        let array = array.concrete();
        let reference = array.reference();
        let entry = self.action_path.clone();
        let length = array.closed_length().ok_or_else::<String, _>(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:1350:58", None, None))?;
        for slot in 0..length {
            self.action_path = self.node_live_path(entry.clone());
            if self.action_path.as_bool() == Some(false) {
                break;
            }
            self.budget();
            let value = self.read_local_array_slot(array, &reference, slot, &self.action_path);
            self.action_region(
                realtime_state::RegionExit::LoopNext,
                frame,
                |engine, outer| {
                    let mut iteration = outer.clone();
                    iteration.insert(item.to_owned(), Value::Term(Ty::Integer, value));
                    engine.action_steps(body, &mut iteration, returns)?;
                    for (name, binding) in outer {
                        *binding = iteration
                            .remove(name)
                            .expect_invariant("an iteration retains its outer slots");
                    }
                    Ok(())
                },
            )?;
        }
        self.action_path = entry;
        Ok(())
    }

    fn sum_symbolic_array_writes(
        &mut self,
        array: &ConcreteLocalArray,
        reference: &Expr,
        path: &Expr,
        mut total: Expr,
    ) -> Expr {
        // Each guarded write changes the sum by its value minus the value
        // at that same index immediately before the write. Aliasing indices
        // therefore overwrite correctly without enumerating the length.
        let writes: Vec<_> = self
            .realtime_store
            .entries()
            .iter()
            .enumerate()
            .filter(|(_, entry)| &entry.reference == reference)
            .map(|(position, entry)| (position, entry.clone()))
            .collect();
        for (position, entry) in writes {
            self.budget();
            let guard = self.condition_under_path(entry.guard.clone(), path);
            if guard.as_bool() == Some(false) {
                continue;
            }
            let domain = math::normalize(b::and(path.clone(), guard.clone()));
            let index = entry.index();
            let prior = self.realtime_store.read_index_before(
                position,
                reference,
                index,
                &domain,
                array.initial_symbolic_value(index),
            );
            let delta = b::sub(entry.value, prior);
            total = b::add(total, b::case_when(vec![(guard, delta)], b::lit_int(0)));
        }
        total
    }

    pub(super) fn sum_acquired_integer_array(
        &mut self,
        array: Value,
        start: Expr,
        offset: i64,
        path: Expr,
    ) -> Result<Value> {
        if let Value::SelectedArray { guard, yes, no } = array {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:1414:64", None, None)
        }
        let path = self.normal_path(path);
        if let Value::LocalIntArray(local) = array {
            if let LocalIntArray::Selection { guard, yes, no } = local {
                return self.observe_array_selection(
                    &guard,
                    yes.as_ref(),
                    no.as_ref(),
                    path,
                    |engine, arm, domain| {
                        engine.sum_acquired_integer_array(
                            Value::LocalIntArray(arm.clone()),
                            start.clone(),
                            offset,
                            domain,
                        )
                    },
                );
            }
            let local = local.concrete();
            let reference = local.reference();
            // Contribution from the fixed per-element offset is independent
            // of slot contents. Read the actual shared store for each other
            // contribution at the loop's entry on this path.
            let mut total = if offset == 0 {
                start
            } else {
                b::add(start, b::mul(b::lit_int(offset), local.length_expr()))
            };
            if local.closed_length().is_none() {
                if let ConcreteLocalArray::Projection { source, field, .. } = local {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_arrays.rs:1448:85", None, None)
                }
                total = self.sum_symbolic_array_writes(local, &reference, &path, total);
            } else {
                for slot in self.source_local_array_positions(local, &reference) {
                    self.budget();
                    total = b::add(
                        total,
                        self.read_local_array_slot(local, &reference, slot, &path),
                    );
                }
            }
            return Ok(Value::Term(
                Ty::Integer,
                self.normalize_execution_value(total),
            ));
        }
        let (root, null) = array_root(array)?;
        let path = self.source_nonnull_array_path(path, null);
        if path.as_bool() == Some(false) {
            return Ok(Value::Term(Ty::Integer, b::lit_null()));
        }
        let each = b::acquired_integer_row("value");
        let each = if offset == 0 {
            each
        } else {
            b::add(each, b::lit_int(offset))
        };
        let mut total = b::add(start, r::relation_sum(initial_array(&root), each));
        let indices: BTreeSet<_> = self
            .source_array_writes
            .values()
            .flatten()
            .copied()
            .collect();
        if !indices.is_empty() {
            for &index in &indices {
                let original = original_slot(&root, index);
                let bound = math::normalize(b::not(bounds_failure(&root, index)));
                let valid = math::normalize(b::and(path.clone(), bound.clone()));
                let sources = self.array_slot_sources(&root, index);
                let updated = self.realtime_store.read_matching_with_initial(
                    &index.to_string(),
                    &valid,
                    original.clone(),
                    |reference| {
                        sources
                            .iter()
                            .find(|(identity, _)| identity == reference)
                            .map(|(_, aliases)| aliases.clone())
                    },
                );
                if updated == original {
                    continue;
                }
                // Offset applies to every row before and after replacement, so
                // it cancels between the old and new contributions.
                if let Some((arms, _)) = updated
                    .as_total_case_when()
                    .filter(|(_, fallback)| *fallback == &original)
                {
                    // A successful same-object indexed write itself proves
                    // that the slot exists; its guard protects the old read.
                    total = b::add(total, guarded_slot_delta(arms, &original, &path));
                } else if b::path_implies(&path, &bound) {
                    total = b::add(b::sub(total, original), updated);
                } else {
                    // The input aggregate is acquired on both paths. Select
                    // only the indexed delta inside the bounds domain.
                    let correction =
                        b::case_when(vec![(bound, b::sub(updated, original))], b::lit_int(0));
                    total = b::add(total, correction);
                }
            }
        }
        let total = self.normalize_execution_value(total);
        let order = self.execution_order(total.has_heap_ref());
        Ok(Value::Term(
            Ty::Integer,
            math::normalize::order_acquired_integer_sum(total, &order),
        ))
    }
}
