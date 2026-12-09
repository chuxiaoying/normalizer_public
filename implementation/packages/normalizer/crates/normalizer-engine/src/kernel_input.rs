//! Typed, closed semantic definitions lowered into the existing math IR.
//! No library inference, executable plugins, opaque function summaries or samples
//! participate in normalization. Every supplied method/definition is checked.
use crate::runtime_heap::Heap;
use math::{
    builder as b,
    domains::relation::{self as r, RelationExpr},
    BinOpKind, Expr, ScalarSymbolType, SymVarOrigin,
};
pub use normalizer_ir::carrier::{
    AdmittedConstant, ExactDecimalOperator, Function, Node, OrderedMapKey, OrderedMapPresence,
    OrderedMapSource, Origin, Parameter,
};
use serde::Deserialize;
#[path = "normalized_actions.rs"]
pub mod actions;
#[path = "kernel_execution.rs"]
mod kernel_execution;
use kernel_execution::Engine;
#[path = "realtime_state.rs"]
mod realtime_state;
#[path = "normalized_tasks.rs"]
mod tasks;
#[path = "normalized_values.rs"]
mod values;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

type Result<T> = std::result::Result<T, String>;

/// Canonical wire schema for a closed input delivered to the normalizer core.
pub const KERNEL_INPUT_SCHEMA: &str = "normalizer.kernel-input/1";

pub fn fail(message: impl AsRef<str>) -> String {
    crate::preprocess::required("NORM-PROJECT", "kernel-input/1", message.as_ref(),
        "按诊断 skill 字段中的指南交付闭合、类型正确的 Java 和语义定义；缺失能力须报告，不得增加黑盒、截断集合或删除异常。")
}
pub fn need(ok: bool, msg: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(fail(msg))
    }
}
pub use normalizer_ir::executable::ValueType as Ty;

fn parse_ir_type(source: &str) -> Result<Ty> {
    Ty::parse_wire(source).map_err(fail)
}

#[derive(Clone, PartialEq)]
enum Value {
    PendingLocal,
    UnreadArgument(Ty),
    ConditionalLocal {
        initialized_on: Expr,
        value: Box<Value>,
    },
    Term(Ty, Expr),
    DisplayedDecimal {
        value: Expr,
        display: DecimalDisplay,
    },
    TupleFlag(tuple_observation::FieldRead),
    /// A host-proven lower bound, never inferred from the displayed Expr.
    IntegerFloor {
        value: Expr,
        evidence: IntegerFloor,
    },
    Rows(business_relation::AcquiredRows),
    LocalIntArray(source_arrays::LocalIntArray),
    LocalTextMap(source_map::LocalTextMap),
    Sequence {
        item: Ty,
        /// Identity of the acquired array, unchanged by lexical aliasing.
        name: String,
        null: Expr,
    },
}

#[derive(Clone, PartialEq)]
struct DecimalDisplay {
    text: Expr,
    negated: Expr,
    acquired_on: Expr,
}

impl DecimalDisplay {
    fn select(guard: Expr, yes: Option<Self>, no: Option<Self>) -> Self {
        let join = realtime_state::join_value;
        let unavailable = || Self {
            text: b::lit_null(),
            negated: b::lit_null(),
            acquired_on: b::lit_bool(false),
        };
        // The numeric value is available throughout the join; display text
        // is meaningful only in the separately retained acquisition domain.
        let yes = yes.unwrap_or_else(unavailable);
        let no = no.unwrap_or_else(unavailable);
        Self {
            text: join(guard.clone(), yes.text, no.text),
            negated: join(guard.clone(), yes.negated, no.negated),
            acquired_on: join(guard, yes.acquired_on, no.acquired_on),
        }
    }
}

#[derive(Clone, PartialEq)]
enum IntegerFloor {
    Lower {
        lower: math::Integer,
        domain: Expr,
    },
    Selected {
        condition: Expr,
        yes: Box<Value>,
        no: Box<Value>,
    },
}

impl Value {
    /// Dense values already materialized on this execution path share a
    /// length observation; a borrowed nullable source still needs its guard.
    fn materialized_array_length(&self) -> Option<Expr> {
        match self {
            Self::LocalIntArray(array) => Some(array.length_expr()),
            Self::Rows(rows) => Some(rows.length_expr()),
            _ => None,
        }
    }

