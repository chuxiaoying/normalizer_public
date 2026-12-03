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
    // The allocation's nominal class may differ from the method's owner.
    pub(crate) allocated: String,
    pub(crate) assembly_fields: BTreeSet<String>,
    // The key is the real static receiver field and its injected member,
    // not the service class name (two roots may have the same class).
    links: BTreeMap<String, BTreeMap<String, AssemblyLink>>,
    scalar_fields: BTreeMap<String, JavaExpr>,
    pub(crate) port_arguments: BTreeMap<String, usize>,
    pub(crate) startup_setters: BTreeSet<String>,
    pub(crate) startup_checks: Vec<StartupCheck>,
    checked_auxiliary_startups: BTreeSet<String>,
}

#[derive(Debug)]
pub(crate) struct StartupCheck {
    pub(crate) owner: String,
    pub(crate) body: StartupCheckBody,
}

#[derive(Debug)]
pub(crate) enum StartupCheckBody {
    Block(Vec<JavaStatement>),
    StaticCall {
        target: String,
        primary: StartupReference,
        arguments: Vec<StartupArgument>,
    },
    ScalarFieldWrite {
        receiver: StartupReference,
        field: String,
        value: StartupScalarValue,
    },
    ConfiguredDependency {
        receiver: StartupReference,
        fields: BTreeMap<String, JavaExpr>,
    },
}

#[derive(Debug)]
pub(crate) enum StartupScalarValue {
    Literal(JavaExpr),
    Call {
        target: String,
        arguments: Vec<JavaExpr>,
    },
}

#[derive(Debug)]
pub(crate) struct StartupReference {
    pub(crate) field: String,
    pub(crate) nominal: String,
}

#[derive(Debug)]
pub(crate) enum StartupArgument {
    Reference(StartupReference),
    Null,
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
pub(crate) struct ConstructorFields {
    pub(crate) dependencies: BTreeMap<String, AssemblyLink>,
    pub(crate) scalars: BTreeMap<String, JavaExpr>,
    pub(crate) port_arguments: BTreeMap<String, usize>,
}

impl ConstructorFields {
    fn covers_immutable_field(&self, owner: &JavaClass, field: &JavaField) -> bool {
        field.is_static()
            || super::source_ports::marked(owner, field)
            || field.is_final()
                && !super::entry_state(owner, field)
                && (self.scalars.contains_key(field.name())
                    || self.dependencies.contains_key(field.name()))
    }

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

fn immutable_field_initializer<'a>(
    class: &JavaClass,
    field: &'a JavaField,
) -> Option<&'a JavaExpr> {
    field.initializer().filter(|value| {
        !field.is_static()
            && field.is_final()
            && !super::entry_state(class, field)
            && plain_or_nullable_field(class, field)
            && super::accepts_field_initializer(field.java_type(), value)
    })
}

pub(super) fn startup_scalar_type(ty: &JavaType) -> bool {
    StartupType::scalar(ty).is_some()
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum StartupType {
    Int,
    Long,
    Boolean,
    Reference,
    Null,
}

impl StartupType {
    fn scalar(ty: &JavaType) -> Option<Self> {
        let JavaType::Primitive(ty) = ty else {
            return None;
        };
        Some(match ty.as_str() {
            "int" => Self::Int,
            "long" => Self::Long,
            "boolean" => Self::Boolean,
            _ => return None,
        })
    }

    fn is_integer(self) -> bool {
        matches!(self, Self::Int | Self::Long)
    }
}

/// Class startup may initialize its own closed integer slots and run local
/// checks. The engine performs these operations at the first active use.
pub(crate) fn closed_class_startup(program: &JavaProgram, class: &JavaClass) -> bool {
    class.supertype().is_none()
        && class.interfaces().is_empty()
        && class.enum_members().is_none()
        && class
            .static_initializers()
            .iter()
            .all(|(_, block)| closed_startup_body(program, block, BTreeMap::new(), Some(class)))
}

pub(crate) fn closed_static_write<'a>(
    class: &JavaClass,
    statement: &'a JavaStatement,
    is_local: impl FnOnce(&str) -> bool,
) -> Option<(&'a str, &'a JavaExpr)> {
    let JavaStatement::Assign {
        target: JavaExpr::Ident(name),
        value,
        is_compound: false,
    } = statement
    else {
        return None;
    };
    if is_local(name) {
        return None;
    }
    let field = class.fields().iter().find(|field| field.name() == name)?;
    if !super::uninitialized_static_integer(field)
        || !matches!(
            super::integral_source(field.java_type()),
            Some(super::IntegralSource::Int)
        )
    {
        return None;
    }
    super::static_constants::checked_int(value, &BTreeMap::new())?;
    Some((name, value))
}

