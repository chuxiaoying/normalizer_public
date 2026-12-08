//! formatting::sql: Expr → 类 SQL 字符串
//!
//! 规则：
//! - Lit(Int) / Lit(Str) / Lit(Bool) / Lit(Null) → "42" / "\"hello\"" / "true" / "null"
//! - SymVar(Parameter(name)) → name
//! - BinOp(Eq, a, b) → "a == b"
//! - BinOp(Add, a, b) → "a + b"
//! - UnaryOp(Not, e) → "NOT (e)" / UnaryOp(Neg, e) → "-(e)"
//! - CaseWhen(branches) → "CASE WHEN c1 THEN v1 WHEN c2 THEN v2 END"
//! - Call(key, args) → "funcName(arg1, arg2)"（用 math::func_name 反查）
//! - HeapRef(id) → verified business identity, or internal debug representation

use normalizer_feedback::Invariant as _;
pub(crate) mod business_value;
mod relation_query;
pub(crate) mod scoped_relation;

use crate::canonical_names::CanonicalNames;
use std::collections::HashMap;

use math::{BinOpKind, Expr, Lit, RelationAggregateKind, SymVarOrigin, UnaryOpKind};

/// Formatting context shared by one business result and its boundary events.
pub struct FormatCtx {
    projected_table: Option<String>,
    relation_predicate: bool,
    failure_display_names: std::collections::BTreeMap<String, String>,
    business_inputs: Option<std::collections::BTreeMap<String, String>>,
    scalar_arrays: std::collections::BTreeSet<String>,
    nested_arrays: std::collections::BTreeSet<String>,
    record_arrays: std::collections::BTreeSet<String>,
    temporal_names: std::collections::BTreeMap<u64, usize>,
    relation_scope: scoped_relation::Scope,
    scoped_plans: Option<scoped_relation::ScopedPlans>,
    business_identities: std::collections::BTreeMap<i64, String>,
    heap_bindings: std::collections::BTreeMap<i64, math::HeapBindingIdentity>,
    business_projections: Vec<(Expr, String)>,
    business_states: std::collections::BTreeMap<u64, String>,
    observation_identities: std::collections::BTreeMap<u64, math::ObservationIdentity>,
    business_acquisitions: std::collections::BTreeMap<u64, String>,
    multi_table_acquisitions: std::collections::BTreeSet<u64>,
    inline_table_acquisition: Option<u64>,
    business_receipt_guards: std::collections::BTreeMap<u64, Expr>,
    business_normal_completions: std::collections::BTreeMap<u64, Expr>,
    business_observation_projections: Vec<(Expr, String)>,
    business_evaluation_guard: Option<Expr>,
    /// Public receipt ordinal; the raw binding ID remains an internal identity.
    e_renumber: HashMap<u64, usize>,
}

impl Default for FormatCtx {
    fn default() -> Self {
        FormatCtx {
            projected_table: None,
            relation_predicate: false,
            failure_display_names: Default::default(),
            business_inputs: None,
            scalar_arrays: Default::default(),
            nested_arrays: Default::default(),
            record_arrays: Default::default(),
            temporal_names: Default::default(),
            relation_scope: Default::default(),
            scoped_plans: None,
            business_identities: Default::default(),
            heap_bindings: Default::default(),
            business_projections: Vec::new(),
            business_states: Default::default(),
            observation_identities: Default::default(),
            business_acquisitions: Default::default(),
            multi_table_acquisitions: Default::default(),
            inline_table_acquisition: None,
            business_receipt_guards: Default::default(),
            business_normal_completions: Default::default(),
            business_observation_projections: Vec::new(),
            business_evaluation_guard: None,
            e_renumber: HashMap::new(),
        }
    }
}

impl FormatCtx {
    pub(crate) fn set_failure_display_names(
        &mut self,
        names: std::collections::BTreeMap<String, String>,
    ) {
        self.failure_display_names = names;
    }

    pub(crate) fn failure_display_name<'a>(&'a self, identity: &'a str) -> &'a str {
        self.failure_display_names
            .get(identity)
            .map_or(identity, String::as_str)
    }

