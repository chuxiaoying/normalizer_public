//! Source-level entry identity and bindings for the business PERS document.
use super::{need, ExecutionResult, Loaded, Result};
use math::{domains::relation::BaseOrigin, Expr, SymVarOrigin};
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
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

impl math::SortContext for EntryContext {
    fn is_total_boolean_parameter_projection(&self, name: &str) -> bool {
        let Some((root, fields)) = name.split_once('.') else {
            return false;
        };
        if self.is_open_reference(root) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:43:41", None, None)
        }
        let Some(mut ty) = self.parameter_type(root) else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:46:59", None, None)
        };
        for field in fields.split('.') {
            let Some(next) = self
                .types
                .get(ty)
                .and_then(|record| record.fields.get(field))
            else {
                return false;
            };
            ty = next;
        }
        ty == "bool"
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
        let result = self.execute_entry(entry, context)?;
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
    pub(super) fn uses_total_boolean_projection(&self, value: &Expr) -> bool {
        let mut found = false;
        value.walk_pruned(&mut |term| {
            if let Some(SymVarOrigin::Parameter {
                name,
                primitive_type,
            }) = term.as_sym_var()
            {
                found |= primitive_type == "boolean"
                    && math::SortContext::is_total_boolean_parameter_projection(self, name);
            }
            !found
        });
        found
    }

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
        ({
            normalizer_feedback::expect_condition(
                (!state.source.is_empty()),
                true,
                "unobserved condition R310",
            );
            state.fields.is_empty()
        })
        .then_some(state.ty.as_deref())
        .flatten()
    }

    pub(super) fn nominal_state_root(&self, root: &str, fields: &[String]) -> bool {
        fields.is_empty()
            && self
                .bound_state_root_domain(root)
                .is_some_and(|domain| self.nominal_fields(domain).is_some())
    }

    pub(super) fn reference_state_root_domain(&self, root: &str) -> Option<&str> {
        self.bound_state_root_domain(root)
            .filter(|domain| *domain == "number[]" || self.nominal_fields(domain).is_some())
    }

    pub(super) fn dense_state_number(&self, root: &str) -> bool {
        self.dense_state_numbers || self.environment[root].exact_decimal
    }

    pub(super) fn nested_inline_state(&self, root: &str) -> Option<&BTreeMap<String, Field>> {
        if !self.dense_state_numbers {
            return None;
        }
        let fields = &self.environment.get(root)?.fields;
        (fields.values().any(|field| matches!(field, Field::Record(_)))
            || (({ normalizer_feedback::expect_condition(!fields.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:150:17"); true }) && self.nominal_fields(&self.returns).is_some()))
        .then_some(fields)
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

    // Keep source locator diagnostics distinct from positions assigned by the
    // source adapters rather than supplied by source programs.
    fn validate_public_bindings(&self) -> Result<()> {
        let (source, target) = self
            .function
            .split_once('#')
            .ok_or("missing business entry identity")?;
        {
            normalizer_feedback::expect_condition(
                (source.contains('\\')),
                false,
                "unobserved condition R312",
            );
            normalizer_feedback::expect_condition(
                (source.split('/').any(|part| {
                    normalizer_feedback::expect_condition(
                        (part.is_empty()),
                        false,
                        "unobserved condition R316",
                    );
                    matches!(part, "." | "..")
                })),
                false,
                "unobserved condition R314",
            );
            normalizer_feedback::expect_condition(
                (target.is_empty()),
                false,
                "unobserved condition R318",
            );
            normalizer_feedback::expect_condition(
                (target.contains('#')),
                false,
                "unobserved condition R320",
            );
        }
        // Control characters are not rejected by either locator rule set; the
        // kernel still refuses them before rendering a source path.
        if self.function.chars().any(char::is_control) {
            return Err(
                "business entry needs an unambiguous project-relative source path and invocation"
                    .into(),
            );
        }
        let mut positions: Vec<_> = self.parameters.values().map(|p| p.position).collect();
        positions.sort_unstable();
        normalizer_feedback::assert_invariant!(
            positions.into_iter().eq(0..self.parameters.len()),
            "the source adapters assign contiguous business parameter positions"
        );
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
                    if ({ normalizer_feedback::expect_condition({ normalizer_feedback::expect_condition(!state.source.is_empty(), true, "unobserved condition R322"); normalizer_feedback::expect_condition(state.fields.is_empty(), true, "unobserved condition R324"); !self.types.contains_key(ty.trim_end_matches('?')) }, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:226:24"); true }) =>
                {
                    Ok(ty)
                }
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:230:22", None, None),
            };
        }
        let leaf = self
            .state_shape_at(root, fields)?
            .ok_or("expected a scalar state field")?;
        if self.types.contains_key(leaf.trim_end_matches('?')) {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/business_entry.rs:171:12",
                None,
                None,
            )
        }
        Ok(leaf)
    }

    // None means an inline record. A named (potentially nullable) record
    // can instead be a typed leaf without recursively unfolding its shape.
    pub(super) fn state_shape_at(&self, root: &str, fields: &[String]) -> Result<Option<&str>> {
        let state = self.environment.get(root).ok_or("undeclared state root")?;
        if state.source.is_empty() {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/business_entry.rs:181:12",
                None,
                None,
            )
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
                Field::Optional(field) => {
                    need(
                        ({
                            if field.optional {
                                true
                            } else {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFB business_entry:297:25:297:39:F",
                                    None,
                                    None,
                                )
                            }
                        }) && i + 1 == fields.len(),
                        "invalid optional state field path",
                    )?;
                    return Ok(Some(&field.ty));
                }
                Field::Leaf(ty) => {
                    normalizer_feedback::expect_condition(
                        (i + 1 == fields.len()),
                        true,
                        "unobserved condition R326",
                    );
                    return Ok(Some(ty.as_str()));
                }
            }
        }
        Ok(None)
    }

    pub(super) fn optional_state_domain(&self, root: &str, path: &[String]) -> Option<&str> {
        let (key, parents) = path.split_last()?;
        let mut fields = &self.environment.get(root)?.fields;
        for parent in parents {
            let Field::Record(nested) = fields.get(parent)? else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] nested state layout selected a non-record field",
                    None,
                    None,
                );
            };
            fields = nested;
        }
        match fields.get(key)? {
            Field::Optional(field)
                if ({
                    if field.optional {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB business_entry:325:39:325:53:F",
                            None,
                            None,
                        )
                    }
                }) =>
            {
                Some(&field.ty)
            }
            _ => None,
        }
    }

    fn published_field_presence(
        &self,
        expr: &Expr,
        state_bindings: &BTreeMap<u64, String>,
    ) -> bool {
        let Some((record, key)) = math::domains::composite::field_presence_operands(expr) else {
            return false;
        };
        let Some(math::Lit::Str(key)) = key.as_lit() else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] optional property presence has no literal key",
                None,
                None,
            );
        };
        match record.as_sym_var() {
            Some(SymVarOrigin::External {
                binding_id, path, ..
            }) => {
                let Some(root) = state_bindings.get(binding_id) else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] optional state field presence has no established state binding", None, None);
                };
                let mut selected = path.clone();
                selected.push(key.clone());
                self.optional_state_domain(root, &selected).is_some()
            }
            Some(SymVarOrigin::Parameter { name, .. }) => {
                let mut owner = name.split('.');
                let Some(mut domain) = owner.next().and_then(|root| self.parameter_type(root))
                else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] optional public field presence has no established parameter", None, None);
                };
                for segment in owner {
                    let Some(ty) = self
                        .types
                        .get(domain)
                        .and_then(|record| record.fields.get(segment))
                    else {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] optional public field presence descends into an unknown layout", None, None);
                    };
                    domain = ty;
                }
                self.types
                    .get(domain)
                    .is_some_and(|shape| shape.optional_fields.contains(key))
            }
            _ => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] optional field presence has an unknown symbolic origin",
                None,
                None,
            ),
        }
    }

    pub(super) fn validate_ir_signature(
        &self,
        signature: &normalizer_ir::executable::Signature<super::Ty>,
    ) -> Result<()> {
        for parameter in &signature.parameters {
            let (_, domain) = self.parameter_binding(&parameter.name)?;
            let nullable_decimal = parameter.ty == super::Ty::UnknownInput && domain == "number?";
            // A closed interface's public type arguments are known without
            // closing over the caller's implementation or exposing its fields.
            let typed_open_reference = parameter.ty == super::Ty::UnknownInput
                && self.is_open_reference(&parameter.name)
                && domain.contains('<')
                && self.types.contains_key(domain.trim_end_matches('?'));
            if !nullable_decimal
                && !typed_open_reference
                && ({
                    normalizer_feedback::expect_condition(!self.matches_adapter_domain(&parameter.ty, domain), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:269:37");
                    false
                })
            {
                raise(
                    Unexpected,
                    format_args!(
                        "adapter parameter {} disagrees with its declared domain {domain}",
                        parameter.name,
                    ),
                    None,
                    None,
                );
            }
        }
        let nullable_decimal =
            signature.returns == super::Ty::UnknownInput && self.returns == "number?";
        if !nullable_decimal
            && ({
                if !self.matches_adapter_domain(&signature.returns, &self.returns) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB business_entry:402:33:402:96:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
        {
            raise(
                Unexpected,
                format_args!(
                    "adapter result disagrees with declared domain {}",
                    self.returns
                ),
                None,
                None,
            );
        }
        Ok(())
    }

    pub(super) fn ir_relation_input(&self, name: &str, primitive: &str) -> bool {
        let mut path = name.split('.');
        let Some(domain) = path
            .next()
            .and_then(|name| self.parameter_binding(name).ok().map(|(_, ty)| ty))
        else {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/kernel_input/business_entry.rs:234:13",
                None,
                None,
            )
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
        self.matches_adapter_domain_in(ty, domain, &mut std::collections::HashSet::new())
    }

    fn matches_adapter_domain_in<'a>(
        &'a self,
        ty: &super::Ty,
        domain: &'a str,
        checked: &mut std::collections::HashSet<(
            *const normalizer_ir::executable::RecordFields,
            &'a str,
        )>,
    ) -> bool {
        use super::Ty;
        match ty {
            Ty::Unit => domain == "void",
            Ty::Undefined => domain == "undefined",
            Ty::Integer | Ty::Decimal => domain == "number",
            Ty::NullableDecimal => domain == "number?",
            Ty::Bool => domain == "bool",
            Ty::CalendarDate => domain == "date",
            Ty::Text => matches!(domain, "text" | "text?"),
            Ty::UnknownInput => domain == "unknown",
            Ty::OrderedTextMap => domain == "map<text,text>",
            Ty::Seq(item) | Ty::Vector(item) => domain
                .trim_end_matches('?')
                .strip_suffix("[]")
                .is_some_and(|item_domain| self.matches_adapter_domain_in(item, item_domain, checked)),
            Ty::Record(fields) => self.types.get(domain.trim_end_matches('?')).is_some_and(|record| {
                !checked.insert((std::sync::Arc::as_ptr(fields), domain))
                    || (({ normalizer_feedback::expect_condition(record.fields.len() == fields.len(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:326:25"); true }) && fields.iter().all(|(name, ty)| {
                        record.fields.get(name)
                            .is_some_and(|field_domain| ({ if record.optional_fields.contains(name) == fields.is_optional(name) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB business_entry:470:57:470:122:F", None, None) } })
                                && self.matches_adapter_domain_in(ty, field_domain, checked))
                    }))
            }),
            Ty::Union(alternatives) => {
                let declared: Vec<_> = domain.split(" | ").collect();
                ({ if alternatives.len() == declared.len() { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB business_entry:476:17:476:53:F", None, None) } })
                    && alternatives.iter().zip(declared).all(|(ty, domain)| {
                        self.matches_adapter_domain_in(ty, domain, checked)
                    })
            }
            Ty::Ref => self.types.contains_key(domain.trim_end_matches('?')),
            Ty::Tuple(_) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:332:29", None, None),
            Ty::Task(_) | Ty::LocalRelation | Ty::LocalTextMap => raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/business_entry.rs:273:1", None, None),
        }
    }

    pub(super) fn parameter_binding(&self, name: &str) -> Result<(String, &str)> {
        let parameter = self
            .parameters
            .get(name)
            .ok_or_else(|| format!("undeclared input {name}"))?;
        Ok((self.qualified("P", name), &parameter.ty))
    }

    pub(super) fn declared_field_type<'a, 'path>(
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

    fn state_public_root<'a>(&'a self, root: &'a str) -> &'a str {
        if !self.static_state_roots.contains(root) {
            return root;
        }
        // Static roots are internal declaration identities, not public names.
        // The observed context is already filtered before publication.
        root.rmatch_indices('.')
            .map(|(index, _)| &root[index + 1..])
            .chain(std::iter::once(root))
            .find(|&candidate| {
                !self.environment.keys().any(|other| {
                    other != root
                        && (other == candidate
                            || self.static_state_roots.contains(other)
                                && other
                                    .strip_suffix(candidate)
                                    .is_some_and(|prefix| prefix.ends_with('.')))
                })
            })
            .expect_invariant("distinct static declarations have unique full identities")
    }

    pub(super) fn qualified(&self, kind: &str, name: &str) -> String {
        let name = if kind == "E" {
            self.state_public_root(name)
        } else {
            name
        };
        // Public bindings retain their names. Qualification keeps a source
        // reference distinct from a generated receipt, acquisition or LET.
        let generated_spelling = ["$e_", "$a_", "$l_"].iter().any(|prefix| {
            name.strip_prefix(prefix).is_some_and(|suffix| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:364:60", None, None) })
        });
        if ({
            normalizer_feedback::expect_condition(generated_spelling, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:368:12");
            false
        }) || (self.parameters.contains_key(name)
            && (self.environment.contains_key(name)
                || self.static_state_roots.iter().any(|root| {
                    self.environment.contains_key(root) && self.state_public_root(root) == name
                })))
        {
            format!("{kind}.{name}")
        } else {
            name.into()
        }
    }

    pub(super) fn external_type(&self, port: &str, checked: &super::Ty) -> Result<&str> {
        let name = self
            .external_results
            .get(port)
            .ok_or("missing business return type for port")?;
        {
            normalizer_feedback::expect_condition(
                (!self.matches_adapter_domain(checked, name)),
                false,
                "unobserved condition R334",
            );
        }
        Ok(name)
    }

    pub(super) fn external_vector_field_domain(
        &self,
        port: &str,
        checked: &super::Ty,
        field: &str,
    ) -> Option<&str> {
        let element = self.external_type(port, checked).ok()?.strip_suffix("[]")?;
        self.declared_field_type(element, std::iter::once(field))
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

    pub(super) fn source_parameter_domain(&self, name: &str) -> Option<&str> {
        let mut path = name.split('.');
        self.declared_field_type(self.parameter_type(path.next()?)?, path)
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
                // Keep root array aliases as well as declared nested
                // record paths. Nested array identity is a separate contract.
                if !self.types.contains_key(ty) {
                    normalizer_feedback::expect_condition(fields.is_none(), true, "unobserved condition R336");
                    let known_array = ty == "number[]" || ty.strip_suffix("[]")
                        .is_some_and(|component| self.types.contains_key(component));
                    normalizer_feedback::expect_condition(known_array, true, "unobserved condition R338");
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
                        let root = result.source_state_bindings.get(binding).expect_invariant(
                            "invariant: observed state identity lost its source binding",
                        );
                        let layout = self.state_shape_at(root, path).expect_invariant(
                            "invariant: observed state identity lost its declared path",
                        );
                        if layout.is_some_and(|ty|
                            !self.types.contains_key(ty.trim_end_matches('?'))
                                && !(({ normalizer_feedback::expect_condition(path.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:460:38"); true }) && ty == "number[]"))
                        { raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/business_entry.rs:379:28", None, None) }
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
                    let mut fields = vec![result
                        .source_state_bindings
                        .get(binding)
                        .expect_invariant("an observed state identity retains its source binding")
                        .clone()];
                    fields.extend(path.iter().cloned());
                    math::HeapBindingIdentity::EntrySnapshot(fields)
                } else {
                    math::HeapBindingIdentity::Parameter(
                        result
                            .source_identity_parameters
                            .get(&id)
                            .expect_invariant(
                                "an observed parameter identity retains its declaration",
                            )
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
        self.state_shape_at(root, fields)?;
        Ok(format!(
            "{}.{}",
            self.qualified("E", root),
            fields.join(".")
        ))
    }

    pub(super) fn has_record_array_field(&self, name: &str, field: &str, ty: &str) -> bool {
        self.parameter_type(name)
            .and_then(|domain| domain.trim_end_matches('?').strip_suffix("[]"))
            .and_then(|record| self.declared_field_type(record, field.split('.')))
            .is_some_and(|domain| domain == ty)
    }

    fn record_input_paths(&self) -> BTreeMap<String, std::collections::BTreeSet<String>> {
        self.parameters
            .iter()
            .filter_map(|(name, p)| {
                let record = self
                    .types
                    .get(p.ty.trim_end_matches('?').strip_suffix("[]")?)?;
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
            .collect::<BTreeMap<_, _>>()
    }

    pub(super) fn record_array_symbols(&self) -> std::collections::BTreeSet<String> {
        self.parameters
            .iter()
            .filter_map(|(name, param)| {
                self.types
                    .contains_key(param.ty.trim_end_matches('?').strip_suffix("[]")?)
                    .then(|| name.clone())
            })
            .collect()
    }

    pub(super) fn nested_array_symbols(&self) -> std::collections::BTreeSet<String> {
        self.parameters
            .iter()
            .filter(|(_, param)| matches!(param.ty.as_str(), "number[][]" | "text[][]"))
            .map(|(name, _)| name.clone())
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

    fn source_names(&self, result: &ExecutionResult) -> Result<BTreeMap<String, String>> {
        let mut names = BTreeMap::new();
        for name in result.entry_signature.parameter_names() {
            names.insert(name.to_owned(), self.parameter_binding(name)?.0);
        }
        self.add_initial_state_names(&mut names);
        // Fields used only by a choice do not occur in the returned expression.
        for definition in &result.temporal_definitions {
            let super::temporal_graph::Definition::Choice(choice) = definition;
            for value in std::iter::once(&choice.guard).chain(definition.operands()) {
                value.walk(&mut |part| {
                    if let Some(SymVarOrigin::Parameter { name, .. }) = part.as_sym_var() {
                        if let Some(display) = self.source_parameter_path(name) {
                            names.insert(name.clone(), display);
                        }
                    }
                });
            }
        }
        Ok(names)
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
        let mut domains: BTreeMap<_, _> = self
            .parameters
            .iter()
            .map(|(n, p)| (n.clone(), p.ty.clone()))
            .collect();
        for name in names.keys() {
            if let Some((owner, field)) = name.rsplit_once('.') {
                if let Some(ty) = self.source_parameter_field_type(owner, field) {
                    domains.insert(name.clone(), ty.to_owned());
                }
            }
        }
        use super::realtime_state::{Acquisition, EffectOperation};
        let table_available = |source: &str, snapshot, active: &Expr| {
            result.realtime_effects.events().iter().any(|event| {
                let EffectOperation::Acquire {
                    acquisition:
                        Acquisition::Sql {
                            sources: acquired, ..
                        },
                    binding_id,
                } = &event.operation
                else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] published acquisition lookup reached a non-acquisition effect", None, None);
                };
                if *binding_id != snapshot {
                    return false;
                }
                normalizer_feedback::expect_condition(
                    acquired.contains(source),
                    true,
                    "unobserved condition R340",
                );
                math::builder::path_implies(active, &event.guard)
            })
        };
        let completion_available = |test: &Expr, active: &Expr| {
            let Some((observed, class)) = math::domains::completion::throw_tag(test) else {
                return false;
            };
            result.realtime_effects.events().iter().any(|event| {
                let EffectOperation::Sql { statement, receipt } = &event.operation else {
                    return false;
                };
                ({
                    if observed == receipt.response() {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB business_entry:850:17:850:47:F",
                            None,
                            None,
                        )
                    }
                }) && ({
                    if class == statement.exception() {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB business_entry:851:24:851:54:F",
                            None,
                            None,
                        )
                    }
                }) && math::builder::path_implies(active, &event.guard)
            })
        };
        super::temporal_graph::publish(
            &result.temporal_definitions,
            returned,
            &self.scalar_array_symbols(),
            &self.record_input_paths(),
            &domains,
            names,
            acquired_path,
            &result.source_tables,
            table_available,
            completion_available,
        )
    }

    fn certifies_composite_return(&self, typed: &super::Ty) -> bool {
        ({
            let condition = matches!(typed, super::Ty::Vector(item) if matches!(**item, super::Ty::Integer | super::Ty::Decimal));
            if condition {
                normalizer_feedback::expect_condition(
                    (self.returns == "number[]"),
                    true,
                    "unobserved condition R342",
                );
            }
            condition
        }) || (*typed == super::Ty::OrderedTextMap && self.returns == "map<text,text>")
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
        let names = self.source_names(result)?;
        if events.is_empty() {
            if let Some(returned) = total_return {
                let returned = if self.uses_total_boolean_projection(returned) {
                    math::normalize::canonicalize_boolean_case_in_domain(
                        returned.clone(),
                        &math::builder::lit_bool(true),
                        Some(self),
                    )
                } else {
                    returned.clone()
                };
                return self.render_output(
                    BusinessOutput::Pure(returned),
                    result,
                    certified_composite_return,
                    names,
                );
            }
        }
        let observations =
            super::business_event::observations(project, self, result, names.clone())?;
        self.render_output(
            BusinessOutput::Observed(observations),
            result,
            certified_composite_return,
            names,
        )
    }

    fn render_output(
        &self,
        output: BusinessOutput,
        result: &ExecutionResult,
        certified_composite_return: bool,
        names: BTreeMap<String, String>,
    ) -> Result<String> {
        let states = result
            .source_state_bindings
            .iter()
            .map(|(id, root)| (*id, self.qualified("E", root)))
            .collect::<BTreeMap<_, _>>();
        let arrays = self.scalar_array_symbols();
        let nested_arrays = self.nested_array_symbols();
        let record_inputs = self.record_input_paths();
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
                        if let (Some((source, group, BaseOrigin::Sequence)), Some((Sum, inner, _, _))) = (
                            relation_base(relation),
                            select.and_then(Expr::as_relation_aggregate),
                        ) {
                            if { normalizer_feedback::expect_condition(nested_arrays.contains(source), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:801:32"); true } {
                                if let Some((from, element)) = correlated_array_relation(inner) {
                                    { normalizer_feedback::expect_condition((from == group), true, "unobserved condition R344"); normalizer_feedback::expect_condition((group != element), true, "unobserved condition R346"); {
                                        correlated.insert((group.into(), element.into()));
                                    } }
                                } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:796:33", None, None) }
                            }
                        }
                    }
                    if let Some(domain) =
                        math::domains::relation::positional::integer_domain(relation)
                    {
                        index_bindings.insert(domain.alias.to_owned());
                    }
                    scalar_element |=
                        super::business_relation::is_scalar_array_relation(relation, &arrays);
                    let mut bind_record = |name: &str, alias: &str| {
                        if let Some(fields) = record_inputs.get(name) {
                            record_rows.entry(alias.into()).or_default().extend(fields.iter().cloned());
                        }
                    };
                    // DISTINCT preserves its row binder. A positional
                    // projection also reads the fields of its input rows.
                    let binding = match (kind, relation) {
                        (_, crate::kernel_input::RelationExpr::Distinct(input))
                        | (math::RelationAggregateKind::NthValue,
                           crate::kernel_input::RelationExpr::Project { input, .. }) => input.as_ref(),
                        (_, source) => source,
                    };
                    if let Some((name, alias, BaseOrigin::Sequence)) =
                        super::business_relation::relation_base(binding)
                    {
                        bind_record(name, alias);
                    }
                    if let crate::kernel_input::RelationExpr::ProjectedUnion(branches) = relation {
                        for branch in branches.iter() {
                            bind_record(&branch.name, &branch.alias);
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
                    None => super::business_relation::is_input_relation_expression(node, &arrays, scalar_element, &nested_arrays, &correlated, &record_inputs, &record_rows)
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
                        || self.published_field_presence(node, &result.source_state_bindings)
                        || math::domains::integer_quotient::is_quotient(node)
                        || (certified_composite_return && ({ normalizer_feedback::expect_condition(self.returns == "number[]", true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:873:59"); true })
                            && math::domains::composite::vector_concat_operands(node).is_some())
                        || math::domains::composite::vector_index_operands(node)
                            .and_then(|(vector, _)| math::domains::composite::input_name(vector))
                            .is_some_and(|name| arrays.contains(name))
                        || math::domains::composite::vector_length_input(node)
                            .and_then(math::domains::composite::input_name).is_some_and(|name| arrays.contains(name))
                        || math::domains::composite::input_name(node).is_some_and(|name| arrays.contains(name))
                        || node.as_call().is_some_and(|(key, args)| match math::func_name(key).as_str() {
                            math::domains::text::DEFAULT_IF_BLANK_KEY
                            | math::domains::text::TRIM_KEY
                            | math::domains::text::UTF16_LENGTH_KEY => true,
                            math::domains::source_type_guard::TYPEOF
                                if matches!(
                                    args,
                                    [value] if matches!(
                                        value.as_sym_var(),
                                        Some(SymVarOrigin::Parameter { name, primitive_type })
                                            if primitive_type == "text?"
                                                && self.source_parameter_domain(name) == Some("text?")
                                    )
                                ) => true,
                            math::domains::source_type_guard::TYPEOF | math::domains::source_type_guard::TEXT_PROJECTION =>
                                (match args { [value] => match value.as_sym_var() { Some(SymVarOrigin::Parameter { name, primitive_type }) => { if !(primitive_type == "opaque_reference") { normalizer_feedback::expect_condition((math::domains::source_type_guard::is_native_unknown_parameter(value)), true, "unobserved condition R348"); } normalizer_feedback::expect_condition((self.source_parameter_domain(name) == Some("unknown")), true, "unobserved condition R350"); true }, _ => false }, _ => false }),
                            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:887:34", None, None),
                        }),
                }
            });
            if !closed {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_entry.rs:891:24", None, None)
            }
            // The boundary checks both identity and definition references
            // before passing their stable identities to the typed normalizer.
            let mut ctx = crate::FormatCtx::for_business(
                inputs,
                states.clone(),
                &result.source_state_bindings,
            );
            let expression = if expression.has_heap_ref()
                || !definition_names.is_empty()
                || !states.is_empty()
                || !result.acquired_lengths.is_empty()
            {
                let public = crate::canonical_names::CanonicalNames {
                    heap: &heap_keys,
                    completion_classes: None,
                    external: (!states.is_empty()).then_some(ctx.observation_identities()),
                    total_temporals: Some(&publication.total),
                    acquired_lengths: Some(&result.acquired_lengths),
                    temporals: (!definition_names.is_empty()).then_some(definition_names),
                };
                math::normalize_with(expression.clone(), &public)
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
            let expression = math::normalize::normalize_protected_return_choice(expression);
            if !result.temporal_definitions.is_empty() {
                super::temporal_graph::validate_reads(&expression, &result.temporal_definitions)?;
            }
            ctx.set_temporal_names(definition_names.clone());
            ctx.set_relation_slots(publication.slots.clone());
            ctx.set_scalar_arrays(arrays.clone());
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
                        raise(Unexpected, "non-void return for void entry", None, None);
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
        let public_returns = if self.returns == "map<text,text>" {
            "tuple"
        } else {
            self.returns.as_str()
        };
        let parameters = self
            .parameters
            .iter()
            .map(|(name, parameter)| {
                let declaration = if parameter.inline_record {
                    let record = self.types.get(&parameter.ty).expect_invariant(
                        "an inline parameter retains a checked structural record",
                    );
                    json!({"position": parameter.position, "fields": record.public_fields()})
                } else {
                    json!({"position": parameter.position, "type": parameter.ty})
                };
                (name, declaration)
            })
            .collect::<BTreeMap<_, _>>();
        let mut doc = json!({"schema": super::kernel_result::PERS_SCHEMA,
            "entry": {"function": self.function, "returns": public_returns},
            "P": {"parameters": parameters}});
        if let Some(value) = value {
            doc["R"] = json!(value);
        }
        if !self.environment.is_empty() {
            let states = self
                .environment
                .iter()
                .map(|(name, state)| {
                    let rendered =
                        if let Some(record) = state.ty.as_ref().and_then(|ty| self.types.get(ty)) {
                            json!({"source": state.source, "fields": record.public_fields()})
                        } else if let Some(ty) = &state.ty {
                            json!({"source": state.source, "type": ty})
                        } else {
                            json!({"source": state.source, "fields": state.fields})
                        };
                    (self.state_public_root(name), rendered)
                })
                .collect::<BTreeMap<_, _>>();
            doc["E"]["states"] = json!(states);
        }
        let tables = observations
            .map(|o| &o.tables)
            .unwrap_or(&result.source_tables);
        for (table, columns) in tables {
            let mut declared = json!({"source":table});
            if !columns.is_empty() {
                declared["columns"] = json!(columns);
            }
            doc["E"]["tables"][table] = declared;
        }
        if let Some(observations) = observations {
            for (identity, acquisition) in &observations.acquisitions {
                if doc["E"].get(identity).is_some() {
                    raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/business_entry.rs:870:20", None, None)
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
            doc["types"] = json!(definitions
                .into_iter()
                .map(|(name, shape)| (name, json!({"fields": shape.public_fields()})))
                .collect::<BTreeMap<_, _>>());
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
        for parameter in self.parameters.values() {
            if parameter.inline_record {
                let record = self
                    .types
                    .get(&parameter.ty)
                    .expect_invariant("an inline parameter retains a checked structural record");
                pending.extend(record.fields.values().cloned());
            } else {
                pending.push(parameter.ty.clone());
            }
        }
        for group in ["states", "tables"] {
            if let Some(environment) = doc["E"][group].as_object() {
                for state in environment.values() {
                    for key in ["type", "fields", "columns"] {
                        field_types(&state[key], &mut pending);
                    }
                }
            }
        }
        if let Some(effects) = doc["S"].as_array() {
            for operation in effects {
                field_types(&operation["call"]["returns"], &mut pending);
            }
        }
        if let Some(throws) = doc["throws"].as_array() {
            for exception in throws {
                if exception.get("payload").is_some() && exception.get("payload_type").is_none() {
                    field_types(&exception["type"], &mut pending);
                }
                field_types(&exception["payload_type"], &mut pending);
            }
        }
        let mut published = BTreeMap::new();
        while let Some(domain) = pending.pop() {
            // Separate only top-level union members; a union argument is
            // part of the enclosing specialization's declaration key.
            let members = Self::split_public_type(&domain, '|');
            if members.len() > 1 {
                pending.extend(members.into_iter().map(str::to_owned));
                continue;
            }
            let ty = domain.trim_end_matches(['?', '[', ']']);
            if let Some(record) = self.types.get(ty) {
                if !published.contains_key(ty) {
                    published.insert(ty.to_owned(), record);
                    pending.extend(record.fields.values().cloned());
                    if let Some(arguments) = ty
                        .split_once('<')
                        .and_then(|(_, arguments)| arguments.strip_suffix('>'))
                    {
                        pending.extend(
                            Self::split_public_type(arguments, ',')
                                .into_iter()
                                .map(str::to_owned),
                        );
                    }
                }
            }
        }
        published
    }

    fn split_public_type(input: &str, separator: char) -> Vec<&str> {
        let mut depth = 0usize;
        let mut start = 0;
        let mut parts = Vec::new();
        for (index, token) in input.char_indices() {
            match token {
                '<' => depth += 1,
                '>' => depth = depth.saturating_sub(1),
                _ if token == separator && depth == 0 => {
                    parts.push(input[start..index].trim());
                    start = index + token.len_utf8();
                }
                _ => {}
            }
        }
        parts.push(input[start..].trim());
        parts
    }
}
