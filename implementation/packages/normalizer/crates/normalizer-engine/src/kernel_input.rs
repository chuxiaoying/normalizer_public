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
    AdmittedConstant, ExactDecimalOperator, Function, Node, OrderedMapSource, Origin, Parameter,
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

fn is_kernel_input_schema(schema: &str) -> bool {
    schema == KERNEL_INPUT_SCHEMA
}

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
    Term(Ty, Expr),
    /// A host-proven lower bound, never inferred from the displayed Expr.
    IntegerFloor {
        value: Expr,
        lower: math::Integer,
        domain: Expr,
    },
    Rows(Box<business_relation::Rows>),
    LocalIntArray(source_arrays::LocalIntArray),
    LocalTextMap(source_map::LocalTextMap),
    EagerIntProjection {
        source: String,
        field: String,
    },
    Sequence {
        item: Ty,
        /// Identity of the acquired array, unchanged by lexical aliasing.
        name: String,
        null: Expr,
    },
}

impl Value {
    /// Dense values already materialized on this execution path share a
    /// length observation; a borrowed nullable source still needs its guard.
    fn materialized_array_length(&self) -> Option<Expr> {
        match self {
            Self::LocalIntArray(array) => Some(array.length_expr()),
            Self::EagerIntProjection { source, .. } => {
                Some(source_arrays::borrowed_array_length(source))
            }
            Self::Rows(rows) => Some(rows.length_expr()),
            _ => None,
        }
    }

    fn ty(&self) -> Ty {
        match self {
            Self::Term(t, _) => t.clone(),
            Self::IntegerFloor { .. } => Ty::Integer,
            Self::Rows(_) => Ty::LocalRelation,
            Self::LocalTextMap(_) => Ty::LocalTextMap,
            Self::LocalIntArray(_) | Self::EagerIntProjection { .. } => {
                Ty::Seq(Box::new(Ty::Integer))
            }
            Self::Sequence { item, .. } => Ty::Seq(Box::new(item.clone())),
        }
    }
    fn certified_integer_floor(&self, path: &Expr) -> Option<math::Integer> {
        match self {
            Self::IntegerFloor { lower, domain, .. }
                if path.as_bool() != Some(false) && b::path_implies(path, domain) =>
            {
                Some(lower.clone())
            }
            Self::Term(Ty::Integer, value) => value.as_lit()?.as_integer(),
            _ => None,
        }
    }