    fn projected_column_label<'a>(&self, path: &'a str) -> &'a str {
        if let (Some(table), Some((owner, column))) = (&self.projected_table, path.split_once('.'))
        {
            let conflicts = self
                .business_inputs
                .as_ref()
                .is_some_and(|names| names.values().any(|name| name == column))
                || self.business_states.values().any(|name| name == column);
            if owner == table && !conflicts {
                return column;
            }
        }
        path
    }

    pub(crate) fn set_nested_arrays(&mut self, arrays: std::collections::BTreeSet<String>) {
        self.nested_arrays = arrays;
    }
    pub(crate) fn display_business_value(&mut self, value: Expr, label: String) {
        self.business_projections.push((value, label));
    }
    pub(crate) fn forget_business_value(&mut self) {
        self.business_projections.pop();
    }
    pub(crate) fn display_business_observation(&mut self, value: Expr, label: String) {
        self.business_observation_projections.push((value, label));
    }
    pub(crate) fn bind_business_event(
        &mut self,
        id: u64,
        position: usize,
        identity: math::ObservationIdentity,
        guard: Expr,
    ) {
        self.e_renumber.insert(id, position);
        self.observation_identities.insert(id, identity);
        if guard.as_bool() != Some(true) {
            self.business_receipt_guards.insert(id, guard);
        }
    }

    pub(crate) fn bind_normal_completion(&mut self, id: u64, guard: Expr) {
        self.business_normal_completions.insert(id, guard);
    }

    pub(crate) fn bind_acquisition(
        &mut self,
        id: u64,
        label: String,
        identity: math::ObservationIdentity,
        guard: Expr,
        multi_table: bool,
    ) {
        self.business_acquisitions.insert(id, label);
        if multi_table {
            self.multi_table_acquisitions.insert(id);
        }
        self.observation_identities.insert(id, identity);
        if guard.as_bool() != Some(true) {
            self.business_receipt_guards.insert(id, guard);
        }
    }

    pub(crate) fn acquisition_name(&self, id: u64) -> Option<&str> {
        self.business_acquisitions.get(&id).map(String::as_str)
    }

    pub(crate) fn is_multi_table_acquisition(&self, id: u64) -> bool {
        self.multi_table_acquisitions.contains(&id)
    }

    pub(crate) fn inline_table_acquisition(&mut self, id: u64) {
        self.inline_table_acquisition = Some(id);
    }

    pub(crate) fn is_inline_table_acquisition(&self, id: u64) -> bool {
        self.inline_table_acquisition == Some(id)
    }

    pub(crate) fn receipt_name(&self, id: u64) -> Option<String> {
        self.e_renumber
            .get(&id)
            .map(|position| format!("$e_{position}"))
    }

    pub(crate) fn receipt_count(&self) -> usize {
        self.e_renumber.len()
    }

    pub(crate) fn observation_identities(
        &self,
    ) -> &std::collections::BTreeMap<u64, math::ObservationIdentity> {
        &self.observation_identities
    }

    pub(crate) fn bound_order(&self) -> CanonicalNames<'_> {
        let external = self.observation_identities();
        CanonicalNames {
            heap: &self.heap_bindings,
            completion_classes: None,
            external: (!external.is_empty()).then_some(external),
            total_temporals: None,
            acquired_lengths: None,
            temporals: (!self.temporal_names.is_empty()).then_some(&self.temporal_names),
        }
    }

    pub(crate) fn set_temporal_names(&mut self, names: std::collections::BTreeMap<u64, usize>) {
        self.temporal_names = names;
    }

    pub(crate) fn set_relation_slots(&mut self, slots: Vec<scoped_relation::Slot>) {
        self.relation_scope.slots = slots.into();
    }

    fn uncaptured_name(&self, namespace: &str, name: &str) -> String {
        let root = name.split_once('.').map_or(name, |(root, _)| root);
        if self
            .relation_scope
            .members
            .values()
            .any(|member| member == root)
        {
            format!("{namespace}.{name}")
        } else {
            name.to_owned()
        }
    }

    fn relation_operand(&mut self, operand: &scoped_relation::Operand) -> String {
        use scoped_relation::Operand;
        match operand {
            Operand::Integer(value) => value.to_string(),
            Operand::Parameter(name) => self.uncaptured_name("P", name),
            Operand::Acquired(name) => self.uncaptured_name("E", name),
            Operand::Prior(slot) => self.relation_slot(*slot),
            Operand::Computed { value, .. } => {
                format_expr_at_position(value, self, relation_query::QueryPosition::ScalarOperand)
            }
        }
    }

    fn published_temporal_slot(&self, id: &u64) -> usize {
        *self
            .temporal_names
            .get(id)
            .expect_invariant("closed temporal definition")
    }

    fn relation_slot(&mut self, slot: usize) -> String {
        use scoped_relation::Slot;
        let slots = self.relation_scope.slots.clone();
        match slots
            .get(slot)
            .expect_invariant("a relation scope retains its selected slot")
        {
            Slot::Choice { .. } => self
                .relation_scope
                .members
                .get(&slot)
                .expect_invariant("choice must be bound in its certified acquisition domain")
                .clone(),
        }
    }

    fn format_let_definition(&mut self, name: &str, expression: &Expr) -> String {
        format!("LET {name} = {}", format_expr_with_ctx(expression, self))
    }

    fn eligible_choices(&self, expression: &Expr, active: &Expr, bound: &[usize]) -> Vec<usize> {
        let mut needed = std::collections::BTreeSet::new();
        let slots = self.relation_scope.slots.clone();
        if slots.is_empty() {
            return vec![];
        }
        expression.walk(&mut |part| {
            if let Some(SymVarOrigin::Temporal { binding_id, .. }) = part.as_sym_var() {
                let slot = self.published_temporal_slot(binding_id);
                scoped_relation::add_dependencies(&slots, slot, &mut needed);
            }
        });
        needed
            .into_iter()
            .filter(|slot| {
                matches!(&slots[*slot], scoped_relation::Slot::Choice { guard, .. }
            if !bound.contains(slot) && math::builder::path_implies(active, guard))
            })
            .collect()
    }

    fn choice_keys(&self, order: &[usize]) -> std::collections::BTreeMap<u64, usize> {
        self.temporal_names
            .iter()
            .filter_map(|(&id, &slot)| {
                order
                    .iter()
                    .position(|&active| active == slot)
                    .map(|position| (id, position))
            })
            .collect()
    }

    fn canonical_value_plan(
        &self,
        value: &Expr,
        external: &std::collections::BTreeMap<u64, math::ObservationIdentity>,
        active: &Expr,
        bound: &[usize],
    ) -> math::ValuePlan {
        let location = scoped_relation::ValueLocation {
            value: value.clone(),
            domain: active.clone(),
            members: bound.to_vec(),
        };
        let cache = self
            .scoped_plans
            .as_ref()
            .filter(|plans| &plans.external == external)
            .map(|plans| &plans.plans);
        if let Some(plan) = cache.and_then(|cache| cache.borrow().get(&location).cloned()) {
            return plan;
        }
        let keys = self.prepare_value_keys(value, external, active, bound, true);
        let compare = crate::canonical_names::ScopedValueKeys {
            base: CanonicalNames {
                heap: &self.heap_bindings,
                completion_classes: None,
                external: (!external.is_empty()).then_some(external),
                total_temporals: None,
                acquired_lengths: None,
                temporals: Some(&self.temporal_names),
            },
            slots: &keys.lexical,
            cases: &keys.cases,
        };
        let payload = math::canonicalize_bound_integer_ops(value, &compare);
        let plan = math::canonical_let_plan(&payload, &compare, &keys.prefix, |expr| {
            business_value::closed_candidate(expr, self)
        })
        .unwrap_or_else(|failure| normalizer_feedback::capacity(failure));
        if let Some(cache) = cache {
            cache.borrow_mut().insert(location, plan.clone());
        }
        plan
    }

    fn prepare_value_keys(
        &self,
        expression: &Expr,
        external: &std::collections::BTreeMap<u64, math::ObservationIdentity>,
        active: &Expr,
        bound: &[usize],
        enter: bool,
    ) -> scoped_relation::ValueKeys {
        use scoped_relation::{Slot, ValueKeys};
        let mut order = bound.to_vec();
        let mut prepared = ValueKeys {
            lexical: self.choice_keys(&order),
            ..ValueKeys::default()
        };
        let empty_cases = HashMap::new();
        let base = || CanonicalNames {
            heap: &self.heap_bindings,
            completion_classes: None,
            external: (!external.is_empty()).then_some(external),
            total_temporals: None,
            acquired_lengths: None,
            temporals: Some(&self.temporal_names),
        };
        if enter {
            for slot in self.eligible_choices(expression, active, bound) {
                let Slot::Choice { shape, .. } = self
                    .relation_scope
                    .slots
                    .get(slot)
                    .expect_invariant("a relation scope retains its selected slot");
                let compare = crate::canonical_names::ScopedValueKeys {
                    base: base(),
                    slots: &prepared.lexical,
                    cases: &empty_cases,
                };
                prepared
                    .prefix
                    .push((shape.source.key(&compare), shape.fallback.key(&compare)));
                order.push(slot);
                prepared.lexical = self.choice_keys(&order);
            }
        }
        if !expression.has_case_when() || self.business_inputs.is_none() {
            return prepared;
        }
        // Visit each CASE only from its enclosing scope. A structurally equal
        // CASE under a different arm has different availability and keys.
        expression.walk_pruned(&mut |part| {
            let Some(branches) = part.as_case_when() else {
                return part.has_case_when();
            };
            if prepared.cases.contains_key(part) {
                return false;
            }
            let guard_key = |child: &Expr, domain: &Expr| {
                let inner = self.prepare_value_keys(child, external, domain, &order, false);
                let compare = crate::canonical_names::ScopedValueKeys {
                    base: base(),
                    slots: &inner.lexical,
                    cases: &inner.cases,
                };
                math::canonical_order_key(child, &compare)
            };
            let mut remaining = active.clone();
            let arms = branches
                .iter()
                .map(|(guard, value)| {
                    let (selected, next) = observation_arm_domains(&remaining, guard);
                    // A guard uses the enclosing bindings. Starting a new
                    // choice in the guard would not bind its selected arm.
                    let pair = (
                        guard_key(guard, &remaining),
                        self.canonical_value_plan(value, external, &selected, &order)
                            .key,
                    );
                    remaining = next;
                    pair
                })
                .collect();
            prepared.cases.insert(part.clone(), arms);
            false
        });
        prepared
    }

    fn active_relation_domain(&self) -> Expr {
        self.relation_scope
            .active
            .as_ref()
            .or(self.business_evaluation_guard.as_ref())
            .cloned()
            .unwrap_or_else(|| math::builder::lit_bool(true))
    }

    pub(crate) fn in_relation_scope(
        &mut self,
        expression: &Expr,
        render: impl FnOnce(&mut Self) -> String,
    ) -> String {
        let active = self.active_relation_domain();
        let needed = self.eligible_choices(expression, &active, &self.relation_scope.member_order);
        let slots = self.relation_scope.slots.clone();
        let mut bindings = Vec::new();
        for slot in needed {
            let scoped_relation::Slot::Choice { members, empty, .. } = slots
                .get(slot)
                .expect_invariant("a relation scope retains its selected slot");
            {
                let members = self.relation_operand(members);
                let empty = self.relation_operand(empty);
                let name = format!("member{}", self.relation_scope.members.len());
                self.relation_scope.members.insert(slot, name.clone());
                self.relation_scope.member_order.push(slot);
                bindings.push((
                    slot,
                    format!("CHOOSE({members} DEFAULT {empty} AS {name} YIELD"),
                ));
            }
        }
        let block_yield = expression.as_array_lit().is_some();
        let mut value = render(self);
        for (depth, (slot, prefix)) in bindings.into_iter().rev().enumerate() {
            self.relation_scope.members.remove(&slot);
            self.relation_scope.member_order.pop();
            value = if block_yield || depth > 0 {
                format!("{prefix}\n  {})", value.replace('\n', "\n  "))
            } else {
                format!("{prefix} {value})")
            };
        }
        value
    }

    pub(crate) fn set_business_identities(
        &mut self,
        roots: std::collections::BTreeMap<i64, String>,
        bindings: std::collections::BTreeMap<i64, math::HeapBindingIdentity>,
    ) {
        self.business_identities = roots;
        self.heap_bindings = bindings;
    }

    pub(crate) fn set_record_arrays(&mut self, arrays: std::collections::BTreeSet<String>) {
        self.record_arrays = arrays;
    }

    pub(crate) fn set_scalar_arrays(&mut self, arrays: std::collections::BTreeSet<String>) {
        self.scalar_arrays = arrays;
    }

    pub(crate) fn with_business_evaluation_guard<T>(
        &mut self,
        guard: &Expr,
        render: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let prior = self.business_evaluation_guard.replace(guard.clone());
        let rendered = render(self);
        self.business_evaluation_guard = prior;
        rendered
    }

    pub(crate) fn for_business(
        inputs: std::collections::BTreeMap<String, String>,
        business_states: std::collections::BTreeMap<u64, String>,
        state_roots: &std::collections::BTreeMap<u64, String>,
    ) -> Self {
        let observation_identities = state_roots
            .iter()
            .map(|(&id, root)| {
                (
                    id,
                    math::ObservationIdentity::EntrySnapshot(vec![root.clone()]),
                )
            })
            .collect();
        Self {
            business_inputs: Some(inputs),
            business_states,
            observation_identities,
            ..Self::default()
        }
    }
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolve an external binding for display; closed business expressions are validated before rendering.
    pub(crate) fn e_slot(&self, raw: u64) -> Option<usize> {
        self.e_renumber.get(&raw).copied()
    }
}

