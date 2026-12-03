//! Resolve public source entry identity before the execution key is selected.
type Result<T> = std::result::Result<T, String>;
use normalizer_feedback::Invariant as _;
use simulator_parser::{
    JavaBinOp, JavaClass, JavaExpr, JavaField, JavaLit, JavaMethod, JavaProgram, JavaStatement,
    JavaType,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[cfg(unix)]
fn has_platform_path_prefix(_: &str) -> bool {
    // Absolute paths and dot segments are already rejected by the lexical check.
    false
}

#[cfg(not(unix))]
fn has_platform_path_prefix(path: &str) -> bool {
    Path::new(path)
        .components()
        .any(|component| matches!(component, std::path::Component::Prefix(_)))
}

#[derive(Debug)]
pub(crate) struct SourceEntry {
    pub(crate) locator: String,
    pub(crate) canonical_function: String,
    pub(crate) project_root: PathBuf,
    pub(crate) target: String,
    pub(crate) receiver: Option<SourceReceiver>,
}

/// The declaration selected for an invocation on an assembled receiver.
pub(crate) struct ResolvedInstanceEntry<'a> {
    pub(crate) owner: &'a JavaClass,
    pub(crate) method: &'a JavaMethod,
}

#[derive(Debug)]
pub(crate) struct SourceReceiver {
    pub(crate) owner: String,
    pub(crate) field: String,
    pub(crate) assembly_fields: BTreeSet<String>,
    // The key is the real static receiver field and its injected member,
    // not the service class name (two roots may have the same class).
    links: BTreeMap<String, BTreeMap<String, AssemblyLink>>,
    scalar_fields: BTreeMap<String, JavaExpr>,
    pub(crate) port_arguments: BTreeMap<String, usize>,
    pub(crate) startup_setters: BTreeSet<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct AssemblyLink {
    pub(crate) receiver_class: String,
    pub(crate) object: AssemblyObject,
    pub(crate) target_class: String,
}

/// One object per real static field or allocation at a constructor argument
/// position. Equal types do not make two allocation sites the same object.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum AssemblyObject {
    StaticField(String),
    ConstructorArgument(usize),
}

#[derive(Clone, Copy)]
enum AssemblyArgument<'a> {
    Literal,
    Object(&'a JavaClass),
}

#[derive(Default)]
struct ConstructorFields {
    dependencies: BTreeMap<String, AssemblyLink>,
    scalars: BTreeMap<String, JavaExpr>,
    port_arguments: BTreeMap<String, usize>,
}

impl ConstructorFields {
    fn validate_assembled_ports(
        &self,
        program: &JavaProgram,
        owner: &JavaClass,
        args: &[JavaExpr],
    ) -> Result<()> {
        for field in owner.fields() {
            let Some(&index) = self.port_arguments.get(field.name()) else {
                continue;
            };
            let JavaExpr::New { java_type: JavaType::Class(name), .. } = &args[index] else {
                normalizer_feedback::unreachable!("a certified port argument is an allocation");
            };
            let allocated = program.find_class(name)
                .expect_invariant("a certified port argument has a source declaration");
            super::source_ports::validate_assembled_port(program, field, allocated)?;
        }
        Ok(())
    }
}

// A throws clause imposes a startup obligation only for checked exceptions.
fn startup_throws_admitted(program: &JavaProgram, method: &JavaMethod) -> bool {
    use normalizer_ir::exception_catalog::{subtype, RUNTIME_EXCEPTION};
    method.throws().is_empty()
        || super::source_exceptions(program).is_ok_and(|parents| {
            method.throws().iter().all(|name| {
                super::exception_name(program, name, &parents)
                    .is_some_and(|class| subtype(&class, RUNTIME_EXCEPTION, &parents))
            })
        })
}

fn plain_or_nullable_field(owner: &JavaClass, field: &JavaField) -> bool {
    field.annotations().is_empty()
        || super::official_marker(owner, field.annotations(), super::NULLABLE)
}

pub(super) fn startup_scalar_type(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Primitive(name) if matches!(name.as_str(), "int" | "long" | "boolean"))
}

fn startup_scalar_expression(value: &JavaExpr, slots: &BTreeMap<&str, String>) -> Option<JavaExpr> {
    Some(match value {
        JavaExpr::Lit(JavaLit::Int(_) | JavaLit::Long(_) | JavaLit::Bool(_)) => value.clone(),
        JavaExpr::Ident(name) => JavaExpr::Ident(slots.get(name.as_str())?.clone()),
        JavaExpr::BinOp {
            op: op @ (JavaBinOp::Add | JavaBinOp::Sub | JavaBinOp::Mul),
            left,
            right,
        } => JavaExpr::BinOp {
            op: *op,
            left: Box::new(startup_scalar_expression(left, slots)?),
            right: Box::new(startup_scalar_expression(right, slots)?),
        },
        _ => return None,
    })
}