    fn scalar(&self) -> Result<Expr> {
        match self {
            Self::Term(_, e) | Self::IntegerFloor { value: e, .. } => Ok(e.clone()),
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
                need(
                    binding_identifier(&p.name) && names.insert(&p.name),
                    "duplicate/invalid executable parameter",
                )?;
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
        need(
            project.entries.len() == project.entry_contexts.len()
                && project
                    .entries
                    .iter()
                    .all(|name| project.entry_contexts.contains_key(name)),
            "business source contexts must cover each selected entry",
        )?;
        if !is_kernel_input_schema(&project.schema) {
            return Err(fail("unsupported schema"));
        }
        need(!project.entries.is_empty(), "no entries")?;
        // A raw DAO/framework SQL port is still an opaque execution request.
        // The normalized kernel only accepts the already-preprocessed relation
        // root and its relational operators.  Keeping this guard at admission
        // prevents SQL text, mapper names, and driver behavior from leaking
        // into the boundary ledger as if they were ordinary business calls.
        if let Some((port, endpoint)) = project.ports.iter().find_map(|(name, port)| {
            port.endpoint
                .strip_prefix("sql.")
                .map(|_| (name, &port.endpoint))
        }) {
            return Err(fail(format!(
                "SQL port `{port}` ({endpoint}) requires AI preprocessing into relation semantics; raw SQL execution is not a normalized-kernel input"
            )));
        }
        let declared = project.entries.iter().collect::<BTreeSet<_>>();
        need(
            declared.len() == project.entries.len()
                && declared
                    .iter()
                    .all(|entry| project.functions.contains_key(*entry)),
            "executable program must have one body for every declared entry",
        )?;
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
            source_relations: Default::default(),
            temporal_definitions: Vec::new(),
            source_array_writes: Default::default(),
            project: &self.project,
            executable,
            closure_captures: BTreeMap::new(),
            lexical_cells: BTreeSet::new(),
            local_object_layouts: BTreeMap::new(),
            data_record_ids: BTreeSet::new(),
            active: BTreeSet::new(),
            steps: 0,
            selected_entry,
            entry_context,
            state_roots: BTreeMap::new(),
            checked_ports,
            pending_completions: BTreeMap::new(),
            caught_exceptions: None,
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
    fn execute_entry(&self, entry: &str) -> Result<ExecutionResult> {
        let started = Instant::now();
        let executable = self.project.check_executable()?;
        let (name, function) = executable
            .functions
            .get_key_value(entry)
            .ok_or_else(|| fail("entry missing executable body"))?;
        let context = self
            .project
            .entry_contexts
            .get(entry)
            .ok_or_else(|| fail("entry missing binding context"))?;
        let signature = &function.signature;
        context.validate_ir_signature(signature)?;
        for p in &signature.parameters {
            if p.ty == Ty::UnknownInput {
                let single = signature.parameters.len() == 1;
                need(context.parameter_type(&p.name) == Some("unknown") && (context.is_open_reference(&p.name) || match function.body {
                    Node::Action {returns:Ty::Text,..} => context.return_type() == "text",
                    Node::ThrowUnknownInput {name} if single && name == &p.name => context.return_type() == "void",
                    Node::Var {name} if single && name == &p.name => signature.returns == Ty::UnknownInput,
                    _ => false,
                }), "unknown slot requires a checked native type guard or the original thrown input")?;
            }
        }
        if signature.returns == Ty::UnknownInput {
            need(
                signature.parameters.len() == 1
                    && signature.parameters[0].ty == Ty::UnknownInput
                    && matches!(function.body, Node::Var { name } if name == &signature.parameters[0].name),
                "unknown result must preserve the exact original source value",
            )?;
        }
        let checked_ports = self.project.validate_state_metadata()?;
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
        let mut args = Vec::with_capacity(signature.parameters.len());
        for p in &signature.parameters {
            let nullable = context.parameter_binding(&p.name)?.1.ends_with('?');
            let value = if p.ty == Ty::Ref {
                let (nominal, fields, nullable) = context.borrowed_object_layout(&p.name)?;
                engine.bind_executable_parameter(&p.name, nominal, fields, nullable)?
            } else if context.is_open_reference(&p.name) && p.ty == Ty::UnknownInput {
                Value::Term(
                    Ty::UnknownInput,
                    b::param(&p.name, ScalarSymbolType::OpaqueReference),
                )
            } else if nullable && p.ty == Ty::Text {
                Value::Term(Ty::Text, b::param(&p.name, ScalarSymbolType::NullableText))
            } else {
                let mut acquired = symbolic(&p.name, &p.ty, &mut engine.heap)?;
                if nullable {
                    if let Value::Sequence { null, .. } = &mut acquired {
                        *null = engine.nullable_source_array_root(&p.name)?;
                    }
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
            engine.snapshot_executable_result(&value, context.executable_return_layout()?)?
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
        if e.realtime_effects.events().is_empty() {
            terminal.normalize_pure_return_choices(&mut e.temporal_definitions);
        }
        if matches!(&signature.returns, Ty::Vector(item) if matches!(**item, Ty::Integer | Ty::Decimal))
        {
            terminal.normalize_settled_number_vector(|slot| {
                matches!(slot.as_sym_var(), Some(SymVarOrigin::External { path, primitive_type, .. })
                    if path.is_empty() && primitive_type == "integer")
                    && e.acquired_integer_receipt(slot, &b::lit_bool(true))
            });
        }
        e.emit_profile_metrics("completed");
        Ok(ExecutionResult {
            temporal_definitions: e.temporal_definitions,
            source_state_bindings: e.source_objects.state_bindings,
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
    !s.is_empty()
        && s.bytes()
            .enumerate()
            .all(|(i, c)| c == b'_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit()))
}
// Source-language lexical bindings admit '$'; wire keys and state paths use
// the narrower identifier grammar independently of local/formal names.
pub fn binding_identifier(s: &str) -> bool {
    // Closed bound references have hygienic synthetic slots which cannot
    // collide with a source declaration or a public entry binding.
    if let Some(id) = s
        .strip_prefix("<bound:")
        .or_else(|| s.strip_prefix("<pattern:"))
        .and_then(|s| s.strip_suffix('>'))
    {
        return !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
    }
    !s.is_empty()
        && s.bytes().enumerate().all(|(i, c)| {
            matches!(c, b'_' | b'$') || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit())
        })
}
fn source_state_symbol(name: &str) -> String {
    format!("$initial_state.{name}")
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
    matches!(expr.as_sym_var(), Some(SymVarOrigin::Temporal { primitive_type, .. })
        if primitive_type == b::RECORD_TEMPORAL_TAG)
}

fn record_choice_projection(expr: &Expr) -> Option<&Expr> {
    let (record, _, _) = math::domains::composite::field_projection(expr)?;
    is_record_choice(record).then_some(record)
}

fn integer_definition_id(expr: &Expr) -> Option<u64> {
    match expr.as_sym_var() {
        Some(SymVarOrigin::Temporal {
            binding_id,
            primitive_type,
        }) if primitive_type == "integer" => Some(*binding_id),
        _ => None,
    }
}

fn symbolic(name: &str, t: &Ty, heap: &mut Heap) -> Result<Value> {
    Ok(match t {
        Ty::Vector(_) | Ty::Record(_) => {
            Value::Term(t.clone(), math::domains::composite::input(name))
        }
        Ty::Seq(item) => Value::Sequence {
            item: *item.clone(),
            name: name.into(),
            null: b::lit_bool(false),
        },
        Ty::Ref => Value::Term(Ty::Ref, b::heap_ref(heap.new_path_object().id())),
        Ty::UnknownInput => Value::Term(
            t.clone(),
            b::param(name, ScalarSymbolType::UntrustedSourceValue),
        ),
        Ty::Bool => Value::Term(t.clone(), b::param(name, ScalarSymbolType::Boolean)),
        Ty::Integer => Value::Term(t.clone(), b::param(name, ScalarSymbolType::Integer)),
        Ty::Decimal => Value::Term(t.clone(), b::param(name, ScalarSymbolType::ExactDecimal)),
        Ty::CalendarDate => Value::Term(t.clone(), b::param(name, ScalarSymbolType::CalendarDate)),
        Ty::Text => Value::Term(t.clone(), b::param(name, ScalarSymbolType::Text)),
        Ty::Unit | Ty::Task(_) | Ty::OrderedTextMap | Ty::LocalTextMap | Ty::LocalRelation => {
            return Err(fail("this value type has no input symbol contract"))
        }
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

fn select(c: Expr, yes: Value, no: Value) -> Result<Value> {
    let then_ty = yes.ty();
    let else_ty = no.ty();
    let ty = selected_number_type(&then_ty, &else_ty)
        .or_else(|| (then_ty == else_ty).then_some(then_ty))
        .ok_or_else(|| fail("branch result type mismatch"))?;
    let (yes, no) = match (yes, no) {
        (Value::LocalTextMap(yes), Value::LocalTextMap(no)) => {
            return Ok(Value::LocalTextMap(yes.join(c, no)))
        }
        (Value::LocalIntArray(yes), Value::LocalIntArray(no)) => {
            return Ok(Value::LocalIntArray(source_arrays::LocalIntArray::select(
                c, yes, no,
            )))
        }
        other => other,
    };
    if matches!(ty, Ty::Integer | Ty::Decimal) {
        if let Some(extremum) = math::case_orientation::ordered_number_selection(
            &c,
            &yes.scalar()?,
            &no.scalar()?,
            &math::DefaultSortContext,
        ) {
            return Ok(Value::Term(ty, math::normalize(extremum)));
        }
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