fn closed_startup_check(program: &JavaProgram, block: &[JavaStatement]) -> bool {
    closed_startup_body(program, block, BTreeMap::new(), None)
}

fn startup_scalar_value(
    program: &JavaProgram,
    owner: &JavaClass,
    expected: &JavaType,
    value: &JavaExpr,
) -> Option<StartupScalarValue> {
    if matches!(
        assembly_argument(program, owner, expected, value),
        Some(AssemblyArgument::Literal)
    ) {
        return Some(StartupScalarValue::Literal(value.clone()));
    }
    let JavaExpr::MethodCall {
        target: None,
        method,
        args,
    } = value
    else {
        return None;
    };
    let (target, helper) = super::named_method_for_arity(owner, method, args.len())?;
    if !helper.is_static()
        || helper.return_type() != expected
        || !helper.type_parameters().is_empty()
        || !helper.annotations().is_empty()
        || !startup_throws_admitted(program, helper)
    {
        return None;
    }
    let mut locals = BTreeMap::new();
    for ((ty, name), value) in helper.params().iter().zip(args) {
        if !helper.param_annotations(name).is_empty()
            || !matches!(
                assembly_argument(program, owner, ty, value),
                Some(AssemblyArgument::Literal)
            )
        {
            return None;
        }
        locals.insert(name.as_str(), StartupType::scalar(ty)?);
    }
    let (JavaStatement::Return(Some(returned)), prefix) = helper.body()?.split_last()? else {
        return None;
    };
    let mut slots = locals
        .keys()
        .map(|name| (*name, (*name).into()))
        .collect::<BTreeMap<_, _>>();
    if !closed_startup_body(program, prefix, locals, None) {
        return None;
    }
    for statement in prefix {
        if let JavaStatement::VarDecl { name, .. } = statement {
            slots.insert(name.as_str(), name.clone());
        }
    }
    startup_scalar_expression(returned, &slots)?;
    Some(StartupScalarValue::Call {
        target,
        arguments: args.clone(),
    })
}