fn startup_slot(name: &str) -> String {
    // Constructor bindings execute within a field projection, outside the
    // constructor's frame. A source local in the reader can have the same name.
    format!("constructor:{name}")
}

/// Ancestors are initialized before a selected host's startup blocks.
/// Admit a closed chain when it has no startup work to account for.
fn inert_assembly_ancestors(program: &JavaProgram, host: &JavaClass) -> bool {
    let ancestors: Vec<_> = super::source_class_chain(program, host).skip(1).collect();
    ancestors.last().is_some_and(|root| root.supertype().is_none())
        && ancestors.into_iter().all(|class| {
            class.interfaces().is_empty()
                && class.static_initializers().is_empty()
                && class.fields().iter().all(|field| !field.is_static() || !field.has_initializer())
        })
}

/// An identity cast preserves both the static field and the class used for member lookup.
fn assembled_receiver<'a>(
    expression: &'a JavaExpr,
    initialized: &BTreeMap<&str, &JavaType>,
) -> Option<&'a str> {
    match expression {
        JavaExpr::Ident(name) => Some(name),
        JavaExpr::Cast { target_type, operand } => {
            let name = assembled_receiver(operand, initialized)?;
            (initialized.get(name).copied() == Some(target_type)).then_some(name)
        }
        _ => None,
    }
}

impl SourceReceiver {
    pub(crate) fn assembled_scalar(&self, member: &str) -> Option<&JavaExpr> {
        self.scalar_fields.get(member)
    }

    pub(crate) fn dependency(&self, owner: &str, member: &str) -> Option<&AssemblyLink> {
        self.links
            .get(&self.field)?
            .get(member)
            .filter(|link| link.receiver_class == owner)
    }

    pub(crate) fn target_class(&self, owner: &str, member: &str) -> Option<&str> {
        self.links
            .values()
            .filter_map(|members| members.get(member))
            .find(|link| link.receiver_class == owner)
            .map(|link| link.target_class.as_str())
    }

    fn certify_setter(
        &mut self,
        program: &JavaProgram,
        root: &JavaClass,
        initialized: &BTreeMap<&str, &JavaType>,
        receiver: &JavaExpr,
        method: &str,
        args: &[JavaExpr],
    ) -> Result<()> {
        let (Some(receiver), [argument]) = (assembled_receiver(receiver, initialized), args) else {
            return Err(
                "static assembly setter needs a named receiver and one argument".into(),
            );
        };
        let Some(JavaType::Class(owner)) = initialized.get(receiver).copied() else {
            return Err("static assembly setter receiver used before its declaration".into());
        };
        let holder = program
            .find_class(owner)
            .ok_or("missing static assembly setter owner")?;
        let (key, name) = crate::admission::named_method_for_arity(holder, method, 1)
            .filter(|(_, setter)| {
                !setter.is_static()
                    && crate::admission::instance_member_visible(root, holder, setter)
                    && startup_throws_admitted(program, setter)
                    && setter.annotations().is_empty()
            })
            .and_then(|(key, setter)| {
                super::direct_source_setter_field(holder, setter).map(|field| (key, field))
            })
            .ok_or("static assembly setter must resolve to one visible direct field assignment")?;
        let assigned = holder
            .fields()
            .iter()
            .find(|field| !field.is_static() && !field.is_final() && field.name() == name)
            .ok_or("static assembly setter needs a plain internal object field")?;
        let JavaExpr::Ident(operand) = argument else {
            // A verified startup write leaves the invocation's E snapshot independent.
            return (receiver == self.field
                && super::entry_state(holder, assigned)
                && matches!(
                    assembly_argument(program, root, assigned.java_type(), argument),
                    Some(AssemblyArgument::Literal)
                ))
            .then_some(())
            .ok_or_else(|| "static assembly setter requires a compatible entry-state literal".into());
        };
        if !plain_or_nullable_field(holder, assigned) {
            return Err("static assembly setter needs a plain internal object field".into());
        }
        let Some(actual @ JavaType::Class(target)) = initialized.get(operand.as_str()).copied() else {
            return Err("static assembly setter dependency used before its declaration".into());
        };
        let dependency = program
            .find_class(target)
            .ok_or("missing statically assembled dependency")?;
        if !assembly_dependency_assignable(
            program,
            assigned.java_type(),
            actual,
            dependency,
        ) || !dependency.fields().is_empty()
        {
            return Err("static assembly setter needs an exact stateless source dependency".into());
        }
        self.links.entry(receiver.to_owned()).or_default().insert(
            name.to_owned(),
            AssemblyLink {
                receiver_class: holder.full_name(),
                object: AssemblyObject::StaticField(operand.clone()),
                target_class: dependency.full_name(),
            },
        );
        self.startup_setters.insert(key);
        Ok(())
    }

