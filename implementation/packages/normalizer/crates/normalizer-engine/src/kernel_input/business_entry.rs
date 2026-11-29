//! Source-level entry identity and bindings for the business PERS document.
use super::{ExecutionResult, Loaded, Result};
use math::{Expr, SymVarOrigin};
use normalizer_ir::carrier::{EntryContext as Data, Field, Record};
use serde_json::json;
use std::collections::BTreeMap;

pub(super) struct BusinessObservations {
    pub(super) returned: Option<String>,
    pub(super) tables: BTreeMap<String, BTreeMap<String, String>>,
    pub(super) effects: Vec<serde_json::Value>,
    pub(super) acquisitions: BTreeMap<String, serde_json::Value>,
    pub(super) throws: Vec<serde_json::Value>,
}

enum BusinessOutput {
    Pure(Expr),
    Observed(BusinessObservations),
}

#[derive(Clone, serde::Deserialize)]
#[serde(transparent)]
pub struct EntryContext(pub Data);
impl std::ops::Deref for EntryContext {
    type Target = Data;
    fn deref(&self) -> &Data {
        &self.0
    }
}
impl std::ops::DerefMut for EntryContext {
    fn deref_mut(&mut self) -> &mut Data {
        &mut self.0
    }
}

impl Loaded {
    /// Validate and execute the selected entry, then publish only complete PERS.
    pub fn render_entry(&self, entry: &str) -> Result<String> {
        let context = self
            .project
            .entry_contexts
            .get(entry)
            .ok_or_else(|| super::fail("entry not declared"))?;
        context.validate_public_bindings().map_err(super::fail)?;
        let result = self.execute_entry(entry)?;
        if context.filter_state_to_observed {
            context
                .retaining_observed_state(&result)
                .render_source(&self.project, &result)
        } else {
            context.render_source(&self.project, &result)
        }
    }
}

impl EntryContext {
    pub(super) fn is_open_reference(&self, name: &str) -> bool {
        self.open_references.contains(name)
    }

    pub(super) fn executable_return_layout(&self) -> Result<&[String]> {
        self.executable_layouts
            .get(&self.returns)
            .map(Vec::as_slice)
            .ok_or_else(|| "missing executable record result layout".into())
    }

    pub(super) fn borrowed_object_layout(
        &self,
        name: &str,
    ) -> Result<(&str, &BTreeMap<String, String>, bool)> {
        let declared = self
            .parameter_type(name)
            .ok_or("missing borrowed object binding")?;
        let native = declared.trim_end_matches('?');
        let shape = self
            .types
            .get(native)
            .ok_or("missing borrowed nominal layout")?;
        Ok((native, &shape.fields, native != declared))
    }

    pub(super) fn bound_external_location(&self, contract: &str) -> Option<&str> {
        self.bound_port_locations.get(contract).map(String::as_str)
    }

    pub(super) fn bound_state_root_domain(&self, name: &str) -> Option<&str> {
        let state = self.environment.get(name)?;
        (state.kind == "state" && !state.source.is_empty() && state.fields.is_empty())
            .then_some(state.ty.as_deref())
            .flatten()
    }

    pub(super) fn is_bound_state_array(&self, key: &str) -> bool {
        self.environment.iter().any(|(root, state)| {
            state.ty.as_deref() == Some("number[]") && super::source_state_symbol(root) == key
        })
    }

    pub(super) fn nominal_fields(&self, nominal: &str) -> Option<&BTreeMap<String, String>> {
        self.types.get(nominal).map(|shapes| &shapes.fields)
    }

    fn retaining_observed_state(&self, result: &ExecutionResult) -> Self {
        let mut context = self.clone();
        context.environment.retain(|name, _| {
            result
                .source_state_bindings
                .values()
                .any(|observed| observed == name)
        });
        context
    }

    // Native source constructs this identity and dense parameter positions
    // from its selected AST. Only the adapter accepts supplied values.
    fn validate_public_bindings(&self) -> Result<()> {
        let (source, target) = self
            .function
            .split_once('#')
            .ok_or("missing business entry identity")?;
        if source.contains('\\')
            || source
                .split('/')
                .any(|part| part.is_empty() || matches!(part, "." | ".."))
            || target.is_empty()
            || target.contains('#')
            || self.function.chars().any(char::is_control)
        {
            return Err(
                "business entry needs an unambiguous project-relative source path and invocation"
                    .into(),
            );
        }
        let mut positions: Vec<_> = self.parameters.values().map(|p| p.position).collect();
        positions.sort_unstable();
        if !positions.into_iter().eq(0..self.parameters.len()) {
            return Err("invalid business parameter positions".into());
        }
        Ok(())
    }

