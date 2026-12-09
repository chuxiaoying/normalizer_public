//! Action lowering uses the SAME project loader, type environment and value
//! simulator as pure definitions. Only the effect carrier lives in the executor.
use super::*;
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
pub use normalizer_ir::carrier::{Action, DispatchGroup, HandlerArm, Port};
use normalizer_ir::{
    carrier::{AcquiredLoopBound, AcquiredLoopLimit, LocalAction},
    executable::source_identifier,
};
use realtime_state::Completion;

/// One admitted signature, used by both producers and the effect renderer.
#[derive(Clone)]
pub(super) struct CheckedPort {
    pub(super) declaration: std::sync::Arc<PortDeclaration>,
    pub(super) completion: std::sync::Arc<port_completion::PortSpec>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PortDeclaration {
    pub(super) endpoint: String,
    pub(super) effect: String,
    pub(super) parameters: Vec<Ty>,
}

struct PortRecords<'a> {
    declarations: &'a BTreeMap<String, normalizer_ir::carrier::Record>,
    resolved: BTreeMap<String, Ty>,
    resolving: BTreeSet<String>,
}

impl PortRecords<'_> {
    fn resolve(&mut self, declaration: &normalizer_ir::carrier::DeclaredPortType) -> Result<Ty> {
        use normalizer_ir::carrier::DeclaredPortType;
        let DeclaredPortType::NamedRecord {
            record,
            vector_depth,
        } = declaration
        else {
            return declaration.resolve();
        };
        if *vector_depth > 4096 {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:39:33", None, None)
        }
        Ok((0..*vector_depth).fold(self.record(record)?, |item, _| Ty::Vector(Box::new(item))))
    }

    fn record(&mut self, name: &str) -> Result<Ty> {
        if let Some(ty) = self.resolved.get(name) {
            return Ok(ty.clone());
        }
        let declaration = self
            .declarations
            .get(name)
            .ok_or_else(|| format!("unknown port record {name}"))?;
        if !self.resolving.insert(name.into()) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:51:48", None, None)
        }
        let mut fields = BTreeMap::new();
        for (field, domain) in &declaration.fields {
            let ty = self.field_type(domain)?;
            if ty == Ty::Unit {
                return Err("record field cannot have type void".into());
            }
            if !normalizer_ir::executable::valid_record_field(field, &ty) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:60:75", None, None)
            }
            fields.insert(field.clone(), ty);
        }
        let ty = Ty::Record(normalizer_ir::executable::RecordFields::required(fields));
        self.resolving.remove(name);
        self.resolved.insert(name.into(), ty.clone());
        Ok(ty)
    }

    fn field_type(&mut self, domain: &str) -> Result<Ty> {
        Ok(match domain {
            "bool" => Ty::Bool,
            "number" => Ty::Decimal,
            "text" | "text?" => Ty::Text,
            "void" => Ty::Unit,
            vector if ({ normalizer_feedback::expect_condition(vector.ends_with("[]"), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:77:23"); false }) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:77:49", None, None) }
            name => self.record(name)?,
        })
    }
}