    /// Establish the identity of a pre-existing receiver, not a fresh Java
    /// allocation in the analyzed invocation. Only straight-line, non-throwing
    /// assembly is admitted by this route.
    fn certify(
        program: &JavaProgram,
        caller: &JavaClass,
        class: &JavaClass,
        args: &[JavaExpr],
    ) -> Result<ConstructorFields> {
        if class.is_interface()
            || class.supertype().is_some()
            || !class.static_initializers().is_empty()
            || !class.instance_initializers().is_empty()
        {
            return Err("unsupported receiver assembly class".into());
        }
        for field in class.fields().iter().filter(|field| super::entry_state(class, field)) {
            if let Some(value @ JavaExpr::New { .. }) = field.initializer() {
                if !assembly_allocation(program, field.java_type(), value) {
                    return Err(format!(
                        "entry state {} requires a non-throwing startup allocation",
                        field.name()
                    ));
                }
            }
        }
        let constructor = if class.methods().iter().any(|method| method.is_constructor()) {
            let (_, selected) = crate::admission::constructor_for_arity(class, args.len())
                .ok_or("receiver assembly requires a unique constructor of the invoked arity")?;
            if !crate::admission::instance_member_visible(caller, class, selected) {
                return Err(
                    "receiver constructor is not accessible from the assembly class".into(),
                );
            }
            Some(selected)
        } else {
            None
        };
        let params = constructor.map(|m| m.params()).unwrap_or_default();
        let parameter_types: Vec<_> = match constructor {
            Some(_) => params.iter().map(|(ty, _)| ty).collect(),
            None if class.is_record() => class.fields().iter().map(JavaField::java_type).collect(),
            None => Vec::new(),
        };
        if parameter_types.len() != args.len() {
            return Err("unsupported or mismatched receiver constructor arguments".into());
        }
        let checked_args = parameter_types
            .into_iter()
            .zip(args)
            .map(|(ty, arg)| {
                assembly_argument(program, caller, ty, arg)
                    .ok_or("unsupported or mismatched receiver constructor arguments")
            })
            .collect::<Vec<_>>();
        // Validate even unused actuals, after binding ports so a null port
        // keeps its precise startup diagnostic.
        let mut fields = ConstructorFields::default();
        let mut stores = Vec::new();
        if let Some(constructor) = constructor {
            if !startup_throws_admitted(program, constructor) {
                return Err("receiver constructor may throw".into());
            }
            let mut seen = BTreeSet::new();
            let mut slots = BTreeMap::new();
            let mut declarations = Vec::new();
            for stmt in constructor
                .body()
                .ok_or("missing receiver constructor body")?
            {
                if let JavaStatement::VarDecl {
                    java_type, name, initializer: Some(value), is_final, nullable,
                } = stmt
                {
                    let value = startup_scalar_expression(value, &slots)
                        .ok_or("receiver constructor needs closed scalar declarations")?;
                    let slot = startup_slot(name);
                    if !startup_scalar_type(java_type)
                        || slots.insert(name, slot.clone()).is_some()
                    {
                        return Err("receiver constructor needs closed scalar declarations".into());
                    }
                    declarations.push(JavaStatement::VarDecl {
                        java_type: java_type.clone(),
                        name: slot,
                        initializer: Some(value),
                        is_final: *is_final,
                        nullable: *nullable,
                    });
                    continue;
                }
                let JavaStatement::Assign { target, value, is_compound: false } = stmt else {
                    return Err("only direct receiver constructor assignments are supported".into());
                };
                let field = match target {
                    JavaExpr::FieldAccess { target, field }
                        if matches!(target.as_ref(), JavaExpr::Ident(name) if name == "this")
                            || super::same_receiver_cast(class, target) =>
                    {
                        field
                    }
                    JavaExpr::Ident(field)
                        if !slots.contains_key(field.as_str())
                            && !params.iter().any(|(_, name)| name == field) =>
                    {
                        field
                    }
                    _ => return Err("ambiguous receiver field initialization".into()),
                };
                let declaration = class
                    .fields()
                    .iter()
                    .find(|f| f.name() == field && !f.is_static())
                    .ok_or("missing receiver field declaration")?;
                let parameter = match value {
                    JavaExpr::Ident(parameter) => params
                        .iter()
                        .position(|(ty, name)| {
                            name == parameter && (ty == declaration.java_type()
                                || super::integral(ty) && super::integral(declaration.java_type()))
                        }),
                    _ => None,
                };
                let Some(index) = parameter else {
                    if !declaration.is_final()
                        || !plain_or_nullable_field(class, declaration)
                        || !startup_scalar_type(declaration.java_type())
                    {
                        return Err(
                            "receiver constructor must assign a parameter of the declared field type".into(),
                        );
                    }
                    if !seen.insert(field.as_str()) {
                        return Err("ambiguous receiver field initialization".into());
                    }
                    let value = startup_scalar_expression(value, &slots)
                        .ok_or("receiver constructor needs a closed scalar field initializer")?;
                    let value = declarations.iter().rev().fold(value, |value, declaration| {
                        JavaExpr::ScopedLocalValue {
                            declaration: Box::new(declaration.clone()),
                            value: Box::new(value),
                        }
                    });
                    fields.scalars.insert(field.clone(), value);
                    continue;
                };
                if !seen.insert(field.as_str())
                    && (declaration.is_final()
                        || super::source_ports::marked(class, declaration)
                        || super::entry_state(class, declaration)
                        || !matches!(checked_args[index], Ok(AssemblyArgument::Object(_))))
                {
                    return Err("ambiguous receiver field initialization".into());
                }
                stores.push((declaration, index));
            }
        } else if class.is_record() {
            // The implicit canonical constructor stores each component
            // from the corresponding argument in header order.
            stores.extend(class.fields().iter().zip(0..));
        }
        for (declaration, index) in stores {
            let field = declaration.name();
            if crate::admission::source_ports::marked(class, declaration) {
                match checked_args[index] {
                    Ok(AssemblyArgument::Object(_)) => {}
                    Err(detail) if !matches!(args[index], JavaExpr::Lit(JavaLit::Null)) => {
                        return Err(detail.into());
                    }
                    _ => return Err("external receiver field must be bound to a declared port object".into()),
                }
                fields.port_arguments.insert(field.into(), index);
            } else if !crate::admission::entry_state(class, declaration) {
                let outside_contract = "receiver constructor writes a field outside its entry contract";
                if !plain_or_nullable_field(class, declaration) {
                    return Err(outside_contract.into());
                }
                match checked_args[index]? {
                    AssemblyArgument::Object(dependency) => {
                        fields.dependencies.insert(
                            field.to_owned(),
                            AssemblyLink {
                                receiver_class: class.full_name(),
                                object: AssemblyObject::ConstructorArgument(index),
                                target_class: dependency.full_name(),
                            },
                        );
                    }
                    AssemblyArgument::Literal if declaration.is_final() => {
                        fields.scalars.insert(field.to_owned(), args[index].clone());
                    }
                    AssemblyArgument::Literal => return Err(outside_contract.into()),
                }
            } else {
                checked_args[index]?;
            }
        }
        // Even parameters unused by a field assignment must match the constructor.
        for argument in checked_args {
            argument?;
        }
        if class.fields().iter().any(|f| {
            !f.is_static()
                && crate::admission::source_ports::marked(class, f)
                && !fields.port_arguments.contains_key(f.name())
        }) {
            return Err("external receiver field must have a proven binding".into());
        }
        // Executable uses of plain receiver fields are rejected by the
        // scope-aware source gate; an unused declaration need not become E.
        Ok(fields)
    }
    fn certify_static_assembly(&mut self, program: &JavaProgram, root: &JavaClass) -> Result<()> {
        self.assembly_fields.insert(self.field.clone());
        if root.static_initializers().is_empty() {
            return Ok(());
        }
        if root.supertype().is_some() && !inert_assembly_ancestors(program, root) {
            return Err("unsupported assembly host".into());
        }
        let mut initialized = std::collections::BTreeMap::new();
        let mut next = 0;
        for (fields_before, block) in root.static_initializers() {
            for field in root.fields()[next..*fields_before]
                .iter()
                .filter(|field| field.is_static())
            {
                if field.name() != self.field {
                    // The startup block observes this allocation at its declaration.
                    // Only the selected entry field needs stable receiver identity.
                    let allocated = field.initializer().is_some_and(|arg| {
                        assembly_allocation(program, field.java_type(), arg)
                            || allocated_dependency(program, root, field.java_type(), arg).is_some()
                    });
                    if !plain_or_nullable_field(root, field) || !allocated {
                        return Err("unverified auxiliary static assembly field".into());
                    }
                }
                initialized.insert(field.name(), field.java_type());
                self.assembly_fields.insert(field.name().into());
            }
            next = *fields_before;
            let mut integer_locals = BTreeMap::new();
            for stmt in block {
                if let JavaStatement::VarDecl { java_type, name, initializer: Some(value), .. } = stmt {
                    let integer = matches!(super::integral_source(java_type), Some(super::IntegralSource::Int));
                    let known = integer.then(|| super::static_constants::checked_int(value, &integer_locals))
                        .flatten()
                        .ok_or("static assembly local needs a closed int initializer")?;
                    if integer_locals.insert(name.as_str(), known).is_some() {
                        return Err("duplicate static assembly local".into());
                    }
                    continue;
                }
                if let JavaStatement::ExprStmt(JavaExpr::MethodCall {
                    target: Some(target),
                    method,
                    args,
                }) = stmt
                {
                    if assembled_receiver(target, &initialized)
                        .is_some_and(|name| integer_locals.contains_key(name))
                    {
                        return Err("static assembly local cannot serve as a receiver".into());
                    }
                    let arguments = args.iter().map(|argument| match argument {
                        JavaExpr::Ident(name) if integer_locals.contains_key(name.as_str()) => {
                            JavaExpr::Lit(JavaLit::Int(integer_locals[name.as_str()]))
                        }
                        _ => argument.clone(),
                    }).collect::<Vec<_>>();
                    self.certify_setter(program, root, &initialized, target, method, &arguments)?;
                    continue;
                }
                let JavaStatement::Assign {
                    target: JavaExpr::FieldAccess { target, field },
                    value,
                    is_compound: false,
                } = stmt
                else {
                    return Err("static assembly only supports direct field assignments".into());
                };
                let Some(receiver) = assembled_receiver(target, &initialized)
                    .filter(|name| !integer_locals.contains_key(name))
                else {
                    return Err("static assembly write must target a freshly assembled root".into());
                };
                let Some(JavaType::Class(owner)) = initialized.get(receiver).copied()
                else {
                    return Err("static assembly receiver used before its declaration".into());
                };
                let declaration = program
                    .find_class(owner)
                    .ok_or("missing static assembly receiver type")?;
                let member = declaration
                    .fields()
                    .iter()
                    .find(|f| !f.is_static() && !f.is_final() && f.name() == field)
                    .ok_or("invalid static assembly field assignment")?;
                if !crate::admission::source_member_visible(
                    root,
                    declaration,
                    member.is_public(),
                    member.is_private(),
                ) {
                    return Err("static assembly cannot write a field that is not visible from the assembly class".into());
                }
                if receiver == self.field && !crate::admission::entry_state(declaration, member) {
                    return Err(
                        "static assembly may only write declared state on the entry receiver"
                            .into(),
                    );
                }
                let assigned_type = member.java_type();
                let valid = match value {
                    JavaExpr::Ident(name) => {
                        if let Some(&value) = integer_locals.get(name.as_str()) {
                            assembly_argument(program, root, assigned_type, &JavaExpr::Lit(JavaLit::Int(value))).is_some()
                        } else {
                            initialized.get(name.as_str()).copied() == Some(assigned_type)
                        }
                    }
                    JavaExpr::ArrayAllocation {
                        element_type,
                        length,
                    } if matches!(assigned_type, JavaType::Array(item) if item.as_ref() == element_type)
                        && super::integral(element_type) =>
                    {
                        super::static_constants::checked_int(length, &integer_locals)
                            .is_some_and(|length| length >= 0)
                    }
                    _ => {
                        assembly_argument(program, root, assigned_type, value).is_some()
                            || assembly_allocation(program, assigned_type, value)
                    }
                };
                if !valid {
                    return Err(
                        "static assembly value is not a checked literal or local declaration"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
}

/// Recognize a closed, inert static singleton declaration independently of
/// whether it is the selected entry receiver. This proves startup can be
/// ignored, not that code can read the object by guessing its declared type.
pub(crate) fn inert_singleton(program: &JavaProgram, owner: &JavaClass, field: &JavaField) -> bool {
    inert_singleton_assembly(program, owner, field).is_some()
}

fn inert_singleton_assembly<'a>(
    program: &'a JavaProgram,
    owner: &JavaClass,
    field: &JavaField,
) -> Option<(&'a JavaClass, BTreeMap<String, usize>)> {
    if !field.is_static()
        || !field.is_final()
        || !plain_or_nullable_field(owner, field)
        || owner.supertype().is_some()
        || !owner.static_initializers().is_empty()
    {
        return None;
    }
    let JavaType::Class(_) = field.java_type() else {
        return None;
    };
    let Some(JavaExpr::New {
        java_type: actual @ JavaType::Class(target),
        args,
    }) = field.initializer() else {
        return None;
    };
    let class = program.find_class(target)?;
    if !assembly_dependency_assignable(program, field.java_type(), actual, class) {
        return None;
    }
    let fields = SourceReceiver::certify(program, owner, class, args).ok()?;
    fields.validate_assembled_ports(program, class, args).ok()?;
    if !fields.dependencies.is_empty() || !fields.scalars.is_empty() {
        return None;
    }
    Some((class, fields.port_arguments))
}

pub(crate) struct InertCallReceiver<'a> {
    pub(crate) declared: &'a JavaClass,
    pub(crate) allocated: &'a JavaClass,
    pub(crate) port_arguments: BTreeMap<String, usize>,
    holder: &'a JavaClass,
    field: &'a JavaField,
}

/// Find a statically assembled receiver invoked inside ordinary Java code.
pub(crate) fn inert_call_receiver<'a>(
    program: &'a JavaProgram,
    owner: &'a JavaClass,
    field: &str,
) -> Option<InertCallReceiver<'a>> {
    let field = owner.fields().iter().find(|decl| decl.name() == field)?;
    let (allocated, port_arguments) = inert_singleton_assembly(program, owner, field)?;
    // A distinct static receiver may use its certified external bindings.
    // A mutable E snapshot needs a separate rooted identity and is not
    // interchangeable with the selected entry receiver's existing state.
    if allocated
        .fields()
        .iter()
        .any(|f| !f.is_static() && !crate::admission::source_ports::marked(allocated, f))
    {
        return None;
    }
    let JavaType::Class(declared) = field.java_type() else {
        return None;
    };
    Some(InertCallReceiver {
        declared: program.find_class(declared)?,
        allocated,
        port_arguments,
        holder: owner,
        field,
    })
}

impl<'a> InertCallReceiver<'a> {
    pub(crate) fn method(
        &self,
        program: &'a JavaProgram,
        caller: &JavaClass,
        name: &str,
        arity: usize,
        selected: Option<&str>,
    ) -> Option<(&'a JavaClass, &'a JavaMethod, String)> {
        if self.declared.is_interface() {
            if !super::source_member_visible(
                caller,
                self.holder,
                self.field.is_public(),
                self.field.is_private(),
            ) {
                return None;
            }
            let (_, _, signature) = super::interface_member(program, self.declared, name, arity)?;
            let key = super::selected_interface_method(program, self.allocated, signature)?;
            let (body_owner, _) = key.rsplit_once('.')?;
            let body_owner = program.find_class(body_owner)?;
            return Some((body_owner, super::method_for_key(body_owner, &key)?, key));
        }
        let class = self.allocated;
        let (key, method) = super::method_for_call(class, name, arity, selected)?;
        (!method.is_static()
            && method.body().is_some()
            && super::instance_member_visible(caller, class, method))
        .then_some((class, method, key))
    }
}

pub(crate) fn inert_instance_method<'a>(
    program: &'a JavaProgram,
    caller: &JavaClass,
    owner: &'a JavaClass,
    field: &str,
    name: &str,
    arity: usize,
    selected: Option<&str>,
) -> Option<(&'a JavaClass, &'a JavaMethod, String)> {
    inert_call_receiver(program, owner, field)?.method(program, caller, name, arity, selected)
}