fn closed_startup_body<'a>(
    program: &JavaProgram,
    block: &'a [JavaStatement],
    mut locals: BTreeMap<&'a str, StartupType>,
    static_owner: Option<&JavaClass>,
) -> bool {
    fn operand_type(value: &JavaExpr, locals: &BTreeMap<&str, StartupType>) -> Option<StartupType> {
        match value {
            JavaExpr::Lit(JavaLit::Int(_)) => Some(StartupType::Int),
            JavaExpr::Lit(JavaLit::Long(_)) => Some(StartupType::Long),
            JavaExpr::Lit(JavaLit::Bool(_)) => Some(StartupType::Boolean),
            JavaExpr::Lit(JavaLit::Null) => Some(StartupType::Null),
            JavaExpr::Ident(name) => locals.get(name.as_str()).copied(),
            _ => None,
        }
    }

    fn guard(value: &JavaExpr, locals: &BTreeMap<&str, StartupType>) -> bool {
        if let JavaExpr::BinOp { op, left, right } = value {
            use JavaBinOp::*;
            use StartupType::{Boolean, Null, Reference};
            if matches!(op, And | Or) {
                return guard(left, locals) && guard(right, locals);
            }
            let (Some(left), Some(right)) =
                (operand_type(left, locals), operand_type(right, locals))
            else {
                return false;
            };
            let integers = left.is_integer() && right.is_integer();
            return match op {
                Eq | Ne => {
                    integers
                        || matches!(
                            (left, right),
                            (Boolean, Boolean) | (Reference | Null, Null) | (Null, Reference)
                        )
                }
                Lt | Le | Gt | Ge => integers,
                _ => false,
            };
        }
        operand_type(value, locals) == Some(StartupType::Boolean)
    }

    block.iter().all(|step| match step {
        JavaStatement::VarDecl {
            java_type: JavaType::Primitive(ty),
            name,
            initializer: Some(value),
            nullable: None,
            ..
        } => {
            use StartupType::*;
            let to = match ty.as_str() {
                "int" => Int,
                "long" => Long,
                "boolean" => Boolean,
                _ => return false,
            };
            operand_type(value, &locals)
                .is_some_and(|from| from == to || (from == Int && to == Long))
                && locals.insert(name.as_str(), to).is_none()
        }
        JavaStatement::If {
            cond,
            then_block,
            else_block: None,
        } => {
            let [JavaStatement::Throw(value)] = then_block.as_slice() else {
                return false;
            };
            guard(cond, &locals)
                && super::native_throw_source(program, value).is_some_and(|(class, payload)| {
                    normalizer_ir::exception_catalog::builtin_unchecked_exception(class)
                        && payload.is_none_or(|value| {
                            matches!(value, JavaExpr::Lit(JavaLit::Str(_) | JavaLit::StrUnits(_)))
                        })
                })
        }
        JavaStatement::Assign { .. } => static_owner.is_some_and(|owner| {
            closed_static_write(owner, step, |name| locals.contains_key(name)).is_some()
        }),
        _ => false,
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

fn startup_reference(root: &JavaClass, name: &str) -> Option<StartupReference> {
    let field = root
        .fields()
        .iter()
        .find(|field| field.name() == name && field.is_static())?;
    let JavaExpr::New {
        java_type: JavaType::Class(nominal),
        ..
    } = field.initializer()?
    else {
        return None;
    };
    Some(StartupReference {
        field: name.into(),
        nominal: nominal.clone(),
    })
}

impl SourceReceiver {
    pub(super) fn covers_static_startup(&self, class: &JavaClass) -> bool {
        let owner = class.full_name();
        self.owner == owner || self.checked_auxiliary_startups.contains(&owner)
    }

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

    fn certify_startup_static_call(
        &mut self,
        program: &JavaProgram,
        root: &JavaClass,
        initialized: &BTreeMap<&str, &JavaType>,
        receiver: &JavaExpr,
        name: &str,
        args: &[JavaExpr],
    ) -> Result<bool> {
        let Some(field) = assembled_receiver(receiver, initialized) else {
            return Ok(false);
        };
        let Some(JavaType::Class(owner)) = initialized.get(field).copied() else {
            return Ok(false);
        };
        let Some(holder) = program
            .find_class(owner)
            .filter(|class| !class.is_interface())
        else {
            return Ok(false);
        };
        let Some((target, method)) = super::named_method_for_arity(holder, name, args.len())
            .filter(|(_, method)| method.is_static())
        else {
            return Ok(false);
        };

        let invalid = || {
            "static startup call needs a visible, closed void method and checked arguments"
                .to_owned()
        };
        if *method.return_type() != JavaType::Void
            || !super::instance_member_visible(root, holder, method)
            || !startup_throws_admitted(program, method)
            || !method.annotations().is_empty()
        {
            return Err(invalid());
        }
        let mut locals = BTreeMap::new();
        let mut arguments = Vec::new();
        for ((expected, parameter), actual) in method.params().iter().zip(args) {
            if !matches!(expected, JavaType::Class(name) if program.find_class(name).is_some_and(|class| !class.is_interface()))
                || !method.param_annotations(parameter).is_empty()
            {
                return Err(invalid());
            }
            let argument = if matches!(actual, JavaExpr::Lit(JavaLit::Null)) {
                StartupArgument::Null
            } else {
                let JavaExpr::Ident(field) = actual else {
                    return Err(invalid());
                };
                if initialized.get(field.as_str()).copied() != Some(expected) {
                    return Err(invalid());
                }
                StartupArgument::Reference(startup_reference(root, field).ok_or_else(invalid)?)
            };
            locals.insert(parameter.as_str(), StartupType::Reference);
            arguments.push(argument);
        }
        if !method
            .body()
            .is_some_and(|body| closed_startup_body(program, body, locals, None))
        {
            return Err(invalid());
        }
        self.startup_checks.push(StartupCheck {
            owner: self.owner.clone(),
            body: StartupCheckBody::StaticCall {
                target,
                primary: startup_reference(root, field).ok_or_else(invalid)?,
                arguments,
            },
        });
        Ok(true)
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
        ) {
            return Err("static assembly setter needs an exact source dependency".into());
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
        admits_static_startup: bool,
    ) -> Result<ConstructorFields> {
        if class.is_interface()
            || class.is_abstract()
            || !inert_receiver_ancestors(program, class)
            || (!class.static_initializers().is_empty() && !admits_static_startup)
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
                        nullable: nullable.clone(),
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
                if declaration.is_final() && declaration.has_initializer() {
                    return Err(
                        "receiver constructor cannot reassign an initialized final field".into(),
                    );
                }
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
        for declaration in class.fields() {
            if let Some(value) = immutable_field_initializer(class, declaration).filter(|value| {
                !matches!(value, JavaExpr::Lit(JavaLit::Null))
                    || super::nullable_text_field(class, declaration)
            }) {
                fields
                    .scalars
                    .insert(declaration.name().into(), value.clone());
            }
        }
        // Executable uses of plain receiver fields are rejected by the
        // scope-aware source gate; an unused declaration need not become E.
        Ok(fields)
    }
    fn certify_auxiliary_startup(
        &mut self,
        program: &JavaProgram,
        root: &JavaClass,
        ty: &JavaType,
        allocation: &JavaExpr,
    ) -> Option<()> {
        let class = dependency_allocation_class(program, ty, allocation)?;
        let owner = class.full_name();
        let blocks = class.static_initializers();
        if owner == self.owner || blocks.is_empty() {
            return None;
        }
        Self::certify(program, root, class, &[], true).ok()?;
        if !blocks
            .iter()
            .all(|(_, block)| closed_startup_check(program, block))
        {
            return None;
        }
        if self.checked_auxiliary_startups.insert(owner.clone()) {
            self.startup_checks
                .extend(blocks.iter().map(|(_, block)| StartupCheck {
                    owner: owner.clone(),
                    body: StartupCheckBody::Block(block.clone()),
                }));
        }
        Some(())
    }

    fn certify_configured_dependency(
        &mut self,
        program: &JavaProgram,
        root: &JavaClass,
        field: &JavaField,
        allocation: &JavaExpr,
    ) -> Option<()> {
        let JavaExpr::New {
            java_type: actual @ JavaType::Class(name),
            args,
        } = allocation
        else {
            return None;
        };
        let class = program.find_class(name)?;
        if !assembly_dependency_assignable(program, field.java_type(), actual, class)
            || class.fields().is_empty()
        {
            return None;
        }
        let fields = Self::certify(program, root, class, args, false).ok()?;
        if !fields.dependencies.is_empty() || fields.scalars.len() != class.fields().len() {
            return None;
        }
        self.startup_checks.push(StartupCheck {
            owner: self.owner.clone(),
            body: StartupCheckBody::ConfiguredDependency {
                receiver: startup_reference(root, field.name())?,
                fields: fields.scalars,
            },
        });
        Some(())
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
                            || self.certify_auxiliary_startup(program, root, field.java_type(), arg).is_some()
                            || self.certify_configured_dependency(program, root, field, arg).is_some()
                    });
                    if !plain_or_nullable_field(root, field) || !allocated {
                        return Err("unverified auxiliary static assembly field".into());
                    }
                }
                initialized.insert(field.name(), field.java_type());
                self.assembly_fields.insert(field.name().into());
            }
            next = *fields_before;
            if closed_startup_check(program, block) {
                self.startup_checks.push(StartupCheck {
                    owner: self.owner.clone(),
                    body: StartupCheckBody::Block(block.clone()),
                });
                continue;
            }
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
                    if !self.certify_startup_static_call(
                        program, root, &initialized, target, method, &arguments,
                    )? {
                        self.certify_setter(program, root, &initialized, target, method, &arguments)?;
                    }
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
                if receiver != self.field && startup_scalar_type(assigned_type) {
                    let allocation = root
                        .fields()
                        .iter()
                        .find(|field| field.name() == receiver)
                        .filter(|field| {
                            field.initializer().is_some_and(|value| {
                                assembly_allocation(program, field.java_type(), value)
                            })
                        })
                        .filter(|_| {
                            declaration.fields().iter().all(|field| {
                                !field.is_static()
                                    && startup_scalar_type(field.java_type())
                                    && field.annotations().is_empty()
                            })
                        })
                        .and_then(|field| startup_reference(root, field.name()))
                        .ok_or(
                            "scalar startup write needs a default-constructed scalar dependency",
                        )?;
                    let value = startup_scalar_value(program, root, assigned_type, value).ok_or(
                        "scalar startup write needs a checked literal or closed source computation",
                    )?;
                    self.startup_checks.push(StartupCheck {
                        owner: self.owner.clone(),
                        body: StartupCheckBody::ScalarFieldWrite {
                            receiver: allocation,
                            field: field.clone(),
                            value,
                        },
                    });
                    continue;
                }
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
        // Injection binds an identity that can acquire its configuration from
        // the constructor or from a later write in the same startup.
        for link in self.links.values().flat_map(|members| members.values()) {
            let AssemblyObject::StaticField(field) = &link.object else {
                continue;
            };
            let dependency = program
                .find_class(&link.target_class)
                .ok_or("missing statically assembled dependency")?;
            if !dependency.fields().is_empty()
                && !self.startup_checks.iter().any(|check| {
                    matches!(&check.body,
                        StartupCheckBody::ScalarFieldWrite { receiver, .. }
                        | StartupCheckBody::ConfiguredDependency { receiver, .. }
                        if receiver.field == *field)
                })
            {
                return Err(
                    "static assembly setter needs a stateless or configured scalar dependency"
                        .into(),
                );
            }
        }
        Ok(())
    }
}