impl Project {
    pub(super) fn record_exception<'a>(
        &self,
        class: &str,
        context: &'a business_entry::EntryContext,
    ) -> Option<&'a BTreeMap<String, String>> {
        if self.exceptions.get(class).is_some_and(|ty| ty == class) {
            context.nominal_fields(class)
        } else {
            None
        }
    }

    pub(super) fn local_exception_fields<'a>(
        &self,
        class: &str,
        context: &'a business_entry::EntryContext,
    ) -> Option<&'a BTreeMap<String, String>> {
        self.exceptions
            .get(class)
            .filter(|contract| contract.as_str() == "unit")?;
        context
            .nominal_fields(class)
            .filter(|fields| !fields.is_empty())
    }

    pub(super) fn validate_state_metadata(
        &self,
        context: &business_entry::EntryContext,
    ) -> Result<BTreeMap<String, CheckedPort>> {
        for (name, ty) in &self.heap_fields {
            let ty = parse_ir_type(ty)?;
            {
                if !(normalizer_ir::executable::valid_record_field(name, &ty)) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:96:13", "invalid heap field: expected a source identifier and a closed value type"), None, None);
                }
            };
        }
        for (name, ty) in &self.exceptions {
            match (ty.as_str(), name.as_str()) {
                ("unit" | "text", _) => {}
                _ if ({
                    normalizer_feedback::expect_condition(self.record_exception(name, context).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:113:22");
                    true
                }) => {}
                _ => normalizer_feedback::unreachable!(
                    "source exception declarations carry a class, text, or a declared record"
                ),
            }
        }
        let mut ports = BTreeMap::new();
        let mut records = PortRecords {
            declarations: &context.types,
            resolved: BTreeMap::new(),
            resolving: BTreeSet::new(),
        };
        for (name, p) in &self.ports {
            {
                if !(({
                    normalizer_feedback::expect_condition(name.split('.').all(source_identifier), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:127:17");
                    true
                }) && ({
                    normalizer_feedback::expect_condition(!p.endpoint.trim().is_empty(), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:114:231");
                    true
                })) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:117:13", "invalid port/endpoint"), None, None);
                }
            };
            if !matches!(p.effect.as_str(), "sync" | "async-barrier") {
                normalizer_feedback::unreachable!("source adapters emit supported port effects");
            }
            let validate = |ty: &Ty| -> Result<()> {
                need(ty.port_value(), "port value requires a closed immutable data type, not void or an object reference")
            };
            let invalid_type = |detail| fail(format!("external port {}: {detail}", p.endpoint));
            let returns = records.resolve(&p.returns).map_err(invalid_type)?;
            // Void is a normal completion without a value, not a value
            // type available to either parameters or composite fields.
            if returns != Ty::Unit {
                validate(&returns)?;
            }
            let mut names = BTreeSet::new();
            let mut parameters = Vec::with_capacity(p.params.len());
            for a in &p.params {
                {
                    if !(({
                        normalizer_feedback::expect_condition(source_identifier(&a.name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:147:21");
                        true
                    }) && ({
                        normalizer_feedback::expect_condition(names.insert(&a.name), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:131:223");
                        true
                    })) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:137:17", "invalid port parameter"), None, None);
                    }
                };
                let ty = records.resolve(&a.typ).map_err(invalid_type)?;
                validate(&ty)?;
                parameters.push(ty);
            }
            let mut exceptions = BTreeSet::new();
            for exception in &p.throws {
                {
                    if !((builtin_exception(exception)
                        || ({
                            normalizer_feedback::expect_condition(self.exceptions.contains_key(exception), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:157:54");
                            true
                        }))
                        && ({
                            normalizer_feedback::expect_condition(exceptions.insert(exception.clone()), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:139:28");
                            true
                        }))
                    {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:147:17", "unknown/duplicate port exception"), None, None);
                    }
                };
            }
            ports.insert(
                name.clone(),
                CheckedPort {
                    declaration: std::sync::Arc::new(PortDeclaration {
                        endpoint: p.endpoint.clone(),
                        effect: p.effect.clone(),
                        parameters,
                    }),
                    completion: std::sync::Arc::new(port_completion::PortSpec {
                        returns,
                        exceptions,
                    }),
                },
            );
        }
        Ok(ports)
    }
    pub(super) fn text_exception(&self, name: &str) -> bool {
        self.exceptions.get(name).is_some_and(|ty| ty == "text")
    }

    pub(super) fn type_only_exception(&self, name: &str) -> bool {
        self.exceptions.get(name).map_or_else(
            || builtin_exception(name),
            |ty| matches!(ty.as_str(), "unit" | "text"),
        )
    }
}
pub fn builtin_exception(name: &str) -> bool {
    // Wire names remain fully qualified.
    crate::exception_catalog::builtin_exception_name(name) == Some(name)
}
// Reads and writes share the declared state domain. Nullable text keeps
// its own symbol contract even though both carriers have Ty::Text.
pub(super) fn adapter_state_domain(domain: &str, dense_numbers: bool) -> (Ty, ScalarSymbolType) {
    match domain {
        "bool" => (Ty::Bool, ScalarSymbolType::Boolean),
        "number" if dense_numbers => (Ty::Decimal, ScalarSymbolType::ExactDecimal),
        "number" => (Ty::Integer, ScalarSymbolType::Integer),
        "text" => (Ty::Text, ScalarSymbolType::Text),
        "text?" => (Ty::Text, ScalarSymbolType::NullableText),
        _ => normalizer_feedback::unreachable!("bound scalar state has a checked domain"),
    }
}

fn split_declared_state_path<'a>(
    target: &'a [String],
    empty_path_error: &str,
    static_roots: &std::collections::BTreeSet<String>,
) -> Result<(&'a str, &'a [String])> {
    let (root, fields) = target.split_first().ok_or_else(|| fail(empty_path_error))?;
    if fields.is_empty() && static_roots.contains(root) {
        return Ok((root, fields));
    }
    {
        if !(target
            .iter()
            .all(|part| normalizer_ir::executable::source_identifier(part)))
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:198:5", "invalid state field path"), None, None);
        }
    };
    Ok((root, fields))
}

impl Engine<'_> {
    pub(super) fn fresh_binding(&mut self) -> u64 {
        let id = self.next_binding;
        self.next_binding += 1;
        id
    }
    pub(super) fn action_value(&mut self, n: &Node, env: &mut Env) -> Result<Value> {
        let value = self.node(n, env, self.action_path.clone())?;
        Ok(match value {
            // The checked source action has acquired this value on its
            // continuing path. Canonicalize it with the real completion and
            // observation evidence before it enters a local or an effect.
            Value::Term(ty, expression) => {
                Value::Term(ty, self.normalize_execution_value(expression))
            }
            value => value,
        })
    }

    fn run_detached_body<T>(&mut self, body: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let caller_completion = self.realtime_completion.clone();
        let caller_throws = self.realtime_throws.len();
        let result = body(self);
        self.realtime_completion = caller_completion;
        self.realtime_throws.truncate(caller_throws);
        result
    }

    pub(super) fn action_scope(
        &mut self,
        returns: &Ty,
        steps: &[Action],
        env: &mut Env,
        path: Expr,
    ) -> Result<Value> {
        let parent_completion = std::mem::replace(
            &mut self.realtime_completion,
            realtime_state::Completion::Continue,
        );
        let caller_action_path = std::mem::replace(&mut self.action_path, path);
        let caller_array_returns = matches!(returns, Ty::Seq(item) if ({ normalizer_feedback::expect_condition(**item == Ty::Integer, true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:247:71"); true }))
            .then(|| std::mem::take(&mut self.returned_arrays));
        let executed = self.action_steps(steps, &mut env.clone(), returns);
        self.action_path = caller_action_path;
        let array_returns =
            caller_array_returns.map(|caller| std::mem::replace(&mut self.returned_arrays, caller));
        executed?;
        let local_completion = self.realtime_completion.clone();
        let terminal = local_completion
            .terminal_alternatives()
            .ok_or_else(|| fail("action has a normal path without method return"))?;
        let returned = terminal.normal_return_value();
        // Keep this frame's exact normal and exceptional exits intact. Only
        // Invoke resumes its caller, and only on the callee's normal paths.
        self.realtime_completion = parent_completion.replace_continue(local_completion);
        match (returned, array_returns) {
            (Some(value), Some(arrays)) => self.returned_array(&value, &arrays),
            (Some(value), None) => Ok(Value::Term(returns.clone(), value)),
            // The caller has no live normal path on which to observe a value.
            (None, _) => Ok(Value::Term(returns.clone(), b::lit_null())),
        }
    }

    pub(super) fn assign_local_value(
        &mut self,
        env: &mut Env,
        name: &str,
        acquired: Value,
    ) -> Result<()> {
        let slot = env.get_mut(name).unwrap_or_else(|| {
            normalizer_feedback::unreachable!("source assignment has an initialized local slot")
        });
        (need(
            matches!(slot, Value::PendingLocal) || slot.ty() == acquired.ty(),
            "assignment value does not match the frame slot type",
        ))
        .unwrap_or_else(|_| {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/normalized_actions.rs:188:1",
                None,
                None,
            )
        });
        *slot = if self.preserve_exited_slots(&self.realtime_completion) {
            (self.choose(
                self.realtime_completion.continuing_guard(),
                acquired,
                slot.clone(),
            ))
            .unwrap_or_else(|_| {
                raise(
                    Unexpected,
                    "coverage blind spot: normalizer-engine/src/normalized_actions.rs:194:1",
                    None,
                    None,
                )
            })
        } else {
            acquired
        };
        Ok(())
    }

    pub(super) fn choose(&mut self, condition: Expr, yes: Value, no: Value) -> Result<Value> {
        if let Some(taken) = condition.as_bool() {
            return Ok(if taken {
                raise(
                    Unexpected,
                    "coverage blind spot: normalizer-engine/src/normalized_actions.rs:203:26",
                    None,
                    None,
                )
            } else {
                no
            });
        }
        if matches!(&yes, Value::PendingLocal | Value::ConditionalLocal { .. })
            || matches!(&no, Value::PendingLocal | Value::ConditionalLocal { .. })
        {
            return self.choose_local_initialization(condition, yes, no);
        }
        if let Some(ty) = selected_number_type(&yes.ty(), &no.ty()) {
            // The source already compared these two exact values in this
            // domain. Use their real bindings (including settled receipts)
            // when choosing the shared minimum/maximum representative.
            let (yes, no) = (yes.scalar()?, no.scalar()?);
            let order = self.execution_order(yes.has_heap_ref() || no.has_heap_ref());
            if let Some(extremum) =
                math::case_orientation::ordered_number_selection(&condition, &yes, &no, &order)
            {
                return Ok(Value::Term(ty, math::normalize_with(extremum, &order)));
            }
        }
        select_symbolic(condition, yes, no)
    }

    fn choose_local_initialization(
        &mut self,
        condition: Expr,
        yes: Value,
        no: Value,
    ) -> Result<Value> {
        fn parts(value: Value) -> (Expr, Option<Value>) {
            match value {
                Value::PendingLocal => (b::lit_bool(false), None),
                Value::ConditionalLocal {
                    initialized_on,
                    value,
                } => (initialized_on, Some(*value)),
                value => (b::lit_bool(true), Some(value)),
            }
        }

        let (yes_ready, yes) = parts(yes);
        let (no_ready, no) = parts(no);
        let initialized_on = self.normalize_execution_value(b::or(
            b::and(condition.clone(), yes_ready),
            b::and(b::not(condition.clone()), no_ready),
        ));
        let value = match (yes, no) {
            (Some(yes), Some(no)) => self.choose(condition, yes, no)?,
            (Some(value), None) | (None, Some(value)) => value,
            (None, None) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:351:29", None, None),
        };
        Ok(match initialized_on.as_bool() {
            Some(true) => value,
            Some(false) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:355:28", None, None),
            None => Value::ConditionalLocal { initialized_on, value: Box::new(value) },
        })
    }

    /// Snapshot the observations that disqualify an expression from a
    /// side-effect-free and total operand position.
    pub(super) fn bind_local(env: &mut Env, name: &str, value: Value) -> Result<()> {
        {
            if !(({
                normalizer_feedback::expect_condition(binding_identifier(name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:364:13");
                true
            }) && ({
                normalizer_feedback::expect_condition(!env.contains_key(name), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:339:213");
                true
            })) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:354:9", "action locals must be fresh lexical names"), None, None);
            }
        };
        env.insert(name.into(), value);
        Ok(())
    }
    pub(super) fn invocation_arguments(
        &mut self,
        port: &str,
        args: &[Node],
        env: &mut Env,
    ) -> Result<Vec<Expr>> {
        let p = self
            .checked_ports
            .get(port)
            .expect_invariant("an invocation retains its checked port contract");
        {
            if !(args.len() == p.declaration.parameters.len()) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:371:9", "invalid call site/arity"), None, None);
            }
        };
        // Evaluating an argument may update the engine's effects.
        let arg_types = p.declaration.parameters.clone();
        let mut values = Vec::new();
        for (arg, expected) in args.iter().zip(arg_types) {
            let v = self.action_value(arg, env)?;
            need(v.ty() == expected, "port argument type mismatch")?;
            values.push(v.scalar()?);
        }
        Ok(values)
    }

    fn call_closed_sync(
        &mut self,
        port: Option<&str>,
        target: &str,
        site: &str,
        args: &[Node],
        env: &mut Env,
    ) -> Result<()> {
        let mut guard = self.action_path.clone();
        let mut acquired = Vec::with_capacity(args.len());
        for arg in args {
            let Some((value, live)) = self.node_operand(arg, env, guard)? else {
                return Ok(());
            };
            acquired.push(value);
            guard = live;
        }
        // JavaScript evaluates the arguments before invoking even a bodyless method.
        let entry = self.selected_entry.id;
        let id = port.unwrap_or_else(|| crate::preprocess::out_of_source(entry, target));
        let checked = self.checked_ports.get(id).cloned().unwrap_or_else(|| {
            normalizer_feedback::unreachable!("bound synchronous call must name a checked port")
        });
        let contract = &checked.declaration;
        normalizer_feedback::expect_condition(
            identifier(site),
            true,
            "unexpected synchronous port site",
        );
        normalizer_feedback::expect_condition(
            contract.endpoint == target,
            true,
            "unobserved condition R423",
        );
        normalizer_feedback::expect_condition(
            contract.effect == "sync",
            true,
            "unobserved condition R425",
        );
        need(
            acquired.len() == contract.parameters.len(),
            "invalid call site/arity",
        )?;
        let mut values = Vec::with_capacity(acquired.len());
        for (value, expected) in acquired.into_iter().zip(&contract.parameters) {
            need(value.ty() == *expected, "port argument type mismatch")?;
            values.push(value.scalar()?);
        }
        normalizer_feedback::expect_condition(
            checked.completion.returns == Ty::Unit,
            true,
            "unobserved condition R429",
        );
        self.observe_sync_port(id, site, None, values, guard)?;
        Ok(())
    }

    fn declared_state_id(&mut self, root: &str) -> i64 {
        self.acquire_source_state_root_id(format!("$declared_state.{root}"))
    }

    fn declared_state_reference(&mut self, root: &str) -> Expr {
        b::heap_ref(self.declared_state_id(root))
    }

    fn observe_declared_state_root(&mut self, root: &str) -> u64 {
        let existing = self
            .source_objects
            .state_bindings
            .iter()
            .find_map(|(&id, name)| (name == root).then_some(id));
        if let Some(id) = existing {
            id
        } else {
            let id = self.fresh_binding();
            self.source_objects
                .state_bindings
                .insert(id, root.to_owned());
            id
        }
    }

    fn read_inline_state(&mut self, root: &str, fields: &[String], guard: &Expr) -> Result<Value> {
        let entry = self.entry_context;
        let layout = entry
            .nested_inline_state(root)
            .expect_invariant("inline state has a declared layout");
        let binding = self.observe_declared_state_root(root);
        let id = self.declared_state_id(root);
        let mut receiver =
            self.bind_inline_state_object(id, binding, layout, entry.dense_state_number(root));
        for field in fields {
            let choices = self.executable_object_accesses(receiver, guard.clone())?;
            let mut values = Vec::with_capacity(choices.len());
            for (path, object) in choices {
                let value = self.read_guarded_source_scalar(&object, field, &path)?;
                values.push((path, value));
            }
            let Some((_, mut value)) = values.pop() else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:490:58", None, None)
            };
            for (path, other) in values.into_iter().rev() {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:493:59", None, None)
            }
            receiver = value;
        }
        Ok(receiver)
    }

    pub(super) fn declared_state_presence(
        &mut self,
        target: &[String],
        guard: &Expr,
    ) -> Result<Value> {
        let (root, fields) = split_declared_state_path(
            target,
            "empty state presence path",
            &self.entry_context.static_state_roots,
        )?;
        let pred = self.optional_state_presence(root, fields)?;
        Ok(Value::Term(
            Ty::Bool,
            self.condition_under_path(pred, guard),
        ))
    }

    fn optional_state_presence(&mut self, root: &str, fields: &[String]) -> Result<Expr> {
        need(
            self.entry_context
                .optional_state_domain(root, fields)
                .is_some(),
            "state presence requires a declared optional field",
        )?;
        let (key, parents) = fields
            .split_last()
            .expect_invariant("optional field has a key");
        let binding = self.observe_declared_state_root(root);
        Ok(math::domains::composite::field_presence(
            b::sym_e_path(binding, parents.to_vec(), ScalarSymbolType::OpaqueReference),
            key,
        ))
    }

    pub(super) fn read_declared_state(&mut self, target: &[String], guard: &Expr) -> Result<Value> {
        let (root, fields) = split_declared_state_path(
            target,
            "empty state read path",
            &self.entry_context.static_state_roots,
        )?;
        let context = self.entry_context;
        if let Some(domain) = context.optional_state_domain(root, fields) {
            let present = self.optional_state_presence(root, fields)?;
            need(
                self.condition_under_path(present, guard).as_bool() == Some(true),
                "optional state key must be present before reading its value",
            )?;
            let numeric = context.dense_state_number(root);
            let (ty, scalar) = if let Some(base) = domain.strip_suffix(" | undefined") {
                let (base, _) = adapter_state_domain(base, numeric);
                (
                    Ty::Union(vec![base, Ty::Undefined]),
                    ScalarSymbolType::TypedUnion,
                )
            } else {
                adapter_state_domain(domain, numeric)
            };
            let binding = self.observe_declared_state_root(root);
            let initial = b::sym_e_path(binding, fields.to_vec(), scalar);
            let reference = self.declared_state_reference(root);
            let value = self.realtime_store.read_with_initial(
                &reference,
                &fields.join("."),
                guard,
                initial,
            );
            return Ok(Value::Term(ty, value));
        }
        if context.nested_inline_state(root).is_some() {
            let shape = context.state_shape_at(root, fields)?;
            if guard.as_bool() == Some(false) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:506:47", None, None)
            }
            return self.read_inline_state(root, fields, guard);
        }
        if let Some(domain) = fields
            .is_empty()
            .then(|| context.bound_state_root_domain(root))
            .flatten()
        {
            if domain == "number[]" {
                if guard.as_bool() == Some(false) {
                    return Ok(Value::Term(Ty::Seq(Box::new(Ty::Integer)), b::lit_null()));
                }
                self.observe_declared_state_root(root);
                let initial =
                    symbolic(&source_state_symbol(root), &Ty::Seq(Box::new(Ty::Integer)))?;
                let initial = self.borrowed_array_reference_value(&initial)?;
                let field = self.declared_state_reference(root);
                let selected = self
                    .realtime_store
                    .read_with_initial(&field, "", guard, initial);
                return self.borrowed_array_from_reference(&selected);
            }
            if let Some(layout) = context.nominal_fields(domain) {
                if guard.as_bool() == Some(false) {
                    return Ok(Value::Term(Ty::Ref, b::lit_null()));
                }
                let fields = layout.clone();
                let binding = self.observe_declared_state_root(root);
                let id = self.declared_state_id(root);
                let initial = self
                    .bind_executable_state_object(id, binding, domain, &fields)?
                    .scalar()?;
                let value =
                    self.realtime_store
                        .read_with_initial(&b::heap_ref(id), "", guard, initial);
                return Ok(Value::Term(Ty::Ref, value));
            }
        }
        let domain = context.state_field(root, fields)?;
        let (ty, scalar) = adapter_state_domain(domain, context.dense_state_number(root));
        if guard.as_bool() == Some(false) {
            return Ok(Value::Term(ty, b::lit_null()));
        }
        let binding = self.observe_declared_state_root(root);
        let initial = b::sym_e_path(binding, fields.to_vec(), scalar);
        let reference = self.declared_state_reference(root);
        let value =
            self.realtime_store
                .read_with_initial(&reference, &fields.join("."), guard, initial);
        Ok(Value::Term(ty, value))
    }

    fn replace_declared_reference(
        &mut self,
        field: &str,
        domain: &str,
        value: &Value,
        guard: Expr,
    ) -> Result<()> {
        let reference = if domain == "number[]" {
            self.borrowed_array_reference_value(value)?
        } else {
            self.borrowed_record_state_value(value, domain, &guard)?
        };
        self.observe_declared_state_root(field);
        let target = self.declared_state_reference(field);
        self.realtime_store
            .store_guarded(guard.clone(), target, String::new(), reference.clone());
        self.realtime_effects
            .write_state(guard, &[field.to_owned()], reference);
        Ok(())
    }

    /// Acquire one condition, then execute each arm only on its live domain.
    /// Each arm owns a lexical frame and abrupt completions; guarded heap
    /// writes and effects remain visible to the enclosing invocation.
    fn action_branch(
        &mut self,
        condition: &Node,
        yes: &[Action],
        no: &[Action],
        env: &mut Env,
        returns: &Ty,
        export: Option<(&str, bool)>,
    ) -> Result<()> {
        let value = self.action_value(condition, env)?;
        need(value.ty() == Ty::Bool, "action branch requires a Boolean")?;
        self.action_alternatives(value.scalar()?, env, export, |engine, taken, frame| {
            engine.action_steps(if taken { yes } else { no }, frame, returns)
        })
    }

    pub(super) fn action_alternatives(
        &mut self,
        condition: Expr,
        env: &mut Env,
        export: Option<(&str, bool)>,
        run: impl Fn(&mut Self, bool, &mut Env) -> Result<()>,
    ) -> Result<()> {
        let path = math::normalize(b::and(
            self.action_path.clone(),
            self.realtime_completion.continuing_guard(),
        ));
        if path.as_bool() == Some(false) {
            return Ok(());
        }
        let condition = self.normalize_execution_value(condition);
        let yes_path = math::normalize(b::and(path.clone(), condition.clone()));
        let no_path = math::normalize(b::and(path.clone(), b::not(condition.clone())));
        // Both proofs use the enclosing path before either source branch runs.
        let (condition, yes_path, no_path) = if no_path.as_bool() == Some(false)
            || b::total_boolean_inputs_imply(&path, &condition)
        {
            (b::lit_bool(true), path.clone(), b::lit_bool(false))
        } else if yes_path.as_bool() == Some(false)
            || b::total_boolean_inputs_imply(&path, &b::not(condition.clone()))
        {
            (b::lit_bool(false), b::lit_bool(false), path.clone())
        } else {
            (condition, yes_path, no_path)
        };
        let parent = std::mem::replace(&mut self.realtime_completion, Completion::Continue);
        if condition.as_bool().is_some() {
            self.branch_collapses += 1;
        } else {
            self.branch_splits += 1;
        }
        let mut arm = |taken: bool, guard: &Expr| -> Result<(Completion, Env)> {
            let mut frame = env.clone();
            if guard.as_bool() != Some(false) {
                self.action_path = guard.clone();
                run(self, taken, &mut frame)?;
            }
            Ok((
                std::mem::replace(&mut self.realtime_completion, Completion::Continue),
                frame,
            ))
        };
        let (taken, yes_frame) = arm(true, &yes_path)?;
        let (other, no_frame) = arm(false, &no_path)?;
        let observes_locals = |guard: &Expr, completion: &Completion| {
            (self.retain_abrupt_frame || completion.may_resume_with_locals())
                && guard.as_bool() != Some(false)
        };
        let yes_keeps_locals = observes_locals(&yes_path, &taken);
        let no_keeps_locals = observes_locals(&no_path, &other);
        // A regional exit carries its slots to the owning region even
        // though it cannot execute the next statement in this branch.
        for (name, slot) in &mut *env {
            let yes = yes_frame
                .get(name)
                .expect_invariant("a branch frame retains the shared lexical binding");
            let no = no_frame
                .get(name)
                .expect_invariant("a branch frame retains the shared lexical binding");
            let value = match (yes_keeps_locals, no_keeps_locals) {
                (true, true) if yes != no => {
                    self.choose(condition.clone(), yes.clone(), no.clone())?
                }
                (true, _) => yes.clone(),
                (_, true) => no.clone(),
                _ => continue,
            };
            *slot = if self.preserve_exited_slots(&parent) && value != *slot {
                self.choose(parent.continuing_guard(), value, slot.clone())?
            } else {
                value
            };
        }
        if let Some((name, in_yes)) = export {
            let (matched, unmatched, frame) = if in_yes {
                (&taken, &other, &yes_frame)
            } else {
                (&other, &taken, &no_frame)
            };
            let guard = if in_yes {
                condition.clone()
            } else {
                b::not(condition.clone())
            };
            let positive = |test: Expr, flow: &Completion| {
                math::normalize(b::and(b::and(path.clone(), test), flow.continuing_guard()))
                    .as_bool()
                    != Some(false)
            };
            normalizer_feedback::assert_invariant!(
                !positive(b::not(guard.clone()), unmatched),
                "pattern export is not valid on every continuing path"
            );
            if positive(guard, matched) {
                let bound = frame
                    .get(name)
                    .expect_invariant("a settled frame retains the shared lexical binding");
                normalizer_feedback::assert_invariant!(
                    env.insert(name.into(), bound.clone()).is_none(),
                    "pattern export cannot shadow an existing slot"
                );
            }
        }
        let joined = realtime_state::join_completion(condition, taken, other);
        self.action_path = path;
        self.realtime_completion = parent.replace_continue(joined);
        Ok(())
    }

    pub(super) fn action_region(
        &mut self,
        target: realtime_state::RegionExit,
        env: &mut Env,
        run: impl FnOnce(&mut Self, &mut Env) -> Result<()>,
    ) -> Result<()> {
        let path = self.action_path.clone();
        let parent = std::mem::replace(&mut self.realtime_completion, Completion::Continue);
        let mut region = env.clone();
        run(self, &mut region)?;
        let local = std::mem::replace(&mut self.realtime_completion, Completion::Continue);
        for (name, value) in region {
            let Some(slot) = env.get_mut(&name) else {
                raise(
                    Unexpected,
                    "coverage blind spot: normalizer-engine/src/normalized_actions.rs:469:17",
                    None,
                    None,
                )
            };
            *slot = if self.preserve_exited_slots(&parent) && value != *slot {
                self.choose(parent.continuing_guard(), value, slot.clone())?
            } else {
                value
            };
        }
        self.action_path = path;
        self.realtime_completion = parent.replace_continue(local.finish_region(target));
        Ok(())
    }

    /// Compute each group's direct-entry guard from one acquired selector.
    /// A falling-through group adds its live path to the next lexical group.
    /// No additional selector reads or copies of effectful group bodies occur.
    fn action_dispatch(
        &mut self,
        selector: &Node,
        groups: &[DispatchGroup],
        enum_selector: bool,
        env: &mut Env,
        returns: &Ty,
    ) -> Result<()> {
        let value = self.action_value(selector, env)?;
        let live = self.normal_path(math::normalize(b::and(
            self.action_path.clone(),
            self.realtime_completion.continuing_guard(),
        )));
        if live.as_bool() == Some(false) {
            return Ok(());
        }
        let ty = value.ty();
        {
            if !(if enum_selector {
                ty == Ty::Ref
            } else {
                matches!(ty, Ty::Integer | Ty::Text)
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:733:9", "dispatch requires an exact integer or native text selector, or a source enum"), None, None);
            }
        };
        let selector = value.scalar()?;
        if ty == Ty::Text
            && !groups
                .iter()
                .any(|group| group.text_labels.iter().any(|label| label.value.is_null()))
        {
            let nonnull = matches!(selector.as_sym_var(),
                Some(SymVarOrigin::Parameter {primitive_type,..} | SymVarOrigin::External {primitive_type,..}
                    | SymVarOrigin::Temporal {primitive_type,..}) if primitive_type=="text");
            if !nonnull {
                self.throw_source_on_path(
                    b::and(live.clone(), b::eq(selector.clone(), b::lit_null())),
                    "java.lang.NullPointerException",
                );
            }
        }
        if enum_selector
            && ({
                normalizer_feedback::expect_condition(!groups.iter().any(|group| {
            group.reference_labels.iter().any(|label| {
                match label {
                    Node::Const(_) => normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "coverage blind spot: c4771e051:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:729:55",
                        None,
                        None,
                    ),
                    _ => false,
                }
            })
        }), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:751:29");
                true
            })
        {
            let null = self.source_reference_equality(selector.clone(), b::lit_null(), false)?;
            self.throw_source_on_path(b::and(live.clone(), null), "java.lang.NullPointerException");
        }
        let mut labels = Vec::new();
        let mut fallback = false;
        let mut guards = Vec::with_capacity(groups.len());
        for group in groups {
            if group.fallback {
                {
                    normalizer_feedback::expect_condition(
                        (fallback),
                        false,
                        "unobserved condition R433",
                    );
                    normalizer_feedback::expect_condition(
                        (!group.labels.is_empty()),
                        false,
                        "unobserved condition R435",
                    );
                    normalizer_feedback::assert_invariant!(
                        group.text_labels.iter().all(|label| label.value.is_null()),
                        "only explicit null can share the switch fallback group"
                    );
                }
                fallback = true;
            }
            let mut guard = b::lit_bool(false);
            for label in group
                .labels
                .iter()
                .map(|n| b::lit_int(*n))
                .chain(group.text_labels.iter().map(|label| label.value.clone()))
            {
                need(!labels.contains(&label), "dispatch label must be unique")?;
                guard = b::or(guard, b::eq(selector.clone(), label.clone()));
                labels.push(label);
            }
            for label in &group.reference_labels {
                let label = self.action_value(label, env)?.scalar()?;
                need(!labels.contains(&label), "dispatch label must be unique")?;
                let equal =
                    self.source_reference_equality(selector.clone(), label.clone(), false)?;
                guard = b::or(guard, equal);
                labels.push(label);
            }
            guards.push(guard);
        }
        // A shared `null, default` rule accepts null and every value not
        // explicitly matched by another group. Excluding its own label
        // from the complement keeps that single runtime predicate exact.
        let default = b::not(
            groups.iter().zip(&guards)
                .filter(|(group, _)| !(group.fallback && !group.text_labels.is_empty()))
                .fold(b::lit_bool(false), |matched, (_, guard)| b::or(matched, guard.clone())),
        );
        let mut incoming = b::lit_bool(false);
        for (group, direct) in groups.iter().zip(guards) {
            let direct = if group.fallback {
                default.clone()
            } else {
                direct
            };
            let guard = self.normalize_execution_value(b::or(direct, incoming));
            // Reading a cached predicate does not reopen selector evaluation.
            let condition = Node::Const(AdmittedConstant {
                ty: Ty::Bool,
                value: guard.clone(),
            });
            self.action_branch(&condition, &group.body, &[], env, returns, None)?;
            incoming = if group.falls_through {
                guard
            } else {
                b::lit_bool(false)
            };
        }
        Ok(())
    }

    fn action_resource(
        &mut self,
        setup: &[Action],
        body: &[Action],
        present: &Node,
        release: &Node,
        ignored_primary: &BTreeSet<String>,
        env: &Env,
        returns: &Ty,
    ) -> Result<()> {
        use realtime_state::{CompletionAlternative, CompletionOutcome};
        let base = self.action_path.clone();
        let parent = std::mem::replace(&mut self.realtime_completion, Completion::Continue);
        let throws_before = self.realtime_throws.len();
        let mut local = env.clone();
        self.action_steps(setup, &mut local, returns)?;
        let acquired = self.normal_path(math::normalize(b::and(
            base.clone(),
            self.realtime_completion.continuing_guard(),
        )));
        let close_path = if acquired.as_bool() == Some(false) {
            acquired
        } else {
            let presence = self.node(present, &mut local, acquired.clone())?;
            normalizer_feedback::assert_invariant!(
                presence.ty() == Ty::Bool,
                "resource presence is Boolean"
            );
            math::normalize(b::and(acquired, presence.scalar()?))
        };
        self.action_path = base.clone();
        self.action_steps(body, &mut local, returns)?;
        let pending = std::mem::replace(&mut self.realtime_completion, Completion::Continue);
        self.realtime_throws.truncate(throws_before);
        let close = if close_path.as_bool() == Some(false) {
            Completion::Continue
        } else {
            let released = self.node(release, &mut local, close_path.clone())?;
            normalizer_feedback::assert_invariant!(
                released.ty() == Ty::Unit,
                "resource release must have a void result"
            );
            std::mem::replace(&mut self.realtime_completion, Completion::Continue)
        };
        let closed = close.alternatives();
        let mut combined = Vec::new();
        for primary in pending.alternatives() {
            let skipped =
                math::normalize(b::and(primary.guard.clone(), b::not(close_path.clone())));
            if skipped.as_bool() != Some(false) {
                combined.push(CompletionAlternative {
                    guard: skipped,
                    outcome: primary.outcome.clone(),
                });
            }
            for secondary in &closed {
                let both = math::normalize(b::and(
                    primary.guard.clone(),
                    b::and(close_path.clone(), secondary.guard.clone()),
                ));
                if both.as_bool() == Some(false) {
                    continue;
                }
                let outcome = match (&primary.outcome, &secondary.outcome) {
                    (_, CompletionOutcome::Continue) => primary.outcome.clone(),
                    (
                        CompletionOutcome::Throw { class, .. },
                        CompletionOutcome::Throw { .. } | CompletionOutcome::ThrowValue(_),
                    ) => {
                        (need(
                            ignored_primary.iter().any(|ignored| ignored == crate::exception_catalog::java_completion_class(class)),
                            "escaping resource failure requires suppressed-exception semantics",
                        )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/normalized_actions.rs:627:1", None, None));
                        primary.outcome.clone()
                    }
                    (CompletionOutcome::ThrowValue(_), _) => {
                        normalizer_feedback::unreachable!(
                            "Java resource bodies throw classed exceptions"
                        );
                    }
                    (_, CompletionOutcome::Throw { .. } | CompletionOutcome::ThrowValue(_)) => {
                        secondary.outcome.clone()
                    }
                    _ => normalizer_feedback::unreachable!(
                        "a closed resource call resumes normally or propagates its throw"
                    ),
                };
                combined.push(CompletionAlternative {
                    guard: both,
                    outcome,
                });
            }
        }
        self.realtime_throws.truncate(throws_before);
        for exit in &combined {
            if matches!(
                exit.outcome,
                CompletionOutcome::Throw { .. } | CompletionOutcome::ThrowValue(_)
            ) {
                self.realtime_throws
                    .push(math::normalize(b::and(base.clone(), exit.guard.clone())));
            }
        }
        self.action_path = base;
        self.realtime_completion = parent.replace_continue(Completion::from_alternatives(combined));
        Ok(())
    }

    pub(super) fn preserve_exited_slots(&self, completion: &Completion) -> bool {
        if self.retain_abrupt_frame {
            !matches!(completion, Completion::Continue)
        } else {
            completion.has_pending_region_exit()
        }
    }

    fn action_steps_with_live_frames(
        &mut self,
        actions: &[Action],
        frame: &mut Env,
        returns: &Ty,
    ) -> Result<()> {
        let before = std::mem::replace(&mut self.retain_abrupt_frame, true);
        let result = self.action_steps(actions, frame, returns);
        self.retain_abrupt_frame = before;
        result
    }

    // Observe only preexisting slots; declarations inside a protected block
    // remain out of scope for the handler, cleanup and subsequent code.
    fn merge_frame_slots(&mut self, outer: &mut Env, inner: &Env, guard: &Expr) -> Result<()> {
        for (name, slot) in outer {
            let value = inner
                .get(name)
                .expect_invariant("a lexical scope retains its outer binding");
            if slot != value {
                *slot = if guard.as_bool() == Some(true) {
                    value.clone()
                } else {
                    self.choose(guard.clone(), value.clone(), slot.clone())?
                };
            }
        }
        Ok(())
    }

    /// Complete the protected region only after its single shared cleanup.
    /// Cleanup has the same live input domain as the protected work, including
    /// paths with a pending return or throw. Its abrupt completion wins.
    fn action_unwind(
        &mut self,
        protected: &[Action],
        cleanup: &[Action],
        env: &mut Env,
        returns: &Ty,
    ) -> Result<()> {
        use realtime_state::CompletionOutcome;
        let base = self.action_path.clone();
        let previously_thrown = self.realtime_throws.len();
        let parent = std::mem::replace(&mut self.realtime_completion, Completion::Continue);
        let mut protected_frame = env.clone();
        self.action_steps_with_live_frames(protected, &mut protected_frame, returns)?;
        let pending = std::mem::replace(&mut self.realtime_completion, Completion::Continue);
        self.realtime_throws.truncate(previously_thrown);
        self.action_path = base.clone();
        let mut cleanup_frame = env.clone();
        self.merge_frame_slots(&mut cleanup_frame, &protected_frame, &b::lit_bool(true))?;
        self.action_steps_with_live_frames(cleanup, &mut cleanup_frame, returns)?;
        self.merge_frame_slots(env, &cleanup_frame, &parent.continuing_guard())?;
        let finished = self.realtime_completion.replace_continue(pending);
        self.realtime_throws.truncate(previously_thrown);
        for alt in finished.clone().alternatives() {
            if matches!(
                alt.outcome,
                CompletionOutcome::Throw { .. } | CompletionOutcome::ThrowValue(_)
            ) {
                let guard = math::normalize(b::and(base.clone(), alt.guard));
                if guard.as_bool() != Some(false) {
                    self.realtime_throws.push(guard);
                }
            }
        }
        self.action_path = base;
        self.realtime_completion = parent.replace_continue(finished);
        Ok(())
    }

    /// Handlers consume matching completions in declaration order. Guard
    /// sets describe actual caught paths, never stand-in default results.
    fn action_handlers<'b>(
        &mut self,
        body: &[Action],
        handlers: impl IntoIterator<Item = (&'b [String], Option<&'b str>, &'b [Action])>,
        env: &mut Env,
        returns: &Ty,
    ) -> Result<()> {
        use realtime_state::CompletionOutcome;
        let path = self.action_path.clone();
        let before = self.realtime_throws.len();
        let start_effects = self.realtime_effects.events().len();
        let parent = std::mem::replace(&mut self.realtime_completion, Completion::Continue);
        let mut protected_frame = env.clone();
        self.action_steps_with_live_frames(body, &mut protected_frame, returns)?;
        let mut finished_frame = env.clone();
        self.merge_frame_slots(&mut finished_frame, &protected_frame, &b::lit_bool(true))?;
        let mut pending = self.realtime_completion.clone().alternatives();
        let mut exits = Vec::new();
        for (classes, binding, handler) in handlers {
            let mut unique = BTreeSet::new();
            for class in classes {
                need(unique.insert(class), "duplicate caught exception class")?;
                normalizer_feedback::assert_invariant!(
                    self.project.type_only_exception(class),
                    "catch without payload binding requires declared exception identities"
                );
            }
            let (caught, rest): (Vec<_>, Vec<_>) = pending.into_iter().partition(|alt| {
                matches!(&alt.outcome, CompletionOutcome::Throw {class,..}
                    if classes.iter().any(|caught| caught == crate::exception_catalog::java_completion_class(class)))
            });
            pending = rest;
            if caught.is_empty() {
                continue;
            }
            let guard = math::normalize(caught.iter().fold(b::lit_bool(false), |guard, alt| {
                b::or(guard, alt.guard.clone())
            }));
            self.realtime_throws.truncate(before);
            self.realtime_completion = Completion::Continue;
            self.action_path = math::normalize(b::and(path.clone(), guard.clone()));
            let mut handler_frame = env.clone();
            self.merge_frame_slots(&mut handler_frame, &protected_frame, &b::lit_bool(true))?;
            if let Some(name) = binding {
                let mut references = caught.iter().map(|alt| match &alt.outcome {
                    CompletionOutcome::Throw { object: Some(object), .. } => {
                        Ok::<_, String>((alt.guard.clone(), object.clone()))
                    }
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1064:26", None, None),
                }).collect::<std::result::Result<Vec<_>, _>>()?;
                let (_, fallback) = references
                    .pop()
                    .expect_invariant("an executed catch has a matching completion");
                let reference = self.normalize_execution_value(b::case_when(references, fallback));
                Self::bind_local(&mut handler_frame, name, Value::Term(Ty::Ref, reference))?;
            }
            self.caught_exceptions.push(caught);
            let executed = self.action_steps_with_live_frames(handler, &mut handler_frame, returns);
            self.caught_exceptions.pop();
            executed?;
            self.merge_frame_slots(&mut finished_frame, &handler_frame, &guard)?;
            for mut alt in self.realtime_completion.clone().alternatives() {
                alt.guard = math::normalize(b::and(guard.clone(), alt.guard));
                exits.push(alt);
            }
        }
        exits.splice(0..0, pending);
        self.realtime_throws.truncate(before);
        for alt in &exits {
            if matches!(
                alt.outcome,
                CompletionOutcome::Throw { .. } | CompletionOutcome::ThrowValue(_)
            ) {
                let escaped = math::normalize(b::and(path.clone(), alt.guard.clone()));
                if escaped.as_bool() != Some(false) {
                    self.realtime_throws.push(escaped);
                }
            }
        }
        self.merge_frame_slots(env, &finished_frame, &parent.continuing_guard())?;
        self.action_path = path;
        self.realtime_completion = parent.replace_continue_with_alternatives(exits);
        self.realtime_effects.merge_writes_since(start_effects);
        Ok(())
    }

    /// Structural proof over a small typed IR subset. The two bits say
    /// whether a path can fall through this block and whether any path
    /// breaks this loop. Method exits have neither bit; a continue or any
    /// other unanalyzed transfer cannot certify a single evaluation.
    fn pre_test_paths(body: &[Action]) -> Option<(bool, bool)> {
        use realtime_state::RegionExit;
        let mut breaks = false;
        for step in body {
            let (falls, step_breaks) = match step {
                Action::Return { .. } | Action::Throw { .. } | Action::ThrowValue { .. } => {
                    (false, false)
                }
                Action::LeaveRegion {
                    target: RegionExit::LoopBreak,
                } => (false, true),
                // Stores can complete or throw, but never transfer back
                // to the test. Their actual guards and effects stay in the
                // ordinary action executor.
                Action::Let { .. }
                | Action::DeclareLocal { .. }
                | Action::AssignLocal { .. }
                | Action::StoreArray { .. }
                | Action::StoreObjectField { .. }
                | Action::WriteState { .. } => (true, false),
                Action::Scope { body } => Self::pre_test_paths(body)?,
                Action::Branch { yes, no, .. } => {
                    let (y_falls, y_breaks) = Self::pre_test_paths(yes)?;
                    let (n_falls, n_breaks) = Self::pre_test_paths(no)?;
                    (y_falls || n_falls, y_breaks || n_breaks)
                }
                _ => return None,
            };
            breaks |= step_breaks;
            if !falls {
                return Some((false, breaks));
            }
        }
        Some((true, breaks))
    }

    fn acquired_loop_limit(
        &self,
        value: Expr,
        step: i64,
        end: i64,
        inclusive: bool,
        limits: (i64, i64),
    ) -> Result<usize> {
        let (min, max) = (i128::from(limits.0), i128::from(limits.1));
        let start = value.as_lit().and_then(|literal| literal.as_integer())
            .and_then(|integer| i128::try_from(integer).ok())
            .filter(|start| (min..=max).contains(start))
            .ok_or_else::<String, _>(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1153:28", None, None))?;
        let step = i128::from(step);
        let count =
            normalizer_ir::carrier::integer_trip_count(start, i128::from(end), step, inclusive);
        if !(min..=max).contains(&(start + count * step)) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1162:59", None, None)
        }
        Ok(usize::try_from(count).unwrap_or(usize::MAX))
    }

    fn acquired_local_loop_limit(
        &mut self,
        value: Expr,
        path: Expr,
        start: i64,
        step: i64,
        inclusive: bool,
        limits: (i64, i64),
    ) -> Result<usize> {
        let mut remaining = vec![(value, path)];
        let mut limit = 0;
        while let Some((value, active)) = remaining.pop() {
            self.budget();
            if active.as_bool() == Some(false) {
                // An already acquired choice can include values selected
                // only on paths that exited before reaching this loop.
                continue;
            }
            if let Some(end) = value
                .as_lit()
                .and_then(|number| number.as_integer())
                .and_then(|integer| i64::try_from(integer).ok())
            {
                limit = limit.max((self.acquired_loop_limit(
                    b::lit_int(start), step, end, inclusive, limits,
                )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1132:35", None, None)));
                continue;
            }
            let (arms, fallback) = value.as_total_case_when().ok_or_else(|| {
                crate::preprocess::required(
                    "NORM-LOOP",
                    self.selected_entry.id,
                    "the acquired induction bound has no finite set of native integer values",
                    "保留原循环及上界，补齐实际取值范围证明。",
                )
            })?;
            let mut later = active;
            for (test, value) in arms {
                let test = self.condition_under_path(test.clone(), &later);
                let (selected, rest) = b::first_match_domains(later, &test);
                remaining.push((value.clone(), selected));
                later = rest;
            }
            remaining.push((fallback.clone(), later));
        }
        Ok(limit)
    }

    fn execute_integer_sum_loop(
        &self,
        frame: &Env,
        env: &mut Env,
        counter: &str,
        upper: &str,
        accumulator: &str,
    ) -> Result<()> {
        let read = |name| {
            frame
                .get(name)
                .expect_invariant("interval induction binds its operands")
                .scalar()
        };
        let lower = read(counter)?;
        let upper = read(upper)?;
        let initial = read(accumulator)?;
        let exact_int = |value: &Expr| {
            value
                .as_lit()
                .and_then(|literal| literal.as_integer())
                .and_then(|integer| i32::try_from(integer).ok())
        };
        let start =
            i64::from(exact_int(&lower).expect_invariant("interval setup is a native int literal"));
        let end = if upper.as_lit().is_some() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1225:47", None, None)
        } else {
            i64::from(i32::MAX)
        };
        // The negative prefix is the smallest change and the positive
        // segment limits any growth. Both sums fit in long for int inputs.
        let sum_between = |first: i64, end: i64| (end - first).max(0) * (first + end - 1) / 2;
        let minimum = sum_between(start, end.min(0));
        let maximum = sum_between(start.max(0), end);
        let safe = b::and(
            b::ge(initial.clone(), b::lit_int(i64::MIN - minimum)),
            b::le(initial.clone(), b::lit_int(i64::MAX - maximum)),
        );
        if self.condition_under_path(safe, &self.action_path).as_bool() != Some(true) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1245:87", None, None)
        }
        let sum = math::domains::relation::positional::interval_sum(lower, upper);
        env.insert(
            accumulator.into(),
            Value::Term(Ty::Integer, math::normalize(b::add(initial, sum))),
        );
        Ok(())
    }

    fn execute_last_while_iteration(
        &mut self,
        condition: &Node,
        body: &[Action],
        env: &mut Env,
        returns: &Ty,
        counter: &str,
        upper: &str,
    ) -> Result<()> {
        let test = self.action_value(condition, env)?;
        need(test.ty() == Ty::Bool, "loop guard needs a Boolean")?;
        self.action_alternatives(test.scalar()?, env, None, |engine, taken, frame| {
            if taken {
                let read = |name| frame.get(name).expect_invariant("loop binding is initialized").scalar();
                let start = read(counter)?;
                let end = read(upper)?;
                if [&start, &end].iter().any(|value| value.as_lit().is_some_and(|literal| {
                    !literal.as_integer().is_some_and(|integer| i32::try_from(integer).is_ok())
                })) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1270:21", None, None) }
                let previous = math::normalize(b::sub(end, b::lit_int(1)));
                frame.insert(counter.into(), Value::Term(Ty::Integer, previous));
                // This body's inputs are independent of all preceding trips.
                // Its final statement performs the actual counter increment.
                engine.action_steps(body, frame, returns)?;
            }
            Ok(())
        })
    }

    /// A static bound certifies analysis cost, not a substitute for the
    /// original loop test. The final false test and each actual increment
    /// are still evaluated in the frame before the following statement.
    fn action_loop(
        &mut self,
        max_iterations: usize,
        acquired_bound: Option<&AcquiredLoopBound>,
        setup: &[Action],
        condition: &Node,
        update: &[Action],
        body: &[Action],
        env: &mut Env,
        returns: &Ty,
    ) -> Result<()> {
        if let Some(AcquiredLoopBound {
            step,
            limit:
                AcquiredLoopLimit::LocalEnd {
                    start,
                    end,
                    inclusive,
                    limits,
                },
            ..
        }) = acquired_bound
        {
            let live = self.node_live_path(self.action_path.clone());
            if live.as_bool() == Some(false) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1307:46", None, None)
            }
            let upper = env
                .get(end)
                .expect_invariant("the acquired end is an initialized local")
                .scalar()?;
            let limit =
                self.acquired_local_loop_limit(upper, live, *start, *step, *inclusive, *limits)?;
            return self.action_induction_loop(
                limit, limit, None, setup, condition, update, body, env, returns,
            );
        }
        if {
            let condition = max_iterations == 0 && setup.is_empty() && acquired_bound.is_none();
            if condition {
                normalizer_feedback::expect_condition(
                    (update.is_empty()),
                    true,
                    "unobserved condition R439",
                );
            }
            condition
        } {
            if let Some((false, breaks)) = Self::pre_test_paths(body) {
                // Acquire the source condition once. Only a bound break
                // is consumed here; returns and throws keep their owner.
                if breaks {
                    return self.action_region(
                        realtime_state::RegionExit::LoopBreak,
                        env,
                        |e, local| e.action_branch(condition, body, &[], local, returns, None),
                    );
                }
                return self.action_branch(condition, body, &[], env, returns, None);
            }
        }
        let entry = self.action_path.clone();
        let mut frame = env.clone();
        self.action_steps(setup, &mut frame, returns)?;
        let max_iterations = match acquired_bound {
            Some(bound) if ({ normalizer_feedback::expect_condition(self.node_live_path(entry.clone()).as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1344:28"); true }) => {
                match &bound.limit {
                    AcquiredLoopLimit::FixedEnd { end, inclusive, limits } => {
                        let value = frame.get(&bound.counter)
                            .expect_invariant("induction setup establishes its counter").scalar()?;
                        self.acquired_loop_limit(value, bound.step, *end, *inclusive, *limits)?
                    }
                    AcquiredLoopLimit::FixedFieldEnd { field, end, inclusive, limits } => {
                        let field = Node::ObjectField {
                            object: Box::new(Node::Var { name: bound.counter.clone() }),
                            field: field.clone(),
                            returns: Ty::Integer,
                        };
                        let Some((start, _)) = self.node_operand(&field, &mut frame, entry.clone())? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1357:107", None, None) };
                        let start = start.scalar()?;
                        if start.as_lit().is_some() {
                            self.acquired_loop_limit(start, bound.step, *end, *inclusive, *limits)?
                        } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1364:32", None, None) }
                    }
                    AcquiredLoopLimit::IntegerSum { upper, accumulator } => {
                        self.execute_integer_sum_loop(&frame, env, &bound.counter, upper, accumulator)?;
                        self.action_path = entry;
                        return Ok(());
                    }
                    AcquiredLoopLimit::LastIteration { upper } => {
                        self.execute_last_while_iteration(condition, body, env, returns, &bound.counter, upper)?;
                        self.action_path = entry;
                        return Ok(());
                    }
                    AcquiredLoopLimit::LocalEnd { .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1379:59", None, None) }
                }
            }
            _ => max_iterations,
        };
        for iteration in 0..=max_iterations {
            self.budget();
            self.action_path = math::normalize(b::and(
                entry.clone(),
                self.realtime_completion.continuing_guard(),
            ));
            if self.action_path.as_bool() == Some(false) {
                break;
            }
            let Some((test, live)) =
                self.node_operand(condition, &mut frame, self.action_path.clone())?
            else {
                // The original pre-test itself completed abruptly.
                break;
            };
            need(test.ty() == Ty::Bool, "loop guard needs a Boolean")?;
            let predicate = self.condition_under_path(test.scalar()?, &live);
            if predicate.as_bool() == Some(false) {
                break;
            }
            if predicate.as_bool() != Some(true) || iteration == max_iterations {
                if {
                    normalizer_feedback::expect_condition(max_iterations == 0, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1407:20");
                    true
                } {
                    return Err(crate::preprocess::required(
                        "NORM-LOOP",
                        self.selected_entry.id,
                        "the native pre-test may enter the loop without a proved finite bound",
                        "保留循环并补齐有限边界或等价语义，不得截断。",
                    )
                    .into());
                }
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Capacity,
                    format_args!(
                        "fixed loop proof did not discharge at {}",
                        self.selected_entry.id
                    ),
                    Some(self.selected_entry.id),
                    None,
                );
            }
            let mut local = frame.clone();
            self.action_steps(body, &mut local, returns)?;
            for (name, binding) in &mut frame {
                *binding = local
                    .get(name)
                    .expect_invariant("a loop frame retains its outer binding")
                    .clone();
            }
            self.action_steps(update, &mut frame, returns)?;
        }
        for (name, binding) in env {
            *binding = frame
                .get(name)
                .expect_invariant("a loop frame retains its outer binding")
                .clone();
        }
        self.action_path = entry;
        Ok(())
    }

    /// An admitted scalar induction is only a candidate: its condition, body
    /// and completion proof run here. A failed test or break parks
    /// a completed frame; only the continuing frame reaches the update.
    fn action_induction_loop(
        &mut self,
        max_iterations: usize,
        max_updates: usize,
        inactive_tail: Option<&Node>,
        setup: &[Action],
        condition: &Node,
        update: &[Action],
        body: &[Action],
        env: &mut Env,
        returns: &Ty,
    ) -> Result<()> {
        use realtime_state::{CompletionAlternative, CompletionOutcome, RegionExit};
        let entry = self.action_path.clone();
        let parent = std::mem::replace(&mut self.realtime_completion, Completion::Continue);
        let mut frame = env.clone();
        self.action_steps(setup, &mut frame, returns)?;
        let mut exits = Vec::new();
        let mut live = entry.clone();
        for n in 0..=max_iterations {
            self.budget();
            // Dispatch enters with a live path; a false induction condition
            // exits below before the loop can reach another iteration.
            self.action_path = live.clone();
            let test = self.node_operand(condition, &mut frame, live.clone())?;
            // The test itself may call a port and complete abruptly. Park
            // those completions before executing the body on its normal path.
            // Reset the relative completion, not the recorded observations.
            for mut alternative in
                std::mem::replace(&mut self.realtime_completion, Completion::Continue)
                    .alternatives()
            {
                if !matches!(alternative.outcome, CompletionOutcome::Continue) {
                    alternative.guard =
                        self.normalize_execution_value(b::and(live.clone(), alternative.guard));
                    if alternative.guard.as_bool() != Some(false) {
                        exits.push((alternative, frame.clone()));
                    }
                }
            }
            let Some((test, active)) = test else {
                break;
            };
            normalizer_feedback::assert_invariant!(
                test.ty() == Ty::Bool,
                "certified induction needs a Boolean condition"
            );
            let predicate = self.condition_under_path(test.scalar()?, &active);
            let finished = math::normalize(b::and(active.clone(), b::not(predicate.clone())));
            if finished.as_bool() != Some(false) {
                exits.push((
                    CompletionAlternative {
                        guard: finished,
                        outcome: CompletionOutcome::Continue,
                    },
                    frame.clone(),
                ));
            }
            live = math::normalize(b::and(active, predicate));
            if live.as_bool() == Some(false) {
                break;
            }
            if n == max_iterations {
                if let Some(tail) = inactive_tail {
                    let guard = self.node(tail, &mut frame, live.clone())?.scalar()?;
                    if {
                        normalizer_feedback::expect_condition(self.condition_under_path(guard, &live).as_bool() == Some(true), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1498:24");
                        true
                    } {
                        exits.push((
                            CompletionAlternative {
                                guard: live,
                                outcome: CompletionOutcome::Continue,
                            },
                            frame,
                        ));
                        break;
                    }
                }
                return Err(crate::preprocess::required(
                    "NORM-LOOP",
                    self.selected_entry.id,
                    "a live induction path has no proved termination within the supported finite prefix",
                    "保留原循环及效果，补齐可验证的有限边界或等价语义；不得截断。",
                ).into());
            }
            self.action_path = live.clone();
            let mut iteration = frame.clone();
            self.action_steps(body, &mut iteration, returns)?;
            for (name, slot) in &mut frame {
                *slot = iteration
                    .get(name)
                    .expect_invariant("an induction frame retains its outer binding")
                    .clone();
            }
            let outcomes = std::mem::replace(&mut self.realtime_completion, Completion::Continue)
                .alternatives();
            let mut continuing = b::lit_bool(false);
            for mut alternative in outcomes {
                alternative.guard =
                    self.normalize_execution_value(b::and(live.clone(), alternative.guard));
                if alternative.guard.as_bool() == Some(false) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1527:63", None, None)
                }
                match alternative.outcome {
                    CompletionOutcome::Continue
                    | CompletionOutcome::RegionExit(RegionExit::LoopNext) => {
                        continuing = b::or(continuing, alternative.guard);
                    }
                    CompletionOutcome::RegionExit(RegionExit::LoopBreak) => {
                        alternative.outcome = CompletionOutcome::Continue;
                        exits.push((alternative, frame.clone()));
                    }
                    // Returns and exceptions leave the loop in their original
                    // completion channel. The caller's cleanup or catch owns them.
                    _ => exits.push((alternative, frame.clone())),
                }
            }
            live = self.normalize_execution_value(continuing);
            if live.as_bool() == Some(false) {
                break;
            }
            if n >= max_updates {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1548:33", None, None)
            }
            self.action_path = live.clone();
            self.action_steps(update, &mut frame, returns)?;
        }

        let frames = exits.iter().filter(|(alternative, _)| {
            self.retain_abrupt_frame || matches!(alternative.outcome, CompletionOutcome::Continue)
        }).map(|(alternative, frame)| {
            let mut guard = alternative.guard.clone();
            if entry.as_bool().is_none() && ({ normalizer_feedback::expect_condition(!Expr::any_may_observe_sql_unknown([&entry, &guard]), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1564:45"); true }) {
                // These slots are read inside the loop's entry domain. Keep
                // the full guards above for completion, including escapes.
                let mut tests = Vec::new();
                guard.for_each_conjunct(|test| {
                    if !b::path_implies(&entry, test) {
                        tests.push(test.clone());
                    }
                });
                guard = self.normalize_execution_value(tests.into_iter().fold(b::lit_bool(true), b::and));
            }
            (guard, frame)
        }).collect::<Vec<_>>();
        for (name, slot) in env {
            let mut alternatives = frames
                .iter()
                .map(|(guard, frame)| (guard.clone(), frame[name].clone()))
                .collect::<Vec<_>>();
            let Some((_, mut acquired)) = alternatives.pop() else {
                // No normal completion needs to read the caller's local.
                continue;
            };
            for (guard, value) in alternatives.into_iter().rev() {
                if acquired != value {
                    acquired = if guard.as_bool() == Some(true) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1584:65", None, None)
                    } else {
                        self.choose(guard, value, acquired)?
                    };
                }
            }
            if acquired != *slot {
                *slot = if self.preserve_exited_slots(&parent) {
                    self.choose(parent.continuing_guard(), acquired, slot.clone())?
                } else {
                    acquired
                };
            }
        }
        self.action_path = entry.clone();
        self.realtime_completion = if exits
            .iter()
            .all(|(alternative, _)| matches!(alternative.outcome, CompletionOutcome::Continue))
        {
            parent
        } else {
            parent.replace_continue_with_alternatives(
                exits
                    .into_iter()
                    .map(|(alternative, _)| alternative)
                    .collect(),
            )
        };
        Ok(())
    }

    fn action_unit_decimal_while(
        &mut self,
        binding: &str,
        operator: normalizer_ir::carrier::ExactDecimalOperator,
        limit: &normalizer_ir::carrier::AdmittedConstant,
        env: &mut Env,
    ) -> Result<()> {
        use math::domains::decimal::{binary, Operator};
        let initial = &env[binding];
        {
            if !(({
                normalizer_feedback::expect_condition(initial.ty() == Ty::Decimal, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1621:13");
                true
            }) && matches!(limit.ty, Ty::Integer | Ty::Decimal))
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1538:9", "numeric while needs a number slot and an exact numeric limit"), None, None);
            }
        };
        let initial = initial.scalar()?;
        let operator = operator.math();
        let increasing = match operator {
            Operator::Lt | Operator::Le => true,
            Operator::Gt | Operator::Ge => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1628:44", None, None),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1629:18", None, None),
        };
        let shift = |count| {
            let count = math::Integer::from(count);
            b::lit_integer(if increasing {
                count
            } else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1633:57", None, None)
            })
        };
        // Translating the fixed limit by the completed unit steps is
        // exact. Each test still uses the acquired initial value.
        let test = |count| {
            let threshold = binary(Operator::Sub, limit.value.clone(), shift(count));
            binary(operator, initial.clone(), threshold)
        };
        let path = self.action_path.clone();
        let mut bound = 0_usize;
        while self.condition_under_path(test(bound), &path).as_bool() != Some(false) {
            self.budget();
            let candidate = if bound == 0 {
                Some(1)
            } else {
                bound.checked_mul(2)
            };
            bound = candidate.ok_or_else::<String, _>(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1646:45", None, None) })?;
        }
        let mut remaining = path.clone();
        let mut exits = Vec::new();
        for count in 0..=bound {
            self.budget();
            let value = || binary(Operator::Add, initial.clone(), shift(count));
            // The proof at the upper bound covers every path that has
            // not already exited. Earlier exits keep first-match order.
            let predicate = if count == bound {
                b::lit_bool(false)
            } else {
                self.condition_under_path(test(count), &remaining)
            };
            let (next, finished) = b::first_match_domains(remaining, &predicate);
            if next.as_bool() == Some(false) {
                let result = self.normalize_execution_value(b::case_when(exits, value()));
                return self.assign_local_value(env, binding, Value::Term(Ty::Decimal, result));
            }
            if finished.as_bool() != Some(false) {
                exits.push((b::not(predicate), value()));
            }
            remaining = next;
        }
        normalizer_feedback::unreachable!("proved numeric while has a normal exit")
    }

    pub(super) fn action_steps(
        &mut self,
        steps: &[Action],
        env: &mut Env,
        returns: &Ty,
    ) -> Result<()> {
        let entry_path = self.action_path.clone();
        for action in steps {
            self.action_path = math::normalize(b::and(
                entry_path.clone(),
                self.realtime_completion.continuing_guard(),
            ));
            if self.action_path.as_bool() == Some(false) {
                break;
            }
            self.budget();
            match action {
                Action::LocalIr {
                    operation: LocalAction::Relation(query),
                } => {
                    self.execute_query(query, env, &self.action_path.clone())?;
                }
                Action::ChooseIntegerMember {
                    binding,
                    members,
                    empty,
                } => {
                    self.choose_integer_member(
                        binding,
                        members,
                        empty,
                        env,
                        self.action_path.clone(),
                    )?;
                }
                Action::ChooseRecordMember {
                    binding,
                    members,
                    empty,
                    nominal,
                    layout,
                } => {
                    self.choose_checked_record_member(
                        binding,
                        members,
                        empty,
                        nominal,
                        layout,
                        env,
                        self.action_path.clone(),
                    )?;
                }
                Action::WriteSql { statement } => {
                    self.execute_sql_write(statement, env, self.action_path.clone())?;
                }
                Action::CheckedRelation {
                    query,
                    layout,
                    source_layout,
                    first_destination,
                } => {
                    self.execute_bound_query(
                        query,
                        layout.as_deref(),
                        source_layout.as_deref(),
                        *first_destination,
                        env,
                        &self.action_path.clone(),
                    )?;
                }
                Action::ProjectEagerIntegerField {
                    binding,
                    source,
                    link,
                    leaf,
                    optional,
                } => {
                    let Some(Value::Sequence {
                        item: Ty::Ref,
                        name,
                        null,
                        ..
                    }) = env.get(source)
                    else {
                        normalizer_feedback::unreachable!(
                            "eager projection has a bound record array"
                        );
                    };
                    let path =
                        self.source_nonnull_array_path(self.action_path.clone(), null.clone());
                    if {
                        normalizer_feedback::expect_condition(path.as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1769:24");
                        true
                    } {
                        let value = self.eager_integer_field(name, link, leaf, *optional, path);
                        if env.contains_key(binding) {
                            self.assign_local_value(env, binding, value)?;
                        } else {
                            Self::bind_local(env, binding, value)?;
                        }
                    }
                }
                Action::ProjectedUnionCount {
                    binding,
                    first,
                    remaining,
                } => {
                    let count = self.projected_union_count(
                        first,
                        remaining,
                        env,
                        &self.action_path.clone(),
                    )?;
                    env.insert(binding.clone(), count);
                }
                Action::LocalIr {
                    operation:
                        LocalAction::ProjectedUnionCount {
                            binding,
                            first,
                            remaining,
                        },
                } => {
                    let count = (self.projected_union_count(
                        first, remaining, env, &self.action_path.clone(),
                    )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1680:33", None, None));
                    let count = Value::Term(Ty::Decimal, count.scalar()?);
                    if env.contains_key(binding) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1799:50", None, None)
                    } else {
                        env.insert(binding.clone(), count);
                    }
                }
                Action::LocalDecimal { operation }
                | Action::LocalIr {
                    operation: LocalAction::Decimal(operation),
                } => {
                    self.execute_exact_decimal(operation, env)?;
                }
                Action::LocalRange { range, .. } => {
                    self.source_integer_range(range, env, &self.action_path.clone())?;
                }
                Action::LocalIr {
                    operation: LocalAction::NumericRange { range, slots },
                } => {
                    self.assign_numeric_range(range, slots, env, &self.action_path.clone())?;
                }
                Action::InitializeStaticField {
                    owner,
                    field,
                    value,
                } => {
                    if let Some((value, guard)) =
                        self.node_operand(value, env, self.action_path.clone())?
                    {
                        need(
                            value.ty() == Ty::Integer,
                            "initializer write requires a checked integer",
                        )?;
                        let key = (owner.clone(), field.clone());
                        let prior = self
                            .initializing_static_integers
                            .get(&key)
                            .cloned()
                            .unwrap_or_else(|| b::lit_int(0));
                        let value =
                            math::normalize(b::case_when(vec![(guard, value.scalar()?)], prior));
                        self.initializing_static_integers.insert(key, value);
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB normalized_actions:2040:28:2040:48:F",
                            None,
                            None,
                        )
                    }
                }
                Action::WriteState { target, value } => {
                    let (root, fields) = split_declared_state_path(
                        target,
                        "empty state write path",
                        &self.entry_context.static_state_roots,
                    )?;
                    let context = self.entry_context;
                    if let Some(domain) = fields
                        .is_empty()
                        .then(|| context.reference_state_root_domain(root))
                        .flatten()
                    {
                        if let Some((value, guard)) =
                            self.node_operand(value, env, self.action_path.clone())?
                        {
                            self.replace_declared_reference(root, domain, &value, guard)?;
                        } else {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1780:25", None, None)
                        }
                        continue;
                    }
                    let malformed = |detail: String| -> String {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1785:37", None, None)
                    };
                    let receiver = if context.nested_inline_state(root).is_some() {
                        let (field, parents) = fields
                            .split_last()
                            .ok_or_else(|| malformed("expected a declared state field".into()))?;
                        let shape = context.state_shape_at(root, fields).map_err(malformed)?;
                        let object =
                            self.read_inline_state(root, parents, &self.action_path.clone())?;
                        Some((field, shape, object))
                    } else {
                        None
                    };
                    let expected = if context.nominal_state_root(root, fields) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1909:80", None, None)
                    } else {
                        let domain = match &receiver {
                            Some((_, shape, _)) => *shape,
                            None => Some(context.state_field(root, fields).map_err(malformed)?),
                        };
                        domain.map_or(Ty::Ref, |domain| {
                            adapter_state_domain(domain, context.dense_state_number(root)).0
                        })
                    };
                    let value = self.action_value(value, env)?;
                    need(
                        value.ty() == expected
                            || (expected == Ty::Decimal && value.ty() == Ty::Integer),
                        "incompatible state write value",
                    )?;
                    let value = value.scalar()?;
                    let guard = self.normalize_execution_value(b::and(
                        self.action_path.clone(),
                        self.realtime_completion.continuing_guard(),
                    ));
                    if guard.as_bool() != Some(false) {
                        if expected == Ty::Ref {
                            self.observe_stored_reference(&value)?;
                        }
                        if let Some((field, _, object)) = receiver {
                            for (path, reference) in
                                self.executable_object_accesses(object, guard.clone())?
                            {
                                self.realtime_store.store_guarded(
                                    path,
                                    reference,
                                    field.clone(),
                                    value.clone(),
                                );
                            }
                        } else {
                            self.observe_declared_state_root(root);
                            let reference = self.declared_state_reference(root);
                            self.realtime_store.store_guarded(
                                guard.clone(),
                                reference,
                                fields.join("."),
                                value.clone(),
                            );
                        }
                        self.realtime_effects.write_state(guard, target, value);
                    }
                }
                Action::StoreArray {
                    array,
                    index,
                    value,
                    out_of_bounds,
                } => {
                    normalizer_feedback::assert_invariant!(
                        self.project.type_only_exception(out_of_bounds),
                        "array bounds failure must be declared"
                    );
                    let Some((array, path)) =
                        self.node_operand(array, env, self.action_path.clone())?
                    else {
                        continue;
                    };
                    let Some((index, path)) = self.node_operand(index, env, path)? else {
                        continue;
                    };
                    // The RHS is acquired before checking this already-acquired index.
                    let Some((value, path)) = self.node_operand(value, env, path)? else {
                        continue;
                    };
                    self.store_array(array, index, value, path, out_of_bounds)?;
                }
                Action::StoreObjectField {
                    object,
                    field,
                    value,
                } => {
                    let Some((object, path)) =
                        self.node_operand(object, env, self.action_path.clone())?
                    else {
                        continue;
                    };
                    let Some((value, path)) = self.node_operand(value, env, path)? else {
                        continue;
                    };
                    // The simple assignment performs its null check only
                    // after acquiring the RHS, never after an already
                    // abrupt receiver or value.
                    let runtime_type = value.ty();
                    for (guard, reference) in self.executable_object_accesses(object, path)? {
                        let id = reference.as_heap_ref().unwrap_invariant();
                        {
                            if !(self.source_objects.allows_scalar_write(id)) {
                                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1878:25", "writing an assembled dependency during the entry requires a state contract"), None, None);
                            }
                        };
                        {
                            if !(!self.source_objects.parameter_record_was_written(id, &guard)) {
                                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1882:25", "mutating a record already written to a parameter needs an alias observation contract"), None, None);
                            }
                        };
                        if self.source_objects.is_entry_receiver(&reference) {
                            let context = self.entry_context;
                            if let Some(domain) = context.reference_state_root_domain(field) {
                                self.replace_declared_reference(field, domain, &value, guard)?;
                                continue;
                            }
                            let (expected, _) = adapter_state_domain(
                                context.state_field(field, &[])?,
                                context.dense_state_number(field),
                            );
                            let value = value.scalar()?;
                            normalizer_feedback::assert_invariant!(
                                runtime_type == expected,
                                "entry receiver write disagrees with its declared state"
                            );
                            self.observe_declared_state_root(field);
                            let state = self.declared_state_reference(field);
                            self.realtime_store.store_guarded(
                                guard.clone(),
                                state,
                                String::new(),
                                value.clone(),
                            );
                            self.realtime_effects.write_state(
                                guard,
                                &[field.clone()],
                                value.clone(),
                            );
                            continue;
                        }
                        let value = value.scalar()?;
                        // A local graph may contain borrowed identities, but
                        // changing a borrowed object's reference field requires
                        // a separate public observation contract.
                        if runtime_type == Ty::Ref {
                            {
                                if !(self.source_objects.allocation_owner(&reference).is_some()
                                    || ({
                                        normalizer_feedback::expect_condition(self.source_objects.borrowed_parameter(&reference).is_some(), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1889:40");
                                        true
                                    }))
                                {
                                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1921:29", "reference field writes require a local receiver or a declared parameter field"), None, None);
                                }
                            };
                        }
                        let layout = self
                            .local_object_layouts
                            .get(&id)
                            .expect_invariant("an acquired field receiver retains its layout")
                            .get(field)
                            .unwrap_or_else(|| {
                                normalizer_feedback::unreachable!(
                                    "object writes use their declared layout field"
                                )
                            });
                        normalizer_feedback::assert_invariant!(
                            runtime_type == layout.ty,
                            "field write type disagrees with its layout"
                        );
                        if let Some((_, root)) = self.source_objects.borrowed_parameter(&reference)
                        {
                            if runtime_type == Ty::Ref {
                                (self.observe_parameter_record_write(
                                    guard.clone(),
                                    &root.to_owned(),
                                    field,
                                    value.clone(),
                                )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1908:33", None, None));
                            } else {
                                self.realtime_effects.write_parameter_field(
                                    guard.clone(),
                                    format!("{root}.{field}"),
                                    value.clone(),
                                );
                            }
                        }
                        if let Some(fields) =
                            self.source_objects.borrowed_state_field(&reference, field)
                        {
                            self.realtime_effects.write_state(
                                guard.clone(),
                                &fields,
                                value.clone(),
                            );
                        }
                        self.realtime_store
                            .store_guarded(guard, reference, field, value.clone());
                    }
                }
                Action::CallSync {
                    port,
                    target,
                    site,
                    args,
                } => {
                    self.call_closed_sync(port.as_deref(), target, site, args, env)?;
                }
                Action::Guarded { condition, body } => {
                    self.action_branch(condition, body, &[], env, returns, None)?;
                }
                Action::Branch { condition, yes, no } => {
                    self.action_branch(condition, yes, no, env, returns, None)?;
                }
                Action::PatternBranch {
                    condition,
                    yes,
                    no,
                    export,
                } => {
                    (self.action_branch(
                        condition,
                        yes,
                        no,
                        env,
                        returns,
                        export.as_ref().map(|(name, when)| (name.as_str(), *when)),
                    )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1950:21", None, None));
                }
                Action::Dispatch {
                    selector,
                    groups,
                    enum_selector,
                } => {
                    (self.action_region(
                        realtime_state::RegionExit::Switch,
                        env,
                        |engine, scope| engine.action_dispatch(selector, groups, *enum_selector, scope, returns),
                    )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:1960:21", None, None));
                }
                Action::Scope { body } => {
                    let mut local = env.clone();
                    self.action_steps(body, &mut local, returns)?;
                    for (name, binding) in &mut *env {
                        *binding = local
                            .get(name)
                            .expect_invariant("a loop frame retains its outer binding")
                            .clone();
                    }
                }
                Action::ForEachIntegerArray { array, item, body } => {
                    let Some((array, live)) =
                        self.node_operand(array, env, self.action_path.clone())?
                    else {
                        continue;
                    };
                    self.action_path = live;
                    self.action_region(
                        realtime_state::RegionExit::LoopBreak,
                        env,
                        |engine, frame| {
                            engine.iterate_integer_array(array, item, body, frame, returns)
                        },
                    )?;
                }
                Action::PostTestLoop { body, condition } => {
                    use realtime_state::RegionExit;
                    let entry_path = self.action_path.clone();
                    self.action_region(RegionExit::LoopBreak, env, |engine, frame| {
                        let mut iteration = frame.clone();
                        engine.action_steps(body, &mut iteration, returns)?;
                        for (name, slot) in frame.iter_mut() {
                            *slot = iteration
                                .get(name)
                                .expect_invariant("an induction frame retains its outer binding")
                                .clone();
                        }
                        engine.realtime_completion = std::mem::replace(
                            &mut engine.realtime_completion,
                            Completion::Continue,
                        )
                        .finish_region(RegionExit::LoopNext);
                        let continuing = engine.realtime_completion.continuing_guard();
                        let path = math::normalize(b::and(entry_path, continuing));
                        if let Some((test, active)) = engine.node_operand(condition, frame, path)? {
                            need(test.ty() == Ty::Bool, "post-test loop requires a Boolean")?;
                            if engine
                                .condition_under_path(test.scalar()?, &active)
                                .as_bool()
                                != Some(false)
                            {
                                return Err(crate::preprocess::required(
                                    "NORM-LOOP",
                                    engine.selected_entry.id,
                                    "post-test loop may continue without a supported finite bound",
                                    "保留循环并补齐有限边界或等价语义。",
                                )
                                .into());
                            }
                        }
                        Ok(())
                    })?;
                }
                Action::LeaveRegion { target } => {
                    self.realtime_completion = self
                        .realtime_completion
                        .replace_continue(Completion::RegionExit(*target));
                    break;
                }
                Action::RequirePrivateAlias { references } => {
                    let mut expected: Option<Expr> = None;
                    for reference in references {
                        let acquired = self.action_value(reference, env)?.scalar()?;
                        if ({
                            normalizer_feedback::expect_condition(!self.source_objects.allocation_owner(&acquired).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:2185:28");
                            false
                        }) || !expected.as_ref().is_none_or(|prior| prior == &acquired)
                        {
                            return Err(crate::preprocess::required(
                                "NORM-LOOP",self.selected_entry.id,
                                "field induction needs one acquired private allocation for initialization, test and update",
                                "确认循环头的每个接收者都指向同一个本地对象。",
                            ).into());
                        }
                        expected = Some(acquired);
                    }
                }
                Action::ClosedInductionLoop {
                    max_iterations,
                    max_updates,
                    inactive_tail,
                    setup,
                    condition,
                    update,
                    body,
                } => {
                    self.action_induction_loop(
                        *max_iterations,
                        *max_updates,
                        inactive_tail.as_ref(),
                        setup,
                        condition,
                        update,
                        body,
                        env,
                        returns,
                    )?;
                }
                Action::BoundedLoop {
                    max_iterations,
                    acquired_bound,
                    setup,
                    condition,
                    update,
                    body,
                } => {
                    self.action_loop(
                        *max_iterations,
                        acquired_bound.as_ref(),
                        setup,
                        condition,
                        update,
                        body,
                        env,
                        returns,
                    )?;
                }
                Action::UnitDecimalWhile {
                    binding,
                    operator,
                    limit,
                } => {
                    self.action_unit_decimal_while(binding, *operator, limit, env)?;
                }
                Action::InvokeClosureDiscard {
                    callee,
                    missing,
                    returns,
                } => {
                    let call = Node::InvokeClosure {
                        callee: Box::new(callee.clone()),
                        arguments: vec![],
                        missing: missing.clone(),
                        returns: returns.clone(),
                    };
                    self.action_value(&call, env)?;
                }
                Action::StoreCell { cell, value } => {
                    let cell = self.action_value(cell, env)?;
                    let cell = self.checked_lexical_cell(cell)?;
                    let value = self.action_value(value, env)?;
                    let (value, _) = self.checked_callback(value)?;
                    let path = self.normalize_execution_value(b::and(
                        self.action_path.clone(),
                        self.realtime_completion.continuing_guard(),
                    ));
                    if path.as_bool() != Some(false) {
                        self.realtime_store
                            .store_guarded(path, cell, "$value", value);
                    } else {
                        raise(Unexpected, "coverage blind spot: normalizer-engine/src/normalized_actions.rs:1526:24", None, None)
                    }
                }
                Action::Discard { value } => {
                    self.action_value(value, env)?;
                }
                Action::InvokeDiscard { call } => {
                    if !matches!(call, Node::Invoke { .. }) {
                        normalizer_feedback::unreachable!(
                            "a source void invocation carries an executable call"
                        );
                    }
                    let result = self.action_value(call, env)?;
                    (need(
                        result.ty() == Ty::Unit,
                        "discarded invocation requires a void result",
                    )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/normalized_actions.rs:1544:1", None, None));
                }
                Action::InvokeDetached { function, args } => {
                    let call = Node::Invoke {
                        function: function.clone(),
                        args: args
                            .iter()
                            .map(|name| Node::Var { name: name.clone() })
                            .collect(),
                    };
                    self.run_detached_body(|engine| engine.action_value(&call, env))?;
                }
                Action::IssuePort { port, site, args } => {
                    self.issue_port(port, site, args, env)?;
                }
                Action::StartDetached { port, site, args } => {
                    // The port arguments run inside the detached async body.
                    // A rejection narrows the port's occurrence, while earlier
                    // effects survive and the enclosing entry can continue.
                    let (args, guard) = self.run_detached_body(|engine| {
                        let args = engine.invocation_arguments(port, args, env)?;
                        let guard = engine.node_live_path(engine.action_path.clone());
                        Ok((args, guard))
                    })?;
                    let checked = self
                        .checked_ports
                        .get(port)
                        .expect_invariant("an invocation retains its checked port contract")
                        .clone();
                    {
                        normalizer_feedback::expect_condition(
                            (checked.declaration.effect != "async-barrier"),
                            false,
                            "unobserved condition R443",
                        );
                        normalizer_feedback::expect_condition(
                            (checked.completion.returns != Ty::Unit),
                            false,
                            "unobserved condition R445",
                        );
                        normalizer_feedback::expect_condition(
                            (checked.completion.throwing()),
                            false,
                            "unobserved condition R447",
                        );
                    }
                    let args = self.normalize_acquired_port_arguments(args, &guard);
                    let binding = self.fresh_binding();
                    self.realtime_effects.record_port(
                        guard,
                        port,
                        site,
                        args,
                        realtime_state::EffectReceipt::tagged(binding),
                        &checked,
                    );
                }
                Action::TaskInvoke {
                    name,
                    port,
                    site,
                    args,
                } => {
                    self.task_invoke(name, port, site, args, env)?;
                }
                Action::TaskWait { name, task } => self.task_wait(name, task, env)?,
                Action::DeclareLocal { name } => Self::bind_local(env, name, Value::PendingLocal)?,
                Action::Let { name, value } => {
                    let value = self.action_value(value, env)?;
                    Self::bind_local(env, name, value)?;
                }
                Action::AssignLocal { name, value } => {
                    let acquired = self.action_value(value, env)?;
                    self.assign_local_value(env, name, acquired)?;
                }
                Action::ResourceScope {
                    setup,
                    body,
                    present,
                    release,
                    ignored_primary,
                } => {
                    self.action_resource(
                        setup,
                        body,
                        present,
                        release,
                        ignored_primary,
                        env,
                        returns,
                    )?;
                }
                Action::Unwind { protected, cleanup } => {
                    self.action_unwind(protected, cleanup, env, returns)?;
                }
                Action::Catch {
                    classes,
                    body,
                    handler,
                } => {
                    // Source-language catches handle modeled throws, not
                    // validation failures from a bound operation.
                    self.action_handlers(
                        body,
                        [(classes.as_slice(), None, handler.as_slice())],
                        env,
                        returns,
                    )?;
                }
                Action::Handle { body, handlers } => {
                    self.action_handlers(
                        body,
                        handlers.iter().map(|arm| {
                            (
                                arm.classes.as_slice(),
                                arm.binding.as_deref(),
                                arm.body.as_slice(),
                            )
                        }),
                        env,
                        returns,
                    )?;
                }
                Action::Return { value } => {
                    let array_return = matches!(returns, Ty::Seq(item) if ({ normalizer_feedback::expect_condition(**item == Ty::Integer, true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:2263:75"); true }));
                    let v = self.action_value(value, env)?;
                    // An abrupt return operand never reaches the method's
                    // return conversion (or an array reference projection).
                    if self.node_live_path(self.action_path.clone()).as_bool() == Some(false) {
                        break;
                    }
                    need(v.ty() == *returns, "action return type mismatch")?;
                    let value = if array_return {
                        self.array_return_reference(v)?
                    } else {
                        v.scalar()?
                    };
                    self.realtime_completion = self
                        .realtime_completion
                        .replace_continue(realtime_state::Completion::Return(value));
                    break;
                }
                Action::Throw {
                    class,
                    payload,
                    cause,
                } => {
                    let native_text = self.project.text_exception(class) && payload.is_some();
                    let host_message = payload.is_some()
                        && crate::exception_catalog::native_text_exception_type(class);
                    need(
                        cause.is_none() || native_text || host_message,
                        "an error cause requires a declared text error message",
                    )?;
                    if let Some(fields) = self.project.record_exception(class, self.entry_context) {
                        let payload = payload
                            .as_ref()
                            .expect_invariant("a typed record throw carries its constructor");
                        let Some((observed, guard)) =
                            self.node_operand(payload, env, self.action_path.clone())?
                        else {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:2395:30", None, None)
                        };
                        let reference = observed.scalar()?;
                        {
                            if !(self.source_objects.allocation_owner(&reference) == Some(class)) {
                                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:2279:25", "throw payload must be an acquired object of its declared class"), None, None);
                            }
                        };
                        let mut values = Vec::with_capacity(fields.len());
                        for field in fields.keys() {
                            let observed =
                                self.read_guarded_source_scalar(&reference, field, &guard)?;
                            values.push(self.normalize_execution_value(observed.scalar()?));
                        }
                        self.realtime_throws.push(guard);
                        self.realtime_completion =
                            self.realtime_completion
                                .replace_continue(Completion::Throw {
                                    class: class.clone(),
                                    payload: Some(b::array_lit(values)),
                                    object: Some(reference),
                                });
                        break;
                    }
                    if !self.project.type_only_exception(class) {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB normalized_actions:2687:32:2687:42:T",
                            None,
                            None,
                        );
                    }
                    let payload = match payload {
                        None => None,
                        Some(payload) => {
                            {
                                {
                                    let condition =
                                        crate::exception_catalog::native_text_exception_type(class);
                                    if !condition {
                                        normalizer_feedback::expect_condition(
                                            (native_text),
                                            true,
                                            "unobserved condition R451",
                                        );
                                    }
                                }
                            }
                            let Some((observed, _)) =
                                self.node_operand(payload, env, self.action_path.clone())?
                            else {
                                // A failed constructor argument is already a completion;
                                // the outer exception was not constructed.
                                break;
                            };
                            (need(
                                observed.ty() == Ty::Text,
                                "throw payload must be acquired text",
                            )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/normalized_actions.rs:1659:1", None, None));
                            let message = observed.scalar()?;
                            Some(if let Some(cause) = cause {
                                let cause = self.action_value(cause, env)?.scalar()?;
                                if host_message {
                                    let owner = self.source_objects.allocation_owner(&cause);
                                    let owner = owner.filter(|owner| {
                                        crate::exception_catalog::native_text_exception_type(owner)
                                    });
                                    let identity = cause.as_heap_ref().zip(owner).expect_invariant(
                                        "source inspection proved a fresh message-free platform failure cause",
                                    );
                                    self.native_failure_causes
                                        .insert(identity.0, identity.1.to_owned());
                                }
                                math::domains::completion::error_payload(message, cause)
                            } else {
                                message
                            })
                        }
                    };
                    let guard = self.normalize_execution_value(b::and(
                        self.action_path.clone(),
                        self.realtime_completion.continuing_guard(),
                    ));
                    if guard.as_bool() != Some(false) {
                        self.realtime_throws.push(guard);
                        self.realtime_completion =
                            self.realtime_completion
                                .replace_continue(Completion::Throw {
                                    class: class.clone(),
                                    payload,
                                    object: None,
                                });
                    }
                    break;
                }
                Action::ThrowObject { value } => {
                    let Some((value, live)) =
                        self.node_operand(value, env, self.action_path.clone())?
                    else {
                        // A failure while obtaining the reference is already
                        // recorded. No reference reaches the outer throw.
                        break;
                    };
                    let mut thrown = Vec::new();
                    for (guard, reference) in self.local_object_choices(value, b::lit_bool(true))? {
                        let class = if reference.is_null() {
                            "java.lang.NullPointerException"
                        } else {
                            self.source_objects
                                .allocation_owner(&reference)
                                .expect_invariant("a source throw carries an allocated object")
                        };
                        need(
                            self.project.type_only_exception(class),
                            "object is outside the declared exception hierarchy",
                        )?;
                        let active = math::normalize(b::and(live.clone(), guard.clone()));
                        if {
                            normalizer_feedback::expect_condition(active.as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/normalized_actions.rs:2469:28");
                            true
                        } {
                            self.realtime_throws.push(active);
                        }
                        thrown.push(realtime_state::CompletionAlternative {
                            guard,
                            outcome: realtime_state::CompletionOutcome::Throw {
                                class: class.into(),
                                payload: None,
                                object: (!reference.is_null()).then_some(reference),
                            },
                        });
                    }
                    self.realtime_completion = self
                        .realtime_completion
                        .replace_continue_with_alternatives(thrown);
                    break;
                }
                Action::ThrowValue { value } => {
                    let Value::Term(ty, value) = self.action_value(value, env)? else {
                        normalizer_feedback::unreachable!(
                            "direct scalar throw retains an acquired scalar"
                        );
                    };
                    normalizer_feedback::assert_invariant!(
                        matches!(
                            ty,
                            Ty::Text | Ty::Integer | Ty::Decimal | Ty::Bool | Ty::Undefined
                        ),
                        "direct scalar throw retains its checked primitive domain"
                    );
                    self.realtime_throws.push(self.action_path.clone());
                    self.realtime_completion =
                        self.realtime_completion
                            .replace_continue(Completion::ThrowValue(
                                realtime_state::DirectThrow { value, ty },
                            ));
                    break;
                }
                Action::Rethrow { enclosing_handlers } => {
                    let caught = self
                        .caught_exceptions
                        .iter()
                        .rev()
                        .nth(*enclosing_handlers)
                        .unwrap_or_else(|| {
                            normalizer_feedback::unreachable!(
                                "a source rethrow binds an active lexical handler"
                            )
                        });
                    self.realtime_completion = self
                        .realtime_completion
                        .replace_continue_with_alternatives(caught.clone());
                    break;
                }
            }
        }
        self.action_path = entry_path;
        Ok(())
    }
}