    pub(super) fn return_type(&self) -> &str {
        &self.returns
    }

    pub(super) fn parameter_type(&self, name: &str) -> Option<&str> {
        self.parameters.get(name).map(|p| p.ty.as_str())
    }

    pub(super) fn state_field(&self, root: &str, fields: &[String]) -> Result<&str> {
        if fields.is_empty() {
            let state = self.environment.get(root).ok_or("undeclared state root")?;
            return match state.ty.as_deref() {
                Some(ty)
                    if state.kind == "state"
                        && !state.source.is_empty()
                        && state.fields.is_empty()
                        && !self.types.contains_key(ty.trim_end_matches('?')) =>
                {
                    Ok(ty)
                }
                _ => Err("state path requires a scalar root or field".into()),
            };
        }
        let leaf = self
            .state_shape_at(root, fields)?
            .ok_or("expected a scalar state field")?;
        if self.types.contains_key(leaf.trim_end_matches('?')) {
            return Err("expected a scalar state field".into());
        }
        Ok(leaf)
    }

    // None means an inline record. A named (potentially nullable) record
    // can instead be a typed leaf without recursively unfolding its shape.
    fn state_shape_at(&self, root: &str, fields: &[String]) -> Result<Option<&str>> {
        let state = self.environment.get(root).ok_or("undeclared state root")?;
        if state.kind != "state" || state.source.is_empty() {
            return Err("invalid state source".into());
        }
        if state.fields.is_empty() {
            let domain = state.ty.as_deref().ok_or("undeclared state field")?;
            return self
                .declared_field_type(domain, fields.iter().map(String::as_str))
                .map(Some)
                .ok_or_else(|| "undeclared state field".into());
        }
        let mut members = &state.fields;
        for (i, name) in fields.iter().enumerate() {
            match members.get(name).ok_or("undeclared state field")? {
                Field::Record(record) => members = record,
                Field::Leaf(ty) if i + 1 == fields.len() => return Ok(Some(ty.as_str())),
                Field::Leaf(ty) => {
                    if !self.types.contains_key(ty.trim_end_matches('?')) {
                        return Err("scalar field has no members".into());
                    }
                    return self
                        .declared_field_type(ty, fields[i + 1..].iter().map(String::as_str))
                        .map(Some)
                        .ok_or_else(|| "undeclared state field".into());
                }
            }
        }
        Ok(None)
    }

    pub(super) fn validate_ir_signature(
        &self,
        signature: &normalizer_ir::executable::Signature<super::Ty>,
    ) -> Result<()> {
        for parameter in &signature.parameters {
            let (_, domain) = self.binding(&parameter.name)?;
            if !self.matches_adapter_domain(&parameter.ty, domain) {
                return Err(format!(
                    "adapter parameter {} disagrees with its declared domain {domain}",
                    parameter.name,
                )
                .into());
            }
        }
        if !self.matches_adapter_domain(&signature.returns, &self.returns) {
            return Err(format!(
                "adapter result disagrees with declared domain {}",
                self.returns
            )
            .into());
        }
        Ok(())
    }

    pub(super) fn ir_relation_input(&self, name: &str, primitive: &str) -> bool {
        let mut path = name.strip_prefix("$host.").unwrap_or(name).split('.');
        let Some(domain) = path
            .next()
            .and_then(|name| self.binding(name).ok().map(|(_, ty)| ty))
        else {
            return false;
        };
        self.declared_field_type(domain, path)
            .is_some_and(|domain| match primitive {
                "integer" => domain == "number",
                "boolean" => domain == "bool",
                "text" | "text?" => matches!(domain, "text" | "text?"),
                _ => false,
            })
    }