fn assembly_argument<'a>(
    program: &'a JavaProgram,
    caller: &JavaClass,
    ty: &JavaType,
    arg: &JavaExpr,
) -> Option<AssemblyArgument<'a>> {
    use AssemblyArgument::{Literal, Object};
    match (ty, arg) {
        (JavaType::Primitive(name), JavaExpr::Lit(JavaLit::Bool(_))) if name == "boolean" => {
            Some(Literal)
        }
        (JavaType::Primitive(name), JavaExpr::Lit(JavaLit::Int(_)))
            if matches!(name.as_str(), "int" | "long" | "float" | "double") =>
        {
            Some(Literal)
        }
        (JavaType::Primitive(name), JavaExpr::Lit(JavaLit::Long(_))) if matches!(name.as_str(), "long" | "float" | "double") => {
            Some(Literal)
        }
        (JavaType::Class(name), JavaExpr::Lit(JavaLit::Str(_) | JavaLit::StrUnits(_)))
            if matches!(name.as_str(), "String" | "java.lang.String") =>
        {
            Some(Literal)
        }
        (_, JavaExpr::New { .. }) => allocated_dependency(program, caller, ty, arg).map(Object),
        _ => None,
    }
}

fn allocated_dependency<'a>(
    program: &'a JavaProgram,
    caller: &JavaClass,
    declared: &JavaType,
    arg: &JavaExpr,
) -> Option<&'a JavaClass> {
    let JavaExpr::New {
        java_type: actual @ JavaType::Class(name),
        args
    } = arg
    else {
        return None;
    };
    let class = program.find_class(name)?;
    let closed_fields = class.fields().is_empty() || (
        class.has_trivial_noarg_constructor(|ctor| startup_throws_admitted(program, ctor))
            && class.fields().iter().all(|field| assembled_scalar_field(class, field))
    );
    (closed_fields
        && args.is_empty()
        && SourceReceiver::certify(program, caller, class, args).is_ok()
        && assembly_dependency_assignable(program, declared, actual, class))
    .then_some(class)
}

