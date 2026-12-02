//! Bind closed integer constant declarations without handing values to lowering.
use super::{JavaClass, JavaLit, JavaProgram, B, E};
use simulator_parser::ast::JavaField;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct StaticConstants(BTreeMap<String, BTreeSet<String>>);

impl StaticConstants {
    pub(super) fn record(&mut self, class: &JavaClass, names: BTreeMap<&str, i32>) {
        if !names.is_empty() {
            self.0.insert(
                class.full_name(),
                names.into_keys().map(str::to_owned).collect(),
            );
        }
    }

    pub(crate) fn field<'a>(&self, owner: &'a JavaClass, name: &str) -> Option<&'a JavaField> {
        self.0
            .get(&owner.full_name())?
            .contains(name)
            .then_some(())?;
        owner
            .fields()
            .iter()
            .chain(owner.record_static_fields())
            .find(|field| field.name() == name)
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
                let owner = program.find_class(qualifier)?;
                let declaration = self.field(owner, field)?;
                (std::ptr::eq(owner, caller)
                    || !declaration.is_private() && owner.package() == caller.package()
                    || declaration.is_public() && owner.is_public_top_level())
                .then_some((owner, declaration))
            }
            _ => None,
        }
    }
}

pub(super) fn is_int_constant_declaration(field: &JavaField) -> bool {
    field.is_static()
        && field.is_final()
        && field.annotations().is_empty()
        && matches!(
            super::integral_source(field.java_type()),
            Some(super::IntegralSource::Int)
        )
}

pub(super) fn prove(field: &JavaField, prior: &BTreeMap<&str, i32>) -> Option<i32> {
    fn checked_int(expr: &E, prior: &BTreeMap<&str, i32>) -> Option<i32> {
        match expr {
            E::Lit(JavaLit::Int(value)) => Some(*value),
            E::Ident(name) => prior.get(name.as_str()).copied(),
            E::BinOp {
                op: B::Add,
                left,
                right,
            } => checked_int(left, prior)?.checked_add(checked_int(right, prior)?),
            _ => None,
        }
    }
    if is_int_constant_declaration(field) {
        // The number only proves the initializer's native source width.
        // Lowering receives the declaration and retains its original operations.
        checked_int(field.initializer()?, prior)
    } else {
        None
    }
}