    fn matches_adapter_domain(&self, ty: &super::Ty, domain: &str) -> bool {
        use super::Ty;
        match ty {
            Ty::Unit => domain == "void",
            Ty::Integer | Ty::Decimal => domain == "number",
            Ty::Bool => domain == "bool",
            Ty::CalendarDate => domain == "date",
            Ty::Text => matches!(domain, "text" | "text?"),
            Ty::UnknownInput => domain == "unknown",
            Ty::OrderedTextMap => domain == "map<text,text>",
            Ty::Seq(item) | Ty::Vector(item) => domain
                .trim_end_matches('?')
                .strip_suffix("[]")
                .is_some_and(|item_domain| self.matches_adapter_domain(item, item_domain)),
            Ty::Record(fields) => self.types.get(domain).is_some_and(|record| {
                record.fields.len() == fields.len()
                    && fields.iter().all(|(name, ty)| {
                        record
                            .fields
                            .get(name)
                            .is_some_and(|domain| self.matches_adapter_domain(ty, domain))
                    })
            }),
            Ty::Ref => self.types.contains_key(domain.trim_end_matches('?')),
            Ty::Task(_) | Ty::LocalRelation | Ty::LocalTextMap => false,
        }
    }

    pub(super) fn binding(&self, name: &str) -> Result<(String, &str)> {
        let Some(path) = self.bindings.get(name) else {
            let parameter = self
                .parameters
                .get(name)
                .ok_or_else(|| format!("undeclared input {name}"))?;
            return Ok((self.qualified("P", name), &parameter.ty));
        };
        let ty = self.state_field(&path.root, &path.fields)?;
        Ok((
            format!(
                "{}.{}",
                self.qualified("E", &path.root),
                path.fields.join(".")
            ),
            ty,
        ))
    }