fn assembled_scalar_field(owner: &JavaClass, field: &JavaField) -> bool {
    let ty = field.java_type();
    !field.is_static()
        && plain_or_nullable_field(owner, field)
        && (super::integral(ty) || matches!(ty, JavaType::Primitive(name) if name == "boolean")
            || matches!(ty, JavaType::Class(name) if matches!(name.as_str(), "String" | "java.lang.String")))
        && field.initializer().is_none_or(|value| super::accepts_field_initializer(ty, value))
}

fn assembly_dependency_assignable(
    program: &JavaProgram,
    declared: &JavaType,
    actual: &JavaType,
    class: &JavaClass,
) -> bool {
    declared == actual
        || super::specialized_interface(program, declared).is_some()
            && super::implements_specialization(program, class, declared)
}

pub(crate) fn assembly_allocation(program: &JavaProgram, ty: &JavaType, arg: &JavaExpr) -> bool {
    let (JavaType::Class(name), JavaExpr::New { java_type, args }) = (ty, arg) else {
        return false;
    };
    ty == java_type
        && args.is_empty()
        && program.find_class(name).is_some_and(|class| {
            !class.is_interface()
                && class.supertype().is_none()
                && class.static_initializers().is_empty()
                && class.has_trivial_noarg_constructor(|ctor| startup_throws_admitted(program, ctor))
                && class
                    .fields()
                    .iter()
                    .all(|field| !field.is_static()
                        && (!field.has_initializer() || assembled_scalar_field(class, field)))
        })
}