/// Recognize a static singleton with a checked startup independently of
/// whether it is the selected entry receiver.
pub(crate) fn inert_singleton(program: &JavaProgram, owner: &JavaClass, field: &JavaField) -> bool {
    inert_singleton_assembly(program, owner, field).is_some()
}

// A factory in the singleton's own class can certify the same startup
// allocation when its entire body is one return of that allocation.
fn singleton_factory_allocation<'a>(
    program: &JavaProgram,
    owner: &'a JavaClass,
    declared: &JavaType,
    initializer: &JavaExpr,
) -> Option<&'a JavaExpr> {
    let JavaExpr::MethodCall {
        target,
        method,
        args,
    } = initializer
    else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    if let Some(qualifier) = target {
        let JavaExpr::Ident(name) = qualifier.as_ref() else {
            return None;
        };
        if *name != owner.full_name() || owner.fields().iter().any(|field| field.name() == name) {
            return None;
        }
    }
    let (_, factory) = super::named_method_for_arity(owner, method, 0)?;
    if !factory.is_static()
        || !factory.type_parameters().is_empty()
        || !factory.annotations().is_empty()
        || !startup_throws_admitted(program, factory)
    {
        return None;
    }
    let [JavaStatement::Return(Some(
        allocation @ JavaExpr::New {
            java_type: actual @ JavaType::Class(name),
            ..
        },
    ))] = factory.body()?
    else {
        return None;
    };
    let allocated = program.find_class(name)?;
    let returned = factory.return_type();
    if !assembly_dependency_assignable(program, returned, actual, allocated) {
        return None;
    }
    if returned != declared {
        let JavaType::Class(returned_class) = returned else {
            return None;
        };
        let returned_class = program.find_class(returned_class)?;
        if !assembly_dependency_assignable(program, declared, returned, returned_class) {
            return None;
        }
    }
    Some(allocation)
}

