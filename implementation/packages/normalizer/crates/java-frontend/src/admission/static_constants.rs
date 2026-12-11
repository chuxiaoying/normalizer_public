//! Bind closed static integer fields while retaining their source initializers.
use super::{JavaClass, JavaLit, JavaProgram, B, E, S};
use simulator_parser::ast::JavaField;
use std::collections::BTreeMap;

/// An initializer is stored here only for a blank final assigned in a block.
#[derive(Default)]
pub(crate) struct StaticConstants(BTreeMap<String, BTreeMap<String, Option<E>>>);

impl StaticConstants {
    pub(super) fn record(
        &mut self,
        class: &JavaClass,
        declarations: BTreeMap<&str, i32>,
        assignments: BTreeMap<&str, &E>,
    ) {
        if !declarations.is_empty() || !assignments.is_empty() {
            let declarations = declarations.into_keys().map(|name| (name, None));
            let assignments = assignments
                .into_iter()
                .map(|(name, value)| (name, Some(value)));
            let initializers = declarations
                .chain(assignments)
                .map(|(name, value)| (name.to_owned(), value.cloned()));
            self.0.insert(class.full_name(), initializers.collect());
        }
    }

    pub(crate) fn field<'a>(&self, owner: &'a JavaClass, name: &str) -> Option<&'a JavaField> {
        self.0.get(&owner.full_name())?.get(name)?;
        owner
            .fields()
            .iter()
            .chain(owner.record_static_fields())
            .find(|field| field.name() == name)
    }

    pub(crate) fn initializer<'a>(
        &'a self,
        owner: &JavaClass,
        field: &'a JavaField,
    ) -> Option<&'a E> {
        field
            .initializer()
            .or_else(|| self.0.get(&owner.full_name())?.get(field.name())?.as_ref())
    }

    pub(crate) fn binding<'a>(
        &self,
        program: &'a JavaProgram,
        caller: &'a JavaClass,
        expr: &E,
        local: impl Fn(&str) -> bool,
    ) -> Option<(&'a JavaClass, &'a JavaField)> {
        match expr {
            E::Ident(name) if !local(name) => Some((caller, self.field(caller, name)?)),
            E::FieldAccess { target, field } => {
                let E::Ident(qualifier) = target.as_ref() else {
                    return None;
                };
                if local(qualifier)
                    || caller
                        .fields()
                        .iter()
                        .chain(caller.record_static_fields())
                        .any(|field| field.name() == qualifier)
                {
                    return None;
                }
                let qualifier = program.find_class(qualifier)?;
                // Resolve hiding before consulting the proof table. A nearer
                // unproved declaration cannot expose an ancestor constant.
                let (owner, declaration) =
                    super::source_class_chain(program, qualifier).find_map(|owner| {
                        owner
                            .fields()
                            .iter()
                            .chain(owner.record_static_fields())
                            .find(|declaration| declaration.name() == field)
                            .map(|declaration| (owner, declaration))
                    })?;
                let proven = self.field(owner, field)?;
                (std::ptr::eq(declaration, proven)
                    && super::source_member_visible(
                        caller,
                        owner,
                        declaration.is_public(),
                        declaration.is_private(),
                    ))
                .then_some((owner, declaration))
            }
            _ => None,
        }
    }
}

pub(super) fn is_int_constant_declaration(field: &JavaField) -> bool {
    if !field.is_static() || !field.is_final() {
        return false;
    }
    normalizer_feedback::expect_condition(
        field.annotations().is_empty(),
        true,
        "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_constants.rs:83:12",
    );
    matches!(
        super::integral_source(field.java_type()),
        Some(super::IntegralSource::Int)
    )
}

pub(super) fn checked_int(expr: &E, prior: &BTreeMap<&str, i32>) -> Option<i32> {
    match expr {
        E::Lit(JavaLit::Int(value)) => Some(*value),
        E::Ident(name) => prior.get(name.as_str()).copied(),
        E::BinOp {
            op: B::Add,
            left,
            right,
        } => checked_int(left, prior)?.checked_add(checked_int(right, prior)?),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_constants.rs:99:14", None, None),
    }
}

pub(super) fn prove(
    field: &JavaField,
    initializer: Option<&E>,
    prior: &BTreeMap<&str, i32>,
) -> Option<i32> {
    if is_int_constant_declaration(field) {
        // The number only proves the initializer's native source width.
        // Lowering receives the declaration and retains its original operations.
        checked_int(initializer?, prior)
    } else {
        None
    }
}

/// A block that only writes closed values to its own final fields has no
/// observable initialization effects apart from those fields' values.
pub(super) fn prove_startup<'a>(
    program: &JavaProgram,
    class: &'a JavaClass,
) -> Option<BTreeMap<&'a str, &'a E>> {
    if ({
        normalizer_feedback::expect_condition(class.enum_members().is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_constants.rs:123:8");
        false
    }) || ({
        normalizer_feedback::expect_condition(!class.interfaces().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_constants.rs:124:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(!super::entry_binding::inert_superclass_startup(program, class), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_constants.rs:125:12");
        false
    }) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_constants.rs:126:5", None, None)
    }
    let mut assignments = BTreeMap::new();
    let no_reads = BTreeMap::new();
    for (_, block) in class.static_initializers() {
        for statement in block {
            let S::Assign {
                target: E::Ident(name),
                value,
                is_compound: false,
            } = statement
            else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_constants.rs:138:18", None, None)
            };
            let field = class
                .fields()
                .iter()
                .find(|field| ({ normalizer_feedback::expect_condition(field.name() == name, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_constants.rs:144:31"); true }) && !field.has_initializer())?;
            prove(field, Some(value), &no_reads)?;
            if assignments.insert(field.name(), value).is_some() {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_constants.rs:146:66", None, None)
            }
        }
    }
    Some(assignments)
}