/// Expr → 类 SQL 字符串（单入口，默认新建 ctx，无 heap）
pub fn format_expr_sql(expr: &Expr) -> String {
    let mut ctx = FormatCtx::new();
    format_expr_with_ctx(expr, &mut ctx)
}

/// Expr → 类 SQL 字符串（带 ctx，外部复用编号/heap）
pub fn format_expr_with_ctx(expr: &Expr, ctx: &mut FormatCtx) -> String {
    format_expr_at_position(expr, ctx, relation_query::QueryPosition::Root)
}

fn format_expr_at_position(
    expr: &Expr,
    ctx: &mut FormatCtx,
    position: relation_query::QueryPosition,
) -> String {
    if let Some((_, label)) = ctx
        .business_projections
        .iter()
        .rev()
        .find(|(value, _)| value == expr)
    {
        return label.clone();
    }
    // Observation aliases remain visible in a selected arm. Unlike a
    // lexical LET alias they do not enlarge the value's acquisition domain.
    if let Some((_, label)) =
        ctx.business_observation_projections
            .iter()
            .rev()
            .find(|(value, _)| {
                value == expr
                    && business_value::receipts_available(
                        value,
                        ctx.business_evaluation_guard.as_ref(),
                        ctx,
                    )
            })
    {
        return label.clone();
    }
    if ctx.business_projections.is_empty() || !math::let_eager_children(expr).is_empty() {
        return format_expr_inner(expr, ctx, position);
    }
    // The virtual LET key and rendering use the same occurrence scope.
    // A matching expression behind a guard or in a row is not a use here.
    let outer = std::mem::take(&mut ctx.business_projections);
    let rendered = format_expr_inner(expr, ctx, position);
    ctx.business_projections = outer;
    rendered
}