pub(super) fn inert_superclass_startup(program: &JavaProgram, owner: &JavaClass) -> bool {
    if owner.supertype().is_none() {
        return true;
    }
    // Reading the holder's static field initializes its superclass chain,
    // but it never constructs a holder or runs any parent instance code.
    super::source_class_chain(program, owner)
        .skip(1)
        .take_while(|parent| {
            parent.static_initializers().is_empty()
                && parent.interfaces().is_empty()
                && parent.record_static_fields().is_empty()
                && !parent.fields().iter().any(JavaField::is_static)
        })
        .last()
        .is_some_and(|root| root.supertype().is_none())
}

fn inert_receiver_ancestors(program: &JavaProgram, class: &JavaClass) -> bool {
    if !inert_superclass_startup(program, class) {
        return false;
    }
    let chain = super::source_class_chain(program, class);
    chain.clone().zip(chain.skip(1)).all(|(child, parent)| {
        // Entry assembly only carries fields of the certified receiver.
        parent.fields().is_empty()
            && inert_implicit_super_constructor(program, child, parent)
    })
}

pub(super) fn inert_implicit_super_constructor(
    program: &JavaProgram,
    child: &JavaClass,
    parent: &JavaClass,
) -> bool {
    parent.instance_initializers().is_empty()
        && (!parent.methods().iter().any(JavaMethod::is_constructor)
            || super::constructor_for_arity(parent, 0).is_some_and(|(_, constructor)| {
                constructor.body().is_some_and(<[JavaStatement]>::is_empty)
                    && constructor.annotations().is_empty()
                    && super::instance_member_visible(child, parent, constructor)
                    && startup_throws_admitted(program, constructor)
            }))
}