    fn ty(&self) -> Ty {
        match self {
            Self::PendingLocal => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:143:35", None, None),
            Self::ConditionalLocal { value, .. } => value.ty(),
            Self::Term(t, _) | Self::UnreadArgument(t) => t.clone(),
            Self::DisplayedDecimal { .. } => Ty::Decimal,
            Self::TupleFlag(_) => Ty::Bool,
            Self::IntegerFloor { .. } => Ty::Integer,
            Self::Rows(_) => Ty::LocalRelation,
            Self::LocalTextMap(_) => Ty::LocalTextMap,
            Self::LocalIntArray(_) => Ty::Seq(Box::new(Ty::Integer)),
            Self::Sequence { item, .. } => Ty::Seq(Box::new(item.clone())),
        }
    }
    fn certified_integer_floor(&self, path: &Expr) -> Option<math::Integer> {
        match self {
            Self::IntegerFloor { evidence: IntegerFloor::Lower { lower, domain }, .. }
                if ({ normalizer_feedback::expect_condition({ normalizer_feedback::expect_condition(path.as_bool() != Some(false), true, "unobserved condition R291"); b::path_implies(path, domain) }, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:159:20"); true }) =>
            {
                Some(lower.clone())
            }
            Self::IntegerFloor { evidence: IntegerFloor::Selected { condition, yes, no }, .. } => {
                let (yes_path, no_path) = b::first_match_domains(path.clone(), condition);
                match (yes_path.as_bool(), no_path.as_bool()) {
                    (Some(false), Some(false)) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:166:51", None, None),
                    (Some(false), _) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:167:41", None, None),
                    (_, Some(false)) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:168:41", None, None),
                    _ => Some(yes.certified_integer_floor(&yes_path)?.min(
                        no.certified_integer_floor(&no_path)?,
                    )),
                }
            }
            Self::Term(Ty::Integer, value) => value.as_lit()?.as_integer(),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:175:18", None, None),
        }
    }

    fn scalar(&self) -> Result<Expr> {
        match self {
            Self::Term(_, e)
            | Self::IntegerFloor { value: e, .. }
            | Self::DisplayedDecimal { value: e, .. } => Ok(e.clone()),
            Self::TupleFlag(read) => read.evaluate(),
            _ => Err(fail("expected scalar")),
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    #[serde(default)]
    pub entry_contexts: BTreeMap<String, business_entry::EntryContext>,
    pub schema: String,
    pub entries: Vec<String>,
    pub functions: BTreeMap<String, Function>,
    #[serde(default)]
    pub heap_fields: BTreeMap<String, String>,
    #[serde(default)]
    pub exceptions: BTreeMap<String, String>,
    #[serde(default)]
    pub ports: BTreeMap<String, actions::Port>,
}
type ExecutableProgram<'a> = normalizer_ir::executable::Program<Ty, &'a Node>;
type ExecutableFunction<'a> = normalizer_ir::executable::Function<Ty, &'a Node>;

trait CheckFunction {
    fn checked(&self) -> Result<ExecutableFunction<'_>>;
}
impl CheckFunction for Function {
    fn checked(&self) -> Result<ExecutableFunction<'_>> {
        use normalizer_ir::executable::{Parameter as IrParameter, Signature};
        let mut names = BTreeSet::new();
        let parameters = self
            .params
            .iter()
            .map(|p| {
                { if !(({ normalizer_feedback::expect_condition(binding_identifier(&p.name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:218:21"); true }) && ({ normalizer_feedback::expect_condition(names.insert(&p.name), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:211:218"); true })) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:211:17", "duplicate/invalid executable parameter"), None, None); } };
                Ok(IrParameter {
                    name: p.name.clone(),
                    ty: parse_ir_type(&p.typ)?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(ExecutableFunction {
            signature: Signature {
                parameters,
                returns: parse_ir_type(&self.returns)?,
            },
            source_path: self.origin.path.clone(),
            body: &self.body,
        })
    }
}

impl Project {
    fn check_executable(&self) -> Result<ExecutableProgram<'_>> {
        let functions = self
            .functions
            .iter()
            .map(|(id, function)| Ok((id.clone(), function.checked()?)))
            .collect::<Result<_>>()?;
        Ok(ExecutableProgram { functions })
    }
}

fn emit_stage_profile(stage: &str, started: Instant, detail: impl AsRef<str>) {
    if crate::profile::enabled() {
        crate::profile::event(
            "kernel_input.stage",
            &format!(
                "stage={stage} elapsed_us={} {}",
                started.elapsed().as_micros(),
                detail.as_ref()
            ),
        );
    }
}
pub struct Loaded {
    project: Project,
}
impl Loaded {
    pub fn from_lowered(mut input: normalizer_ir::carrier::LoweredEntry) -> Result<Self> {
        input.context.filter_state_to_observed = true;
        let project = Project {
            schema: KERNEL_INPUT_SCHEMA.into(),
            entries: vec![input.entry.clone()],
            entry_contexts: BTreeMap::from([(
                input.entry.clone(),
                business_entry::EntryContext(input.context),
            )]),
            functions: input.functions,
            heap_fields: input.heap_fields,
            exceptions: input.exceptions,
            ports: input.ports,
        };
        Self::from_carrier(project)
    }

    pub fn from_carrier(project: Project) -> Result<Self> {
        normalizer_feedback::assert_invariant!(
            project.schema == KERNEL_INPUT_SCHEMA,
            "the source adapters emit the canonical kernel-input schema"
        );
        let [entry] = project.entries.as_slice() else {
            normalizer_feedback::unreachable!("the source adapters select exactly one entry");
        };
        {
            normalizer_feedback::expect_condition(
                project.entry_contexts.len() == 1,
                true,
                "unobserved condition R294",
            );
            normalizer_feedback::expect_condition(
                project.entry_contexts.contains_key(entry),
                true,
                "unobserved condition R295",
            );
        };
        normalizer_feedback::assert_invariant!(
            project.functions.contains_key(entry),
            "the source adapters construct one executable body for the selected entry"
        );
        Ok(Self { project })
    }

    fn engine<'a>(
        &'a self,
        checked_ports: BTreeMap<String, actions::CheckedPort>,
        selected_entry: kernel_execution::SelectedEntry<'a>,
        executable: &'a ExecutableProgram<'a>,
        entry_context: &'a business_entry::EntryContext,
    ) -> Engine<'a> {
        Engine {
            node_depth: 0,
            max_node_depth: 0,
            source_objects: source_objects::SourceObjects::default(),
            native_failure_causes: Default::default(),
            initializing_static_integers: Default::default(),
            source_text_maps: Default::default(),
            source_relations: Default::default(),
            temporal_definitions: Vec::new(),
            source_array_writes: Default::default(),
            returned_arrays: BTreeMap::new(),
            local_array_elements: BTreeMap::new(),
            project: &self.project,
            executable,
            initializations: BTreeMap::new(),
            closure_captures: BTreeMap::new(),
            lexical_cells: BTreeSet::new(),
            local_object_layouts: BTreeMap::new(),
            data_record_layouts: BTreeMap::new(),
            active: BTreeSet::new(),
            steps: 0,
            selected_entry,
            entry_context,
            state_roots: BTreeMap::new(),
            checked_ports,
            pending_completions: BTreeMap::new(),
            caught_exceptions: Vec::new(),
            retain_abrupt_frame: false,
            next_binding: 0,
            heap: Heap::new(),
            action_path: b::lit_bool(true),
            semantic_calls: 0,
            node_visits: 0,
            branch_splits: 0,
            branch_collapses: 0,
            max_active_calls: 0,
            realtime_store: realtime_state::SymbolicStore::default(),
            realtime_effects: realtime_state::EffectSequence::default(),
            realtime_completion: realtime_state::Completion::Continue,
            realtime_throws: Vec::new(),
        }
    }
    fn execute_entry(
        &self,
        entry: &str,
        context: &business_entry::EntryContext,
    ) -> Result<ExecutionResult> {
        let started = Instant::now();
        let executable = self.project.check_executable()?;
        let (name, function) = executable
            .functions
            .get_key_value(entry)
            .unwrap_or_else(|| {
                normalizer_feedback::unreachable!("validated entry must have an executable body")
            });
        let signature = &function.signature;
        context.validate_ir_signature(signature)?;
        let checked_ports = self.project.validate_state_metadata(context)?;
        emit_stage_profile("prepare", started, "methods=1");
        let mut engine = self.engine(
            checked_ports,
            kernel_execution::SelectedEntry {
                id: entry,
                signature,
            },
            &executable,
            context,
        );
        for check in &context.startup_checks {
            let body = executable
                .functions
                .get(check)
                .ok_or_else(|| fail("missing closed receiver startup check"))?;
            {
                if !(({
                    normalizer_feedback::expect_condition(body.signature.parameters.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:387:17");
                    true
                }) && ({
                    normalizer_feedback::expect_condition(body.signature.returns == Ty::Unit, true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:377:223");
                    true
                })) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:380:13", "receiver startup checks require a closed unit signature"), None, None);
                }
            };
            engine.execute_ir_body(check, body, Vec::new(), b::lit_bool(true))?;
            let continued = engine.realtime_completion.resume_after_normal_return();
            if math::normalize(continued.continuing_guard()).as_bool() != Some(true) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:392:86", None, None)
            }
            engine.realtime_completion = continued;
        }
        engine.source_objects.startup_complete = true;
        let mut args = Vec::with_capacity(signature.parameters.len());
        for p in &signature.parameters {
            let (_, domain) = context.parameter_binding(&p.name)?;
            let nullable = domain.ends_with('?');
            let value = if p.ty == Ty::Ref {
                let (nominal, fields, nullable) = context.borrowed_object_layout(&p.name)?;
                engine.bind_executable_parameter(&p.name, nominal, fields, nullable)?
            } else if context.is_open_reference(&p.name) || domain == "number?" {
                // A nullable decimal uses its input identity for null
                // comparisons. Exact decimal operations need a present value.
                Value::Term(
                    Ty::UnknownInput,
                    b::param(&p.name, ScalarSymbolType::OpaqueReference),
                )
            } else if nullable && p.ty == Ty::Text {
                Value::Term(Ty::Text, b::param(&p.name, ScalarSymbolType::NullableText))
            } else {
                let mut acquired = symbolic(&p.name, &p.ty)?;
                if nullable && !matches!(&p.ty, Ty::Record(_)) {
                    let Value::Sequence { null, .. } = &mut acquired else {
                        normalizer_feedback::unreachable!(
                            "nullable array binding has an acquired source sequence"
                        );
                    };
                    *null = engine.nullable_source_array_root(&p.name);
                }
                acquired
            };
            args.push(value);
        }
        let started = Instant::now();
        engine.emit_stage_profile("entry_execute", started, "begin_entry_execute");
        let value = engine.execute_ir_body(name, function, args, b::lit_bool(true))?;
        engine.emit_stage_profile("entry_execute", started, "completed_entry_execute");
        let record = if signature.returns == Ty::Ref {
            engine.snapshot_executable_result(&value)?
        } else {
            None
        };
        Self::finish_execution(engine, value, signature.clone(), record)
    }

    fn finish_execution(
        mut e: Engine<'_>,
        value: Value,
        signature: normalizer_ir::executable::Signature<Ty>,
        source_record_return: Option<Vec<(String, Expr)>>,
    ) -> Result<ExecutionResult> {
        let realtime_completion = e
            .realtime_completion
            .replace_continue(realtime_state::Completion::Return(value.scalar()?));
        let mut terminal = realtime_completion
            .terminal_alternatives()
            .ok_or_else(|| fail("entry has incomplete control flow"))?;
        for alternative in terminal.as_mut_slice() {
            let realtime_state::TerminalOutcome::Throw {
                class,
                payload,
                object: Some(reference),
            } = &mut alternative.outcome
            else {
                continue;
            };
            if payload.is_some()
                || e.source_objects.allocation_owner(reference) != Some(class.as_str())
            {
                continue;
            }
            let Some(fields) = e.project.local_exception_fields(class, e.entry_context) else {
                continue;
            };
            // Read the escaping object after catch/finally have finished,
            // only on its actual throw domain. No source expression is rerun.
            let mut values = Vec::with_capacity(fields.len());
            for field in fields.keys() {
                let value = e.read_guarded_source_scalar(reference, field, &alternative.guard)?;
                values.push(e.normalize_execution_value(value.scalar()?));
            }
            *payload = Some(b::array_lit(values));
        }
        if signature.returns == Ty::UnknownInput {
            terminal.project_wide_scalar_returns();
        }
        if e.realtime_effects.events().is_empty() {
            terminal.normalize_pure_return_choices(&mut e.temporal_definitions);
        }
        if matches!(&signature.returns, Ty::Vector(item) if matches!(**item, Ty::Integer | Ty::Decimal))
        {
            terminal.normalize_settled_number_vector(|slot, path| {
                e.acquired_number_receipt(slot, path)
            });
        }
        e.emit_profile_metrics("completed");
        Ok(ExecutionResult {
            temporal_definitions: e.temporal_definitions,
            source_state_bindings: e.source_objects.state_bindings,
            native_failure_causes: e.native_failure_causes,
            source_identity_parameters: e.source_objects.compared_parameters,
            source_identity_states: e.source_objects.compared_states,
            source_record_return,
            entry_signature: signature,
            source_tables: e.source_relations.tables,
            acquired_lengths: e.source_relations.acquired_lengths,
            realtime_effects: e.realtime_effects,
            terminal,
        })
    }
}
pub mod business_entry;
mod business_event;
pub mod business_relation;
mod business_sql;
#[path = "kernel_result.rs"]
mod kernel_result;
mod member_choice;
pub(crate) mod port_completion;
mod source_arrays;
mod source_decimal;
mod source_map;
mod source_objects;
mod source_ports;
mod source_range;
mod temporal_graph;
mod tuple_observation;
use kernel_result::ExecutionResult;

pub fn identifier(s: &str) -> bool {
    {
        normalizer_feedback::expect_condition((!s.is_empty()), true, "unobserved condition R300");
        s.bytes()
            .enumerate()
            .all(|(i, c)| c == b'_' || c.is_ascii_alphabetic() || (({ normalizer_feedback::expect_condition(i > 0, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:523:68"); true }) && c.is_ascii_digit()))
    }
}
// Source bindings also include the private slots used by bound references and patterns.
pub fn binding_identifier(s: &str) -> bool {
    // Closed bound references have hygienic synthetic slots which cannot
    // collide with a source declaration or a public entry binding.
    if let Some(id) = s
        .strip_prefix("<bound:")
        .or_else(|| s.strip_prefix("<pattern:"))
        .and_then(|s| s.strip_suffix('>'))
    {
        return {
            normalizer_feedback::expect_condition(
                (!id.is_empty()),
                true,
                "unobserved condition R302",
            );
            id.bytes().all(|b| b.is_ascii_digit())
        };
    }
    {
        normalizer_feedback::expect_condition((!s.is_empty()), true, "unobserved condition R304");
        normalizer_ir::executable::source_identifier(s)
    }
}
const SOURCE_STATE_PREFIX: &str = "$initial_state.";

fn source_state_symbol(name: &str) -> String {
    format!("{SOURCE_STATE_PREFIX}{name}")
}

fn temporal_definition_id(expr: &Expr) -> Option<u64> {
    match expr.as_sym_var() {
        Some(SymVarOrigin::Temporal {
            binding_id,
            primitive_type,
        }) if matches!(primitive_type.as_str(), "integer" | b::RECORD_TEMPORAL_TAG) => {
            Some(*binding_id)
        }
        _ => None,
    }
}

fn is_record_choice(expr: &Expr) -> bool {
    (match expr.as_sym_var() {
        Some(SymVarOrigin::Temporal { primitive_type, .. }) => {
            normalizer_feedback::expect_condition(
                (primitive_type == b::RECORD_TEMPORAL_TAG),
                true,
                "unobserved condition R306",
            );
            true
        }
        _ => false,
    })
}

fn record_choice_projection(expr: &Expr) -> Option<&Expr> {
    let (mut record, _, _) = math::domains::composite::field_projection(expr)?;
    while let Some((parent, _, _)) = math::domains::composite::field_projection(record) {
        record = parent;
    }
    is_record_choice(record).then_some(record)
}

fn integer_definition_id(expr: &Expr) -> Option<u64> {
    expr.as_sym_var()?.integer_temporal_id()
}

fn symbolic(name: &str, t: &Ty) -> Result<Value> {
    Ok(match t {
        Ty::Vector(_) | Ty::Record(_) => {
            Value::Term(t.clone(), math::domains::composite::input(name))
        }
        Ty::Seq(item) => Value::Sequence {
            item: *item.clone(),
            name: name.into(),
            null: b::lit_bool(false),
        },
        Ty::UnknownInput => Value::Term(
            t.clone(),
            b::param(name, ScalarSymbolType::UntrustedSourceValue),
        ),
        Ty::Union(_) => Value::Term(t.clone(), b::param(name, ScalarSymbolType::TypedUnion)),
        Ty::Bool => Value::Term(t.clone(), b::param(name, ScalarSymbolType::Boolean)),
        Ty::Integer => Value::Term(t.clone(), b::param(name, ScalarSymbolType::Integer)),
        Ty::Decimal => Value::Term(t.clone(), b::param(name, ScalarSymbolType::ExactDecimal)),
        Ty::CalendarDate => Value::Term(t.clone(), b::param(name, ScalarSymbolType::CalendarDate)),
        Ty::Text => Value::Term(t.clone(), b::param(name, ScalarSymbolType::Text)),
        // The parameter is still published at its declared position, but
        // this domain contains only one value.
        Ty::Undefined => Value::Term(t.clone(), b::lit_undefined()),
        Ty::Ref
        | Ty::NullableDecimal
        | Ty::Unit
        | Ty::Task(_)
        | Ty::Tuple(_)
        | Ty::OrderedTextMap
        | Ty::LocalTextMap
        | Ty::LocalRelation => return Err(fail("this value type has no input symbol contract")),
    })
}
type Env = BTreeMap<String, Value>;

fn selected_number_type(yes: &Ty, no: &Ty) -> Option<Ty> {
    match (yes, no) {
        (Ty::Integer, Ty::Integer) => Some(Ty::Integer),
        (Ty::Integer | Ty::Decimal, Ty::Integer | Ty::Decimal) => Some(Ty::Decimal),
        _ => None,
    }
}

fn select_symbolic(c: Expr, yes: Value, no: Value) -> Result<Value> {
    let then_ty = yes.ty();
    let else_ty = no.ty();
    let ty = selected_number_type(&then_ty, &else_ty)
        .or_else(|| (then_ty == else_ty).then_some(then_ty))
        .ok_or_else(|| fail("branch result type mismatch"))?;
    let (yes, no) = match (yes, no) {
        (yes, no) if matches!(yes, Value::DisplayedDecimal { .. })
            || matches!(no, Value::DisplayedDecimal { .. }) =>
        {
            let value = realtime_state::join_value(c.clone(), yes.scalar()?, no.scalar()?);
            let evidence = |value| match value {
                Value::DisplayedDecimal { display, .. } => Some(display),
                _ => None,
            };
            return Ok(Value::DisplayedDecimal {
                value,
                display: DecimalDisplay::select(c, evidence(yes), evidence(no)),
            });
        }
        (Value::Rows(yes), Value::Rows(no)) => {
            return Ok(Value::Rows(business_relation::AcquiredRows::select(c, yes, no)));
        }
        (Value::LocalTextMap(yes), Value::LocalTextMap(no)) => {
            return Ok(Value::LocalTextMap(yes.join(c, no)))
        }
        (Value::LocalIntArray(yes), Value::LocalIntArray(no)) => {
            return Ok(Value::LocalIntArray(
                source_arrays::LocalIntArray::select_symbolic(c, yes, no),
            ))
        }
        (yes, no)
            if matches!(yes, Value::LocalIntArray(_) | Value::Sequence { item: Ty::Integer, .. })
                && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:659:20", None, None) =>
        { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input.rs:661:9", None, None) }
        other => other,
    };
    if ty == Ty::Integer
        && (matches!(yes, Value::IntegerFloor { .. }) || matches!(no, Value::IntegerFloor { .. }))
    {
        let value = realtime_state::join_value(c.clone(), yes.scalar()?, no.scalar()?);
        return Ok(Value::IntegerFloor {
            value,
            evidence: IntegerFloor::Selected {
                condition: c,
                yes: Box::new(yes),
                no: Box::new(no),
            },
        });
    }
    let (yes, no) = (yes.scalar()?, no.scalar()?);
    if matches!(&ty, Ty::Vector(item) if matches!(**item, Ty::Integer | Ty::Decimal)) {
        if let Some(vector) = math::domains::composite::number_vector_choice(&c, &yes, &no) {
            return Ok(Value::Term(ty, vector));
        }
    }
    let value = realtime_state::join_value(c, yes, no);
    Ok(Value::Term(ty, value))
}