fn format_expr_inner(
    expr: &Expr,
    ctx: &mut FormatCtx,
    position: relation_query::QueryPosition,
) -> String {
    if ctx.business_inputs.is_some() {
        if let Some(entries) = math::domains::composite::ordered_text_map_entries(expr) {
            let members = entries
                .iter()
                .map(|entry| {
                    let Some([key, value]) = entry.as_array_lit() else {
                        normalizer_feedback::unreachable!(
                            "ordered text map must contain key-value pairs"
                        )
                    };
                    let key = match key.as_lit() {
                        Some(literal @ (Lit::Str(_) | Lit::StrUnits(_))) => format_lit(literal),
                        _ => format!("[{}]", format_expr_with_ctx(key, ctx)),
                    };
                    format!("{key}: {}", format_expr_with_ctx(value, ctx))
                })
                .collect::<Vec<_>>();
            return format!("{{{}}}", members.join(", "));
        }
        if let Some((left, right)) = math::domains::composite::vector_concat_operands(expr) {
            return format!(
                "N.vectorConcat({}, {})",
                format_expr_with_ctx(left, ctx),
                format_expr_with_ctx(right, ctx)
            );
        }
        if let Some((vector, index)) = math::domains::composite::vector_index_operands(expr) {
            return format!(
                "N.vectorAt({}, {})",
                format_expr_with_ctx(vector, ctx),
                format_expr_with_ctx(index, ctx)
            );
        }
        if let Some(vector) = math::domains::composite::vector_length_input(expr) {
            return format!("N.length({})", format_expr_with_ctx(vector, ctx));
        }
        if let Some((record, key)) = math::domains::composite::field_presence_operands(expr) {
            return format!(
                "{} in {}",
                format_expr_with_ctx(key, ctx),
                format_expr_with_ctx(record, ctx)
            );
        }
        if let Some((record, name, _)) = math::domains::composite::field_projection(expr) {
            return format!("{}.{name}", format_expr_with_ctx(record, ctx));
        }
        if let Some(operation) = math::domains::decimal::view(expr) {
            use math::domains::decimal::View;
            return match operation {
                View::Literal(value, scale) => {
                    math::domains::decimal::display_literal(value, scale)
                }
                View::Round(value, scale, mode) => format!(
                    "N.round({}, {}, N.{})",
                    format_expr_with_ctx(value, ctx),
                    format_expr_with_ctx(scale, ctx),
                    mode.name()
                ),
            };
        }
    }
    // 优先查 Lit
    if let Some(lit) = expr.as_lit() {
        return format_lit(lit);
    }
    // ArrayLit is an immutable value expression, independent of heap identity.
    if let Some(items) = expr.as_array_lit() {
        return format!(
            "[{}]",
            items
                .iter()
                .map(|item| {
                    let rendered = format_expr_with_ctx(item, ctx);
                    normalizer_feedback::expect_condition(
                        ctx.business_inputs.is_some(),
                        true,
                        "unobserved condition R226",
                    );
                    if item.as_case_when().is_some() {
                        format!("({rendered})")
                    } else {
                        rendered
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if let Some(origin) = expr.as_sym_var() {
        return format_sym_var(origin, ctx);
    }
    if let Some(alias) = expr.as_row_value() {
        return ctx.projected_column_label(alias).to_owned();
    }
    if let Some(id) = expr.as_heap_ref() {
        if let Some(identity) = ctx.business_identities.get(&id) {
            return identity.clone();
        }
        // Standalone Rust formatting can inspect an unnamed heap expression.
        // Business projection must never publish an internal debug identity.
        if ctx.business_inputs.is_some() {
            normalizer_feedback::unreachable!(
                "business heap identity must be bound before rendering"
            );
        }
        return format!("{expr:?}");
    }
    if let Some((op, operand)) = expr.as_unary_op() {
        match op {
            UnaryOpKind::Not => {
                if let Some(rendered) = try_format_not_exists_as_count_zero(operand, ctx)
                    .or_else(|| relation_query::render_empty_test(operand, ctx))
                {
                    return rendered;
                }
                let inner = format_expr_with_ctx(operand, ctx);
                return if ctx.relation_predicate || ctx.business_inputs.is_none() {
                    format!("NOT ({inner})")
                } else {
                    format!("NOT({inner})")
                };
            }
            UnaryOpKind::Neg => {
                let inner = format_expr_with_ctx(operand, ctx);
                return format!("- ({})", inner);
            }
        }
    }
    if let Some((op, left, right)) = expr.as_binop() {
        if ctx.business_inputs.is_some() {
            if let Some(rendered) = format_runtime_type_test(op, left, right, ctx) {
                return rendered;
            }
        }
        if let Some(rendered) = business_value::format_guarded_boolean(op, left, right, ctx) {
            return rendered;
        }
        let domain = ctx.active_relation_domain();
        let external = ctx
            .scoped_plans
            .as_ref()
            .map_or(ctx.observation_identities(), |plans| &plans.external);
        let let_arithmetic =
            !ctx.business_projections.is_empty() && matches!(op, BinOpKind::Add | BinOpKind::Mul);
        let keys = if op.swapped_comparison().is_some() || let_arithmetic {
            ctx.prepare_value_keys(
                expr,
                external,
                &domain,
                &ctx.relation_scope.member_order,
                false,
            )
        } else {
            scoped_relation::ValueKeys::default()
        };
        let public = crate::canonical_names::ScopedValueKeys {
            base: CanonicalNames {
                heap: &ctx.heap_bindings,
                completion_classes: None,
                external: (!external.is_empty()).then_some(external),
                total_temporals: None,
                acquired_lengths: None,
                temporals: (!ctx.temporal_names.is_empty()).then_some(&ctx.temporal_names),
            },
            slots: &keys.lexical,
            cases: &keys.cases,
        };
        let let_bindings = if let_arithmetic {
            ctx.business_projections
                .iter()
                .map(|(expr, _)| expr.clone())
                .collect()
        } else {
            Vec::new()
        };
        let ordered = math::order_let_arithmetic(expr, &let_bindings, &public);
        let (op, left, right) = ordered
            .as_ref()
            .and_then(Expr::as_binop)
            .unwrap_or((op, left, right));
        let (op, left, right) =
            match math::canonical_order_ordered_comparison(op, left, right, &public) {
                Some((reversed, true)) => (reversed, right, left),
                _ => (op, left, right),
            };
        let l = format_binop_child_with_precedence(op, left, false, ctx);
        let r = format_binop_child_with_precedence(op, right, true, ctx);
        let token = match (op, ctx.business_inputs.is_some()) {
            (BinOpKind::And, true) => "AND",
            (BinOpKind::Or, true) => "OR",
            _ => binop_display_token(op),
        };
        return format!("{l} {token} {r}");
    }
    if let Some(branches) = expr.as_case_when() {
        return format_case_when(branches, ctx);
    }
    // All other shapes have already been handled. The remaining non-call
    // shape must be rendered by the relation owner or rejected there.
    let Some((key, args)) = expr.as_call() else {
        return format_scalar_array_observation(expr, ctx)
            .or_else(|| relation_query::render(expr, ctx, position))
            .expect_invariant(
                "[NORM-BUSINESS-EXPRESSION] relation has no canonical PERS renderer",
            );
    };
    let registered_name = math::func_name(key);
    if math::domains::integer_quotient::is_quotient(expr) {
        return format!(
            "{}({}, {})",
            math::domains::integer_quotient::OUTPUT_NAME,
            format_expr_with_ctx(&args[0], ctx),
            format_expr_with_ctx(&args[1], ctx)
        );
    }
    if ctx.business_inputs.is_some() {
        if let [value] = args {
            if registered_name == math::domains::source_type_guard::TYPEOF {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB sql:807:16:807:75:T",
                    None,
                    None,
                )
            }
            if registered_name == math::domains::source_type_guard::TEXT_PROJECTION {
                return format_expr_with_ctx(value, ctx);
            }
        }
        if let Some((root, position, field, _)) =
            math::domains::relation::positional::field_projection(expr)
        {
            let position = format_expr_with_ctx(position, ctx);
            return format!("{}[{position}].{field}", array_name(root, ctx));
        }
        if let Some((response, _)) =
            math::domains::completion::multi_failure_return(&registered_name, args)
        {
            return format!(
                "completion.is_return({})",
                format_expr_with_ctx(response, ctx)
            );
        }
        if let Some((operation, response, class)) =
            math::domains::completion::class_observation(&registered_name, args)
        {
            let response = format_expr_with_ctx(response, ctx);
            return if operation == "completion.is_return" {
                format!("{operation}({response})")
            } else {
                let class = ctx.failure_display_name(class);
                format!("{operation}({response}, {class})")
            };
        }
        match (registered_name.as_str(), args) {
            (math::domains::text::TRIM_KEY, [value]) => {
                return format!("N.trim({})", format_expr_with_ctx(value, ctx));
            }
            (math::domains::text::UTF16_LENGTH_KEY, [value]) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql.rs:756:65", None, None) }
            (math::domains::text::DEFAULT_IF_BLANK_KEY, [value, fallback]) => {
                return format!(
                    "N.defaultIfBlank({}, {})",
                    format_expr_with_ctx(value, ctx),
                    format_expr_with_ctx(fallback, ctx)
                );
            }
            _ => {}
        }
    }
    if let Some(input) = math::domains::composite::input_name(expr) {
        return input.to_owned();
    }
    let name = if ctx.business_inputs.is_some() && registered_name == "LEAST" {
        "N.min"
    } else {
        math::domains::completion::output_name(math::domains::composite::output_name(
            &registered_name,
        ))
    };
    let args_str: Vec<String> = args.iter().map(|a| format_expr_with_ctx(a, ctx)).collect();
    format!("{}({})", name, args_str.join(", "))
}

// Single guards and folded failure guards recognize the same bare-array Exists.
fn array_exists_name(expr: &Expr) -> Option<&str> {
    use math::domains::relation::{BaseOrigin, RelationExpr::Base};
    match expr.as_relation_aggregate()? {
        (
            RelationAggregateKind::Exists,
            Base {
                name,
                origin: BaseOrigin::Sequence,
                ..
            },
            _,
            None,
        ) => Some(name),
        _ => None,
    }
}

fn try_format_not_exists_as_count_zero(expr: &Expr, ctx: &FormatCtx) -> Option<String> {
    let name = array_exists_name(expr)?;
    (ctx.scalar_arrays.contains(name) || ctx.record_arrays.contains(name))
        .then(|| format!("0 == N.length({})", array_name(name, ctx)))
}

fn array_name(raw: &str, ctx: &FormatCtx) -> String {
    let name = ctx
        .business_inputs
        .as_ref()
        .and_then(|names| names.get(raw))
        .map_or(raw, String::as_str);
    ctx.uncaptured_name("P", name)
}

/// Repeated empty checks on the same non-null sequence have one condition.
pub(crate) fn format_array_failure_union(expr: &Expr, ctx: &FormatCtx) -> Option<String> {
    fn extract(expr: &Expr) -> Option<&str> {
        if let Some((BinOpKind::Or, a, b)) = expr.as_binop() {
            let left = extract(a)?;
            let right = extract(b)?;
            return (left == right).then_some(left);
        }
        if let Some((UnaryOpKind::Not, exists)) = expr.as_unary_op() {
            return array_exists_name(exists);
        }
        None
    }
    if !matches!(expr.as_binop(), Some((BinOpKind::Or, ..))) {
        return None;
    }
    let name = extract(expr)?;
    {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/formatting/sql.rs:815:5", None, None)
    }
}

fn format_scalar_array_observation(expr: &Expr, ctx: &mut FormatCtx) -> Option<String> {
    use math::domains::relation::{BaseOrigin, RelationExpr::Base};
    use RelationAggregateKind::{Count, Exists, NthValue};
    let (
        kind,
        Base {
            name,
            origin: BaseOrigin::Sequence,
            ..
        },
        select,
        default,
    ) = expr.as_relation_aggregate()?
    else {
        return None;
    };
    if !ctx.scalar_arrays.contains(name) {
        if !ctx.record_arrays.contains(name)
            && ({
                if !ctx.nested_arrays.contains(name) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB sql:940:49:940:82:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
        {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] array length formatting has no supported sequence layout",
                None,
                None,
            );
        }
        let array = array_name(name, ctx);
        return match (kind, select, default) {
            (Count, None, None) => Some(format!("N.length({array})")),
            (Exists, _, None) => Some(format!("0 < N.length({array})")),
            _ => None,
        };
    }
    let array = array_name(name, ctx).to_owned();
    match (kind, select, default) {
        (Count, None, None) => Some(format!("N.length({array})")),
        (Exists, _, None) => Some(format!("0 < N.length({array})")),
        (NthValue, Some(index), _) => {
            Some(format!("{array}[{}]", format_expr_with_ctx(index, ctx)))
        }
        _ => None,
    }
}

fn binop_display_token(op: BinOpKind) -> &'static str {
    match op {
        BinOpKind::Add => "+",
        BinOpKind::Sub => "-",
        BinOpKind::Mul => "*",
        BinOpKind::Eq => "==",
        BinOpKind::Ne => "!=",
        BinOpKind::Lt => "<",
        BinOpKind::Le => "<=",
        BinOpKind::Gt => ">",
        BinOpKind::Ge => ">=",
        BinOpKind::And => "&&",
        BinOpKind::Or => "||",
    }
}

fn format_binop_child_with_precedence(
    parent_op: BinOpKind,
    child: &Expr,
    right: bool,
    ctx: &mut FormatCtx,
) -> String {
    let rendered = format_expr_with_ctx(child, ctx);
    let Some((child_op, _, _)) = child.as_binop() else {
        return rendered;
    };

    let precedence = |op| match op {
        BinOpKind::Or => 0,
        BinOpKind::And => 1,
        BinOpKind::Eq | BinOpKind::Ne => 2,
        BinOpKind::Lt | BinOpKind::Le | BinOpKind::Gt | BinOpKind::Ge => 3,
        BinOpKind::Add | BinOpKind::Sub => 4,
        BinOpKind::Mul => 5,
    };
    let parent = precedence(parent_op);
    let child = precedence(child_op);
    let needs_parens = child < parent || (child == parent && (right || parent == 2 || parent == 3));

    if needs_parens {
        format!("({})", rendered)
    } else {
        rendered
    }
}

// These are business CASE domains. Physical SQL predicates remain inside
// their relation; scalar/selected Boolean projections reject SQL UNKNOWN
// before crossing that boundary. IS [NOT] NULL is itself two-valued.
fn observation_arm_domains(remaining: &Expr, guard: &Expr) -> (Expr, Expr) {
    normalizer_feedback::assert_invariant!(
        !guard.may_observe_sql_unknown(),
        "business CASE guards are two-valued"
    );
    math::builder::first_match_domains(remaining.clone(), guard)
}

fn format_case_when(branches: &[(Expr, Expr)], ctx: &mut FormatCtx) -> String {
    let business = ctx.business_inputs.is_some();
    let mut parts = vec!["CASE".to_string()];
    let scoped = !ctx.relation_scope.slots.is_empty();
    let outer_domain = ctx.relation_scope.active.clone();
    let mut remaining = match (&outer_domain, &ctx.business_evaluation_guard) {
        // Nested CASE rendering sets the relation and evaluation domains to
        // the same arm before recursively formatting either its value or guard.
        (Some(a), Some(z)) if a != z => {
            normalizer_feedback::unreachable!("nested CASE domains must be synchronized")
        }
        (Some(domain), _) | (_, Some(domain)) => domain.clone(),
        _ => math::builder::lit_bool(true),
    };
    for (guard, value) in branches {
        let (text, test) = if business {
            let (selected, next) = observation_arm_domains(&remaining, guard);
            ctx.relation_scope.active = Some(selected.clone());
            let text = ctx.with_business_evaluation_guard(&selected, |ctx| {
                business_value::format_value(value, ctx)
            });
            ctx.relation_scope.active = Some(remaining.clone());
            let test = (guard.as_bool() != Some(true)).then(|| {
                ctx.with_business_evaluation_guard(&remaining, |ctx| {
                    format_expr_with_ctx(guard, ctx)
                })
            });
            remaining = next;
            (text, test)
        } else {
            (
                format_expr_with_ctx(value, ctx),
                (guard.as_bool() != Some(true)).then(|| format_expr_with_ctx(guard, ctx)),
            )
        };
        if let Some(test) = test {
            parts.push(format!("WHEN {test} THEN {text}"));
        } else {
            parts.push(format!("ELSE {text}"));
            break;
        }
    }
    ctx.relation_scope.active = outer_domain;
    let array_index_arm = business
        && branches.len() == 2
        && branches.iter().any(|(_, value)| {
            let Some((
                RelationAggregateKind::NthValue,
                math::domains::relation::RelationExpr::Base {
                    name,
                    origin: math::domains::relation::BaseOrigin::Sequence,
                    ..
                },
                _,
                _,
            )) = value.as_relation_aggregate()
            else {
                return false;
            };
            normalizer_feedback::assert_invariant!(
                ctx.scalar_arrays.contains(name),
                "indexed array must be declared"
            );
            true
        });
    if business
        && branches.len() == 2
        && !parts.iter().any(|part| {
            part.contains("\nLET") || part.contains("THEN LET") || part.contains("ELSE LET")
        })
        && (scoped || branches[0].0.as_sym_var().is_some() || array_index_arm)
    {
        parts.push("END".into());
        return parts.join(" ");
    }
    let parts = if business {
        parts
            .into_iter()
            .map(|part| {
                if part.contains("THEN LET ") || part.starts_with("ELSE LET ") {
                    // A LET/IN block owns its own alignment and lexical scope.
                    part
                } else {
                    part.replace('\n', "\n  ")
                }
            })
            .collect::<Vec<_>>()
    } else {
        parts
    };
    format!("{}\nEND", parts.join("\n  "))
}

fn format_runtime_type_test(
    op: BinOpKind,
    left: &Expr,
    right: &Expr,
    ctx: &mut FormatCtx,
) -> Option<String> {
    if !matches!(op, BinOpKind::Eq | BinOpKind::Ne) {
        return None;
    }
    let (test, tag) = match (left.as_lit(), right.as_lit()) {
        (Some(Lit::Str(tag)), _) => (right, tag),
        (_, Some(Lit::Str(tag))) => (left, tag),
        _ => return None,
    };
    let (key, [value]) = test.as_call()? else {
        return None;
    };
    if math::func_name(key) != math::domains::source_type_guard::TYPEOF {
        return None;
    }
    // Host-visible labels are not business type identities. In particular
    // JavaScript's "object" would also match null, so do not rename it here.
    let domain = match tag.as_str() {
        "string" => "text",
        "number" => "number",
        "boolean" => "bool",
        "undefined" => "undefined",
        _ => normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFN sql:1161:14:1161:25:L",
            None,
            None,
        ),
    };
    let positive = format!("is_type({}, {domain})", format_expr_with_ctx(value, ctx));
    Some(if op == BinOpKind::Eq {
        positive
    } else {
        format!("NOT({positive})")
    })
}

fn format_lit(lit: &Lit) -> String {
    match lit {
        Lit::Int(n) => n.to_string(),
        Lit::BigInt(n) => n.to_string(),
        Lit::Str(s) => serde_json::to_string(s).expect_invariant("string literal serialization"),
        Lit::StrUnits(units) => {
            use std::fmt::Write;
            let mut quoted = String::from('"');
            for unit in units {
                write!(quoted, "\\u{unit:04X}").expect_invariant("write into string");
            }
            quoted.push('"');
            quoted
        }
        Lit::Bool(b) => b.to_string(),
        Lit::Null => "null".to_string(),
        Lit::Undefined => "undefined".to_string(),
        Lit::InternedText(units) => format_lit(&Lit::from_text_units(units.clone())),
    }
}

fn format_sym_var(origin: &SymVarOrigin, ctx: &mut FormatCtx) -> String {
    match origin {
        SymVarOrigin::Parameter { name, .. } => {
            let display = ctx
                .business_inputs
                .as_ref()
                .and_then(|names| names.get(name))
                .map_or(name.as_str(), String::as_str);
            ctx.uncaptured_name("P", display)
        }
        SymVarOrigin::External {
            binding_id, path, ..
        } => {
            if let Some(root) = ctx
                .business_states
                .get(binding_id)
                .or_else(|| ctx.business_acquisitions.get(binding_id))
            {
                let root = ctx.uncaptured_name("E", root);
                return std::iter::once(root.as_str())
                    .chain(path.iter().map(String::as_str))
                    .collect::<Vec<_>>()
                    .join(".");
            }
            let n = if ctx.business_inputs.is_some() {
                ctx.e_slot(*binding_id)
                    .expect_invariant("PERS invariant: unbound receipt or acquisition")
                    as u64
            } else {
                *binding_id
            };
            if path.is_empty() {
                format!("$e_{}", n)
            } else {
                format!("$e_{}.{}", n, path.join("."))
            }
        }
        SymVarOrigin::Temporal { binding_id, .. } => {
            if ctx.business_inputs.is_none() {
                return format!("$t_{binding_id}");
            }
            // Publication may only refer to a certified lexical binding.
            let slot = ctx.published_temporal_slot(binding_id);
            ctx.relation_slot(slot)
        }
    }
}