    fn declared_field_type<'a, 'path>(
        &'a self,
        mut ty: &'a str,
        path: impl Iterator<Item = &'path str>,
    ) -> Option<&'a str> {
        for name in path {
            ty = self.types.get(ty.trim_end_matches('?'))?.fields.get(name)?;
        }
        Some(ty)
    }

    fn has_field<'a>(&'a self, ty: &'a str, path: impl Iterator<Item = &'a str>) -> bool {
        self.declared_field_type(ty, path).is_some()
    }

    pub(super) fn qualified(&self, kind: &str, name: &str) -> String {
        if self.parameters.contains_key(name) && self.environment.contains_key(name) {
            format!("{kind}.{name}")
        } else {
            name.into()
        }
    }

    pub(super) fn external_type(&self, port: &str) -> Result<(&str, super::Ty)> {
        let name = self
            .external_results
            .get(port)
            .ok_or("missing business return type for port")?;
        fn resolve(
            context: &EntryContext,
            name: &str,
            seen: &mut std::collections::BTreeSet<String>,
        ) -> Result<super::Ty> {
            use super::Ty;
            if let Some(item) = name.strip_suffix("[]") {
                return Ok(Ty::Vector(Box::new(resolve(context, item, seen)?)));
            }
            match name {
                "bool" => Ok(Ty::Bool),
                "text" => Ok(Ty::Text),
                "number" => Ok(Ty::Integer),
                "void" => Ok(Ty::Unit),
                _ => {
                    let record = context
                        .types
                        .get(name)
                        .ok_or("missing external type declaration")?;
                    if !seen.insert(name.to_owned()) {
                        return Err("recursive external value type".into());
                    }
                    let fields = record
                        .fields
                        .iter()
                        .map(|(key, ty)| Ok((key.clone(), resolve(context, ty, seen)?)))
                        .collect::<Result<_>>()?;
                    seen.remove(name);
                    Ok(Ty::Record(fields))
                }
            }
        }
        Ok((name, resolve(self, name, &mut Default::default())?))
    }

    pub(super) fn captured_parameters(&self) -> BTreeMap<String, String> {
        self.parameters
            .keys()
            .map(|name| (super::host_input_symbol(name), name.clone()))
            .collect()
    }

    pub(super) fn host_names(&self) -> BTreeMap<String, String> {
        self.parameters
            .keys()
            .map(|name| (super::host_input_symbol(name), self.qualified("P", name)))
            .collect()
    }

    pub(super) fn source_parameter_path(&self, name: &str) -> Option<String> {
        let (root, tail) = name.split_once('.')?;
        let source_type = self.parameter_type(root)?.trim_end_matches('?');
        self.has_field(source_type, tail.split('.'))
            .then(|| format!("{}.{tail}", self.qualified("P", root)))
    }

    pub(super) fn source_parameter_field_type(&self, root: &str, field: &str) -> Option<&str> {
        let mut path = root.split('.');
        let parameter = self.parameter_type(path.next()?)?;
        self.declared_field_type(parameter, path.chain(std::iter::once(field)))
    }

    pub(super) fn source_identity_names(&self, result: &ExecutionResult) -> BTreeMap<i64, String> {
        result
            .source_identity_parameters
            .iter()
            .filter_map(|(id, root)| {
                let (parameter, fields) = root
                    .split_once('.')
                    .map_or((root.as_str(), None), |(name, fields)| (name, Some(fields)));
                let ty = self.parameter_type(parameter)?;
                let ty = match fields {
                    Some(fields) => self.declared_field_type(ty, fields.split('.'))?,
                    None => ty,
                };
                let ty = ty.trim_end_matches('?');
                // Keep root integer-array aliases as well as declared nested
                // record paths. Nested array identity is a separate contract.
                if !self.types.contains_key(ty) && !(fields.is_none() && ty == "number[]") {
                    return None;
                }
                let public_root = self.qualified("P", parameter);
                let display = fields.map_or_else(
                    || public_root.clone(),
                    |tail| format!("{public_root}.{tail}"),
                );
                Some((*id, display))
            })
            .chain(
                result
                    .source_identity_states
                    .iter()
                    .filter_map(|(id, (binding, path))| {
                        let root = result
                            .source_state_bindings
                            .get(binding)
                            .expect("invariant: observed state identity lost its source binding");
                        let layout = self
                            .state_shape_at(root, path)
                            .expect("invariant: observed state identity lost its declared path");
                        if layout
                            .is_some_and(|ty| !self.types.contains_key(ty.trim_end_matches('?')))
                        {
                            return None;
                        }
                        let public = self.qualified("E", root);
                        let display = if path.is_empty() {
                            public
                        } else {
                            format!("{public}.{}", path.join("."))
                        };
                        Some((*id, display))
                    }),
            )
            .collect()
    }

    pub(super) fn source_identity_keys(
        &self,
        result: &ExecutionResult,
        names: &BTreeMap<i64, String>,
    ) -> BTreeMap<i64, math::HeapBindingIdentity> {
        names
            .keys()
            .map(|&id| {
                let identity = if let Some((binding, path)) = result.source_identity_states.get(&id)
                {
                    let mut fields = vec![result.source_state_bindings[binding].clone()];
                    fields.extend(path.iter().cloned());
                    math::HeapBindingIdentity::EntrySnapshot(fields)
                } else {
                    math::HeapBindingIdentity::Parameter(
                        result.source_identity_parameters[&id]
                            .split('.')
                            .map(str::to_owned)
                            .collect(),
                    )
                };
                (id, identity)
            })
            .collect()
    }

    pub(super) fn source_state_path(&self, root: &str, path: &[String]) -> bool {
        self.state_shape_at(root, path).is_ok()
    }

    pub(super) fn state_name(&self, path: &[String]) -> Result<String> {
        let (root, fields) = path.split_first().ok_or("missing target")?;
        if fields.is_empty() {
            return Ok(self.qualified("E", root));
        }
        self.state_field(root, fields)?;
        Ok(format!(
            "{}.{}",
            self.qualified("E", root),
            fields.join(".")
        ))
    }

    pub(super) fn has_record_array_field(&self, name: &str, field: &str, ty: &str) -> bool {
        self.parameter_type(name)
            .and_then(|domain| domain.strip_suffix("[]"))
            .and_then(|record| self.declared_field_type(record, field.split('.')))
            .is_some_and(|domain| domain == ty)
    }

    pub(super) fn record_array_symbols(&self) -> std::collections::BTreeSet<String> {
        self.parameters
            .iter()
            .filter_map(|(name, param)| {
                self.types
                    .contains_key(param.ty.strip_suffix("[]")?)
                    .then(|| name.clone())
            })
            .collect()
    }

    pub(super) fn scalar_array_symbols(&self) -> std::collections::BTreeSet<String> {
        let mut arrays = self
            .parameters
            .iter()
            .filter(|(_, p)| matches!(p.ty.as_str(), "number[]" | "number[]?"))
            .map(|(name, _)| name.clone())
            .collect::<std::collections::BTreeSet<_>>();
        arrays.extend(
            self.environment
                .iter()
                .filter(|(_, state)| state.ty.as_deref() == Some("number[]"))
                .map(|(name, _)| super::source_state_symbol(name)),
        );
        arrays
    }

    fn add_initial_state_names(&self, names: &mut BTreeMap<String, String>) {
        for (root, state) in &self.environment {
            if state
                .ty
                .as_deref()
                .is_some_and(|ty| matches!(ty, "number" | "bool" | "text" | "number[]"))
            {
                names.insert(super::source_state_symbol(root), self.qualified("E", root));
            }
        }
    }

    pub(super) fn acquired_state_path(
        &self,
        result: &ExecutionResult,
        id: u64,
        path: &[String],
    ) -> Option<String> {
        let root = result.source_state_bindings.get(&id)?;
        let label = self.qualified("E", root);
        Some(
            std::iter::once(label.as_str())
                .chain(path.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join("."),
        )
    }

    pub(super) fn publish_temporals(
        &self,
        result: &ExecutionResult,
        returned: Option<&Expr>,
        names: &BTreeMap<String, String>,
        acquired_path: impl Fn(u64, &[String]) -> Option<String>,
    ) -> Result<super::temporal_graph::Publication> {
        let domains = self
            .parameters
            .iter()
            .map(|(n, p)| (n.clone(), p.ty.clone()))
            .collect();
        use super::realtime_state::{Acquisition, EffectOperation};
        let table_available = |source: &str, snapshot, active: &Expr| {
            result.realtime_effects.events().iter().any(|event| {
                matches!(&event.operation, EffectOperation::Acquire {
                    acquisition: Acquisition::Sql { source: acquired, .. }, binding_id
                } if *binding_id == snapshot && acquired == source)
                    && math::builder::path_implies(active, &event.guard)
            })
        };
        super::temporal_graph::publish(
            &result.temporal_definitions,
            returned,
            &self.scalar_array_symbols(),
            &domains,
            names,
            acquired_path,
            &result.source_tables,
            table_available,
        )
    }

    fn certifies_composite_return(&self, typed: &super::Ty) -> bool {
        (*typed == super::Ty::Vector(Box::new(super::Ty::Integer)) && self.returns == "number[]")
            || (*typed == super::Ty::OrderedTextMap && self.returns == "map<text,text>")
    }

    fn render_source(&self, project: &super::Project, result: &ExecutionResult) -> Result<String> {
        let events = result.realtime_effects.events();
        let certified_composite_return =
            self.certifies_composite_return(&result.entry_signature.returns);
        let has_temporals = !result.temporal_definitions.is_empty();
        let total_return = if events.is_empty() || has_temporals {
            result.terminal.total_return_value()
        } else {
            None
        };
        if events.is_empty() {
            if let Some(returned) = total_return {
                return self.render_output(
                    BusinessOutput::Pure(returned.clone()),
                    result,
                    certified_composite_return,
                );
            }
        }
        let mut names = self.host_names();
        self.add_initial_state_names(&mut names);
        for name in result.entry_signature.parameter_names() {
            names.insert(name.to_owned(), self.binding(name)?.0);
        }
        let observations = super::business_event::observations(project, self, result, names)?;
        self.render_output(
            BusinessOutput::Observed(observations),
            result,
            certified_composite_return,
        )
    }

    fn render_output(
        &self,
        output: BusinessOutput,
        result: &ExecutionResult,
        certified_composite_return: bool,
    ) -> Result<String> {
        let mut names = BTreeMap::new();
        for name in result.entry_signature.parameter_names() {
            names.insert(name.to_owned(), self.binding(name)?.0);
        }
        for name in self.parameters.keys() {
            names.insert(super::host_input_symbol(name), self.qualified("P", name));
        }
        self.add_initial_state_names(&mut names);
        let states = result
            .source_state_bindings
            .iter()
            .map(|(id, root)| (*id, self.qualified("E", root)))
            .collect::<BTreeMap<_, _>>();
        let arrays = self.scalar_array_symbols();
        let nested_arrays = self
            .parameters
            .iter()
            .filter(|(_, param)| param.ty == "number[][]")
            .map(|(name, _)| name.clone())
            .collect::<std::collections::BTreeSet<_>>();
        let record_inputs = self
            .parameters
            .iter()
            .filter_map(|(name, p)| {
                let record = self.types.get(p.ty.strip_suffix("[]")?)?;
                let paths = record
                    .fields
                    .iter()
                    .flat_map(|(member, ty)| {
                        // A full materialized eager projection may display its
                        // original two-segment field path in a pure aggregate.
                        // Only the declared record field can supply that binder.
                        let nested = self.types.get(ty.trim_end_matches('?'));
                        std::iter::once(member.clone()).chain(nested.into_iter().flat_map(
                            move |decl| {
                                decl.fields
                                    .keys()
                                    .map(move |leaf| format!("{member}.{leaf}"))
                            },
                        ))
                    })
                    .collect::<std::collections::BTreeSet<_>>();
                Some((name.clone(), paths))
            })
            .collect::<BTreeMap<_, _>>();
        let identities = self.source_identity_names(result);
        let heap_keys = self.source_identity_keys(result, &identities);
        let publication = match &output {
            BusinessOutput::Pure(returned) if !result.temporal_definitions.is_empty() => {
                let returned = if let Some(fields) = &result.source_record_return {
                    math::builder::array_lit(
                        fields
                            .iter()
                            .map(|(_, expression)| expression.clone())
                            .collect(),
                    )
                } else {
                    returned.clone()
                };
                self.publish_temporals(result, Some(&returned), &names, |id, path| {
                    self.acquired_state_path(result, id, path)
                })?
            }
            _ => super::temporal_graph::Publication::default(),
        };
        let definition_names = &publication.aliases;
        let render_value = |expression: &Expr,
                            record_fields: Option<&[(String, Expr)]>|
         -> Result<String> {
            if !result.temporal_definitions.is_empty() {
                super::temporal_graph::validate_reads(expression, &result.temporal_definitions)?;
            }
            let mut closed = true;
            let mut scalar_element = false;
            let mut index_bindings = std::collections::BTreeSet::new();
            let mut record_rows = BTreeMap::<String, std::collections::BTreeSet<String>>::new();
            let mut correlated = std::collections::BTreeSet::new();
            expression.walk(&mut |node| {
                if let Some((kind, relation, select, _)) = node.as_relation_aggregate() {
                    use super::business_relation::{correlated_array_relation, relation_base};
                    use math::RelationAggregateKind::Sum;
                    if kind == Sum {
                        if let crate::kernel_input::RelationExpr::Join { left, right, .. } =
                            relation
                        {
                            for (table, alias) in [left, right] {
                                if let Some(columns) = result.source_tables.get(&table.name) {
                                    record_rows
                                        .entry(alias.clone())
                                        .or_default()
                                        .extend(columns.keys().cloned());
                                }
                            }
                        }
                        if let (Some((source, group)), Some((Sum, inner, _, _))) = (
                            relation_base(relation),
                            select.and_then(Expr::as_relation_aggregate),
                        ) {
                            if nested_arrays.contains(source) {
                                if let Some((from, element)) = correlated_array_relation(inner) {
                                    if from == group && group != element {
                                        correlated.insert((group.into(), element.into()));
                                    }
                                }
                            }
                        }
                    }
                    if let Some((_, alias)) =
                        math::domains::relation::positional::integer_domain(relation)
                    {
                        index_bindings.insert(alias.to_owned());
                    }
                    scalar_element |=
                        super::business_relation::is_scalar_array_relation(relation, &arrays);
                    // DISTINCT changes row multiplicity, not the source
                    // of the aggregate's lexically bound row fields.
                    let binding = match relation {
                        crate::kernel_input::RelationExpr::Distinct(input) => input.as_ref(),
                        source => source,
                    };
                    if let Some((name, alias)) = super::business_relation::relation_base(binding) {
                        if let Some(fields) = record_inputs.get(name) {
                            record_rows
                                .entry(alias.into())
                                .or_default()
                                .extend(fields.iter().cloned());
                        }
                    }
                }
            });
            let mut inputs = names.clone();
            expression.walk(&mut |node| {
                closed &= match node.as_sym_var() {
                    Some(SymVarOrigin::Parameter { name, .. }) => {
                        if let Some(display) = self.source_parameter_path(name) {
                            inputs.insert(name.clone(), display);
                        }
                        inputs.contains_key(name)
                    }
                    Some(SymVarOrigin::External { binding_id, path, .. }) => {
                        result.source_state_bindings.get(binding_id)
                            .is_some_and(|root| self.source_state_path(root, path))
                    }
                    Some(SymVarOrigin::Temporal { .. }) => super::temporal_definition_id(node)
                        .is_some_and(|id| definition_names.contains_key(&id)),
                    None => super::business_relation::is_table_expression(node, &result.source_tables, &arrays, scalar_element, &nested_arrays, &correlated, &record_inputs, &record_rows)
                        || node.as_relation_aggregate().is_some_and(|(_, relation, _, _)|
                            math::domains::relation::positional::integer_domain(relation).is_some())
                        || node.as_row_value().is_some_and(|alias| index_bindings.contains(alias))
                        || math::domains::relation::positional::range_bounds(node).is_some()
                        || math::domains::relation::positional::minimum_bounds(node).is_some()
                        || math::domains::relation::positional::field_projection(node).is_some_and(|(source, _, field, ty)|
                            self.has_record_array_field(source, field,
                                if ty == math::Primitive::Boolean { "bool" } else { "number" }))
                        || ((certified_composite_return || record_fields.is_some()) && node.as_array_lit().is_some())
                        || (certified_composite_return && self.returns == "map<text,text>"
                            && math::domains::composite::ordered_text_map_entries(node).is_some())
                        || super::record_choice_projection(node).is_some()
                        || node.as_heap_ref().is_some_and(|id| identities.contains_key(&id))
                        || node.as_lit().is_some() || node.as_binop().is_some() || node.as_unary_op().is_some()
                        || node.as_case_when().is_some() || math::domains::decimal::is_decimal(node)
                        || math::domains::integer_quotient::is_quotient(node)
                        || math::domains::composite::vector_length_input(node)
                            .and_then(math::domains::composite::input_name).is_some_and(|name| arrays.contains(name))
                        || math::domains::composite::input_name(node).is_some_and(|name| arrays.contains(name))
                        || node.as_call().is_some_and(|(key, args)| match math::func_name(key).as_str() {
                            math::domains::text::DEFAULT_IF_BLANK_KEY | math::domains::text::TRIM_KEY => true,
                            math::domains::source_type_guard::TYPEOF | math::domains::source_type_guard::TEXT_PROJECTION =>
                                matches!(args, [value] if matches!(value.as_sym_var(),
                                    Some(SymVarOrigin::Parameter { name, primitive_type })
                                    if (primitive_type == "opaque_reference" || math::domains::source_type_guard::is_native_unknown_parameter(value))
                                         && self.parameter_type(name) == Some("unknown"))),
                            _ => false,
                        }),
                }
            });
            if !closed {
                return Err(
                    "[NORM-BUSINESS-EXPRESSION] expression has an unsupported operation or input"
                        .into(),
                );
            }
            // The boundary checks both identity and definition references
            // before passing their stable identities to the typed normalizer.
            let mut ctx = crate::FormatCtx::for_business(
                inputs,
                states.clone(),
                &result.source_state_bindings,
            );
            ctx.set_captured_parameters(self.captured_parameters());
            let expression = if expression.has_heap_ref()
                || !definition_names.is_empty()
                || !states.is_empty()
                || !result.acquired_lengths.is_empty()
            {
                let public = crate::canonical_names::CanonicalNames {
                    heap: &heap_keys,
                    captured: ctx.captured_parameters(),
                    completion_classes: None,
                    external: (!states.is_empty()).then_some(ctx.observation_identities()),
                    total_temporals: Some(&publication.total),
                    acquired_lengths: Some(&result.acquired_lengths),
                    temporals: (!definition_names.is_empty()).then_some(definition_names),
                };
                math::try_normalize_with(expression.clone(), &public)
                    .map_err(|error| format!("[NORM-ANALYSIS-INCOMPLETE] {error}"))?
            } else {
                expression.clone()
            };
            let expression = if record_fields.is_none() && self.returns == "bool" {
                math::normalize::compact_total_input_boolean_value(
                    expression,
                    &math::DefaultSortContext,
                )
            } else {
                expression
            };
            if !result.temporal_definitions.is_empty() {
                super::temporal_graph::validate_reads(&expression, &result.temporal_definitions)?;
            }
            ctx.set_temporal_names(definition_names.clone());
            ctx.set_relation_slots(publication.slots.clone());
            ctx.set_total_temporals(publication.total.clone());
            ctx.set_scalar_arrays(arrays.clone());
            ctx.declare_nullable_columns(&result.source_tables);
            ctx.set_nested_arrays(nested_arrays.clone());
            ctx.set_record_arrays(record_inputs.keys().cloned().collect());
            ctx.set_business_identities(identities.clone(), heap_keys.clone());
            Ok(if let Some(fields) = record_fields {
                crate::formatting::sql::business_value::format_record(&expression, fields, &mut ctx)
            } else {
                crate::formatting::sql::business_value::format_value(&expression, &mut ctx)
            })
        };

        let value = match &output {
            BusinessOutput::Observed(observations) => observations.returned.clone(),
            BusinessOutput::Pure(returned) => {
                Some(if let Some(record) = &result.source_record_return {
                    self.types
                        .get(&self.returns)
                        .ok_or("result record type is undeclared")?;
                    let aggregate = math::builder::array_lit(
                        record.iter().map(|(_, value)| value.clone()).collect(),
                    );
                    render_value(&aggregate, Some(record))?
                } else if self.returns == "void" {
                    if !returned.is_null() {
                        return Err("non-void return for void entry".into());
                    }
                    "void".into()
                } else {
                    render_value(returned, None)?
                })
            }
        };
        let observations = match &output {
            BusinessOutput::Observed(observations) => Some(observations),
            BusinessOutput::Pure(_) => None,
        };
        let mut doc = json!({"schema": super::kernel_result::PERS_SCHEMA, "entry": {"function": self.function, "returns": self.returns},
            "P": {"parameters": self.parameters}});
        if let Some(value) = value {
            doc["R"] = json!(value);
        }
        if !self.environment.is_empty() {
            let environment = self.environment.iter().map(|(name, state)| {
                let rendered = match state.ty.as_ref().and_then(|ty| self.types.get(ty)) {
                    // The public root is a record, not a second named value
                    // declaration. Do not expand named nested/recursive leaves.
                    Some(record) if state.fields.is_empty() =>
                        json!({"kind": state.kind, "source": state.source, "fields": record.fields}),
                    _ => json!(state),
                };
                (name, rendered)
            }).collect::<BTreeMap<_, _>>();
            doc["E"] = json!(environment);
        }
        let tables = observations
            .map(|o| &o.tables)
            .unwrap_or(&result.source_tables);
        for (table, columns) in tables {
            if self.environment.contains_key(table) {
                return Err(format!(
                    "[NORM-BUSINESS-IDENTITY] state and table share the E name {table}"
                ));
            }
            doc["E"][table] = json!({"kind":"table", "source":table, "columns":columns});
        }
        if let Some(observations) = observations {
            for (identity, acquisition) in &observations.acquisitions {
                if doc["E"].get(identity).is_some() {
                    return Err(format!(
                        "[NORM-BUSINESS-IDENTITY] acquired value shadows an E name {identity}"
                    ));
                }
                doc["E"][identity] = acquisition.clone();
            }
            if !observations.effects.is_empty() {
                doc["S"] = json!(observations.effects);
            }
            if !observations.throws.is_empty() {
                doc["throws"] = json!(observations.throws);
            }
        }
        // Named types remain only where referenced by the emitted PERS.
        // The internal root type stays available for typed lookup and identity.
        let definitions = self.published_types(&doc);
        if !definitions.is_empty() {
            doc["types"] = json!(definitions);
        }
        serde_yaml::to_string(&doc).map_err(|e| e.to_string())
    }

    fn published_types(&self, doc: &serde_json::Value) -> BTreeMap<String, &Record> {
        fn field_types(node: &serde_json::Value, pending: &mut Vec<String>) {
            if let Some(leaf) = node.as_str() {
                pending.push(leaf.to_owned());
            } else if let Some(fields) = node.as_object() {
                for field in fields.values() {
                    field_types(field, pending);
                }
            }
        }

        let mut pending = vec![self.returns.clone()];
        pending.extend(self.parameters.values().map(|p| p.ty.clone()));
        if let Some(environment) = doc["E"].as_object() {
            for state in environment.values() {
                for key in ["type", "fields", "columns"] {
                    field_types(&state[key], &mut pending);
                }
            }
        }
        if let Some(effects) = doc["S"].as_array() {
            for operation in effects {
                field_types(&operation["call"]["returns"], &mut pending);
            }
        }
        let mut published = BTreeMap::new();
        while let Some(domain) = pending.pop() {
            let ty = domain.trim_end_matches('?').trim_end_matches("[]");
            if let Some(record) = self.types.get(ty) {
                if !published.contains_key(ty) {
                    published.insert(ty.to_owned(), record);
                    pending.extend(record.fields.values().cloned());
                }
            }
        }
        published
    }
}