fn inert_singleton_assembly<'a>(
    program: &'a JavaProgram,
    owner: &JavaClass,
    field: &JavaField,
) -> Option<(&'a JavaClass, ConstructorFields)> {
    if !field.is_static()
        || !field.is_final()
        || !plain_or_nullable_field(owner, field)
        || (!owner.static_initializers().is_empty() && !closed_class_startup(program, owner))
        || !inert_superclass_startup(program, owner)
    {
        return None;
    }
    let JavaType::Class(_) = field.java_type() else {
        return None;
    };
    let initializer = field.initializer()?;
    let allocation = match initializer {
        JavaExpr::New { .. } => initializer,
        _ => singleton_factory_allocation(program, owner, field.java_type(), initializer)?,
    };
    let JavaExpr::New {
        java_type: actual @ JavaType::Class(target),
        args,
    } = allocation
    else {
        return None;
    };
    let class = program.find_class(target)?;
    if !assembly_dependency_assignable(program, field.java_type(), actual, class) {
        return None;
    }
    let mut fields = SourceReceiver::certify(program, owner, class, args, false).ok()?;
    fields.validate_assembled_ports(program, class, args).ok()?;
    for field in class.fields() {
        if let Some(initializer) = immutable_field_initializer(class, field) {
            fields
                .scalars
                .entry(field.name().into())
                .or_insert_with(|| initializer.clone());
        }
    }
    if (!fields.dependencies.is_empty() || !fields.scalars.is_empty())
        && !class
            .fields()
            .iter()
            .all(|field| fields.covers_immutable_field(class, field))
    {
        return None;
    }
    Some((class, fields))
}