impl SourceEntry {
    pub(crate) fn resolve<'a>(
        program: &'a JavaProgram,
        root: &Path,
        locator: &str,
    ) -> Result<(Self, Option<ResolvedInstanceEntry<'a>>)> {
        let diagnostic_location = locator
            .split_once('#')
            .map_or(locator, |(_, invocation)| invocation);
        let fail = |detail: &str| {
            crate::preprocess::required(
                "NORM-ENTRY",
                diagnostic_location,
                &format!("{detail}; source locator: {locator}"),
                "使用能唯一确定源码声明的工程相对路径和静态入口调用。",
            )
        };
        let (file, invocation) = locator
            .split_once('#')
            .ok_or_else(|| fail("expected project-relative Java path#static invocation"))?;
        // Insist on the canonical path spelling rather than silently cleaning it.
        if ({ let condition = file
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
            || file.contains('\\'); if !condition { normalizer_feedback::expect_condition((has_platform_path_prefix(file)), false, "unobserved condition R33"); } condition })
            || Path::new(file).extension().and_then(|ext| ext.to_str()) != Some("java")
        {
            return Err(fail("expected a project-relative .java file"));
        }
        let (invocation, signature) = match invocation.split_once('(') {
            Some((prefix, signature)) => {
                let signature = signature
                    .strip_suffix(')')
                    .filter(|sig| !sig.contains(['(', ')']))
                    .ok_or_else(|| fail("malformed source parameter signature"))?;
                let types = if signature.trim().is_empty() {
                    Vec::new()
                } else {
                    signature.split(',').map(str::trim).collect()
                };
                if types.iter().any(|ty| ty.is_empty()) {
                    return Err(fail("empty source parameter type"));
                }
                (prefix, Some(types))
            }
            None => (invocation, None),
        };
        let (qualified_owner, method_name) = invocation
            .rsplit_once('.')
            .ok_or_else(|| fail("expected Class.method or Class.FIELD.method"))?;
        if method_name.starts_with("<lambda:") {
            return Err(fail("local lambda helper is not a source-declared entry"));
        }
        let method_owner = program.find_class(qualified_owner);
        let receiver_root = qualified_owner.rsplit_once('.').and_then(|(owner, name)| {
            let class = program.find_class(owner)?;
            let field = class.fields().iter().find(|field| field.name() == name)?;
            Some((class, field))
        });
        let (class, receiver_field) = match (method_owner, receiver_root) {
            (Some(class), None) => (class, None),
            (_, Some((class, field))) => (class, Some(field)),
            (None, None) => return Err(fail("undeclared invocation root class or receiver")),
        };
        let root_name = class.full_name();
        let declaration_file = class.source_file();
        if Path::new(declaration_file).strip_prefix(root).ok() != Some(Path::new(file)) {
            return Err(fail("file does not declare the invocation root class"));
        }
        let (target_class, declared_members, receiver) = if let Some(field) = receiver_field {
            let JavaType::Class(target) = field.java_type() else {
                return Err(fail("receiver field must have a named class type"));
            };
            let (allocated, args) = match field.initializer() {
                Some(JavaExpr::New {
                    java_type: JavaType::Class(allocated),
                    args,
                }) if field.is_static() && field.is_final() => (allocated, args),
                _ => {
                    return Err(fail(
                        "receiver field must be static final with a matching explicit constructor",
                    ))
                }
            };
            let declaration = program
                .find_class(allocated)
                .ok_or_else(|| fail("missing receiver assembly type"))?;
            let declared_members = if allocated != target {
                let interface = program
                    .find_class(target)
                    .filter(|interface| super::plain_source_interface(interface))
                    .filter(|_| {
                        super::implements_specialization(program, declaration, field.java_type())
                    })
                    .ok_or_else(|| {
                        fail("receiver constructor does not implement the field's declared interface")
                    })?;
                Some(
                    super::effective_interface_members(program, [interface])
                        .ok_or_else(|| fail("receiver field interface members are not closed"))?,
                )
            } else {
                None
            };
            for port in declaration
                .fields()
                .iter()
                .filter(|field| crate::admission::source_ports::marked(declaration, field))
            {
                crate::admission::source_ports::endpoint_declaration(program, port)?;
            }
            let mut receiver = SourceReceiver {
                owner: root_name.clone(),
                field: field.name().into(),
                assembly_fields: BTreeSet::new(),
                links: BTreeMap::new(),
                scalar_fields: BTreeMap::new(),
                port_arguments: BTreeMap::new(),
                startup_setters: BTreeSet::new(),
            };
            let fields = SourceReceiver::certify(program, class, declaration, args)
                .map_err(|detail| fail(&detail))?;
            fields.validate_assembled_ports(program, declaration, args)?;
            if !fields.dependencies.is_empty() {
                receiver.links.insert(field.name().into(), fields.dependencies);
            }
            receiver.scalar_fields = fields.scalars;
            receiver.port_arguments = fields.port_arguments;
            receiver
                .certify_static_assembly(program, class)
                .map_err(|detail| fail(&detail))?;
            (declaration, declared_members, Some(receiver))
        } else {
            (class, None, None)
        };
        let compatible = target_class
            .methods()
            .iter()
            .enumerate()
            .filter(|(_, method)| {
                !method.is_constructor()
                    && method.name() == method_name
                    && method.is_static() == receiver.is_none()
                    && declared_members.as_ref().is_none_or(|members| {
                        members
                            .iter()
                            .any(|(_, _, declared)| super::override_matches(declared, method))
                    })
            });
        let overloaded = compatible.clone().nth(1).is_some();
        let mut candidates = compatible.filter(|(_, method)| {
            signature.as_ref().is_none_or(|types| {
                method
                    .params()
                    .iter()
                    .map(|(ty, _)| java_type_spelling(ty))
                    .eq(types.iter().copied().map(str::to_owned))
            })
        });
        let (index, method) = candidates.next().ok_or_else(|| {
            fail("no entry method matches the invocation and source parameter signature")
        })?;
        if candidates.next().is_some() {
            return Err(crate::preprocess::required(
                "NORM-OVERLOAD",
                invocation,
                "ambiguous entry method",
                "入口需要显式的 Java 源码参数类型签名。",
            ));
        }
        if receiver.is_some()
            && !crate::admission::instance_member_visible(class, target_class, method)
        {
            let reason = if target_class.package() == class.package() {
                "private receiver entry is not accessible from the assembly class"
            } else {
                "cross-package receiver entry must name a public method"
            };
            return Err(fail(reason));
        }

        // The caller may include a redundant signature. PERS identifies
        // the bound declaration, not the spelling used to request it.
        let canonical_root = receiver.as_ref().map_or(root_name.clone(), |receiver| {
            format!("{root_name}.{}", receiver.field)
        });
        let signature = if overloaded {
            format!(
                "({})",
                method
                    .params()
                    .iter()
                    .map(|(ty, _)| java_type_spelling(ty))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            String::new()
        };
        let instance = receiver.as_ref().map(|_| ResolvedInstanceEntry {
            owner: target_class,
            method,
        });
        Ok((
            Self {
                locator: locator.into(),
                canonical_function: format!("{file}#{canonical_root}.{method_name}{signature}"),
                project_root: root.to_path_buf(),
                target: crate::admission::method_key(target_class, index, method),
                receiver,
            },
            instance,
        ))
    }
}

fn java_type_spelling(ty: &JavaType) -> String {
    match ty {
        JavaType::Primitive(name) | JavaType::Class(name) => name.clone(),
        JavaType::Array(element) => format!("{}[]", java_type_spelling(element)),
        JavaType::Generic(name, args) => format!(
            "{name}<{}>",
            args.iter()
                .map(java_type_spelling)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        JavaType::Void => "void".into(),
    }
}