pub(crate) struct InertCallReceiver<'a> {
    pub(crate) declared: &'a JavaClass,
    pub(crate) allocated: &'a JavaClass,
    pub(crate) fields: ConstructorFields,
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
    let (allocated, fields) = inert_singleton_assembly(program, owner, field)?;
    // A distinct static receiver may use its certified external bindings.
    // A mutable E snapshot needs a separate rooted identity and is not
    // interchangeable with the selected entry receiver's existing state.
    if allocated
        .fields()
        .iter()
        .any(|field| !fields.covers_immutable_field(allocated, field))
    {
        return None;
    }
    let JavaType::Class(declared) = field.java_type() else {
        return None;
    };
    Some(InertCallReceiver {
        declared: program.find_class(declared)?,
        allocated,
        fields,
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
            let signature = super::interface_call_signature(program, self.declared, name, arity, selected)?;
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
    let class = dependency_allocation_class(program, declared, arg)?;
    SourceReceiver::certify(program, caller, class, &[], false).ok()?;
    Some(class)
}

fn dependency_allocation_class<'a>(
    program: &'a JavaProgram,
    declared: &JavaType,
    arg: &JavaExpr,
) -> Option<&'a JavaClass> {
    let JavaExpr::New {
        java_type: actual @ (JavaType::Class(name) | JavaType::Generic(name, _)),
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
    if matches!(actual, JavaType::Generic(..)) {
        return super::generic_product::same_instantiation(program, declared, actual);
    }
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
                && !class.is_abstract()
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
        let (target_class, published_class, declared_members, receiver) = if let Some(field) = receiver_field {
            let JavaType::Class(target) = field.java_type() else {
                return Err(fail("receiver field must have a named class type"));
            };
            let (allocated, args) = match field.initializer() {
                Some(JavaExpr::New {
                    java_type: JavaType::Class(allocated),
                    args,
                }) if field.is_static() => (allocated, args),
                _ => {
                    return Err(fail(
                        "receiver field must be static with a matching explicit constructor",
                    ))
                }
            };
            let declaration = program
                .find_class(allocated)
                .ok_or_else(|| fail("missing receiver assembly type"))?;
            let (published_class, declared_members) = if allocated != target {
                let published = program
                    .find_class(target)
                    .ok_or_else(|| fail("missing receiver field type"))?;
                if published.is_interface() {
                    if !super::plain_source_interface(published)
                        || !super::implements_specialization(program, declaration, field.java_type())
                    {
                        return Err(fail("receiver constructor does not implement the field's declared interface"));
                    }
                    let members = super::effective_interface_members(program, [published])
                        .ok_or_else(|| fail("receiver field interface members are not closed"))?;
                    (None, Some(members))
                } else if super::source_class_chain(program, declaration)
                    .any(|owner| std::ptr::eq(owner, published))
                {
                    (Some(published), None)
                } else {
                    return Err(fail("receiver allocation is not assignable to the field's declared type"));
                }
            } else {
                (None, None)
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
                allocated: declaration.full_name(),
                assembly_fields: BTreeSet::new(),
                links: BTreeMap::new(),
                scalar_fields: BTreeMap::new(),
                port_arguments: BTreeMap::new(),
                startup_setters: BTreeSet::new(),
                startup_checks: Vec::new(),
                checked_auxiliary_startups: BTreeSet::new(),
            };
            // The selected host's initializer is certified below. Other
            // receiver types still need a separate startup proof.
            let receiver_is_host = class.full_name() == declaration.full_name();
            let fields = SourceReceiver::certify(program, class, declaration, args, receiver_is_host)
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
            (declaration, published_class, declared_members, Some(receiver))
        } else {
            (class, None, None, None)
        };
        let signature_class = published_class.unwrap_or(target_class);
        let declaration_count = if published_class.is_some() { program.classes().len() } else { 1 };
        let mut compatible: Vec<(&JavaClass, usize, &JavaMethod)> = Vec::new();
        for owner in super::source_class_chain(program, signature_class).take(declaration_count) {
            for (index, method) in owner.methods().iter().enumerate() {
                if !method.is_constructor()
                    && method.name() == method_name
                    && method.is_static() == receiver.is_none()
                    && (std::ptr::eq(owner, signature_class) || !method.is_private())
                    && declared_members.as_ref().is_none_or(|members| {
                        members.iter().any(|(_, _, declared)| super::override_matches(declared, method))
                    })
                    && (std::ptr::eq(owner, signature_class)
                        || !compatible.iter().any(|(_, _, prior)| super::same_parameters(prior, method)))
                {
                    compatible.push((owner, index, method));
                }
            }
        }
        let overloaded = compatible.len() > 1;
        let mut candidates = compatible.into_iter().filter(|(_, _, method)| {
            signature.as_ref().is_none_or(|types| {
                method
                    .params()
                    .iter()
                    .map(|(ty, _)| java_type_spelling(ty))
                    .eq(types.iter().copied().map(str::to_owned))
            })
        });
        let (declaring_class, index, method) = candidates.next().ok_or_else(|| {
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
            && !crate::admission::instance_member_visible(class, declaring_class, method)
        {
            let reason = if declaring_class.package() == class.package() {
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
        let (target, body_owner, body) = if published_class.is_some() {
            let key = super::selected_class_method(program, target_class, declaring_class, method)
                .ok_or_else(|| fail("the allocated receiver has no matching implementation"))?;
            let (name, _) = key.rsplit_once('.')
                .ok_or_else(|| fail("entry method needs a declaring class"))?;
            let owner = program.find_class(name)
                .ok_or_else(|| fail("missing entry implementation class"))?;
            let body = super::method_for_key(owner, &key)
                .ok_or_else(|| fail("missing entry implementation"))?;
            if body.return_type() != method.return_type() {
                return Err(fail("entry override requires the declared result type"));
            }
            (key, owner, body)
        } else {
            (super::method_key(declaring_class, index, method), declaring_class, method)
        };
        let instance = receiver.as_ref().map(|_| ResolvedInstanceEntry { owner: body_owner, method: body });
        Ok((
            Self {
                locator: locator.into(),
                canonical_function: format!("{file}#{canonical_root}.{method_name}{signature}"),
                project_root: root.to_path_buf(),
                target,
                receiver,
            },
            instance,
        ))
    }
}

fn java_type_spelling(ty: &JavaType) -> String {
    match ty {
        JavaType::Primitive(name) | JavaType::Class(name) => name.clone(),
        JavaType::Platform(carrier) => carrier.qualified_name().into(),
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
