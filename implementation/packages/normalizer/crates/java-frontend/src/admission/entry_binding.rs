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
        arguments: Vec<StartupReference>,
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
            || ({
                normalizer_feedback::expect_condition(field.is_final(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:134:16");
                true
            }) && ({
                normalizer_feedback::expect_condition(!super::entry_state(owner, field), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:135:20");
                true
            }) && (self.scalars.contains_key(field.name())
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
            let JavaExpr::New {
                java_type: JavaType::Class(name),
                ..
            } = &args[index]
            else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:150:92", None, None)
            };
            let allocated = program
                .find_class(name)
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
            && ({ normalizer_feedback::expect_condition(!super::entry_state(class, field), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:185:16"); true })
            && ({ normalizer_feedback::expect_condition(plain_or_nullable_field(class, field), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:186:16"); true })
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
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:208:14", None, None),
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
        match ty.as_str() {
            "int" => Some(Self::Int),
            "long" => Some(Self::Long),
            "boolean" => Some(Self::Boolean),
            _ => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] startup scalar type mapper reached an unhandled type",
                None,
                None,
            ),
        }
    }

    fn is_integer(self) -> bool {
        matches!(self, Self::Int | Self::Long)
    }
}

/// Class startup may initialize its own closed integer slots and run local
/// checks. The engine performs these operations at the first active use.
pub(crate) fn closed_class_startup(program: &JavaProgram, class: &JavaClass) -> bool {
    // A derived class can execute its own startup only when its source
    // ancestor startup is proved to establish immutable scalars and nothing
    // else. Mutable inherited startup keeps its existing assembly-only proof.
    (class.supertype().is_none()
        || (super::source_class_chain(program, class)
            .skip(1)
            .all(|owner| {
                owner
                    .fields()
                    .iter()
                    .filter(|field| field.is_static())
                    .all(JavaField::is_final)
            })
            && proven_inherited_integer_startup(program, class).is_some()))
        && ({
            normalizer_feedback::expect_condition(class.interfaces().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:243:12");
            true
        })
        && ({
            normalizer_feedback::expect_condition(class.enum_members().is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:244:12");
            true
        })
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
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:264:23", None, None)
    }
    let field = class.fields().iter().find(|field| field.name() == name)?;
    if !super::uninitialized_static_integer(field)
        || ({
            normalizer_feedback::expect_condition(!matches!(
            super::integral_source(field.java_type()),
            Some(super::IntegralSource::Int)
        ), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:269:12");
            false
        })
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
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:301:10", None, None)
    };
    let (target, helper) = super::named_method_for_arity(owner, method, args.len())?;
    if ({
        normalizer_feedback::expect_condition(!helper.is_static(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:305:8");
        false
    }) || ({
        normalizer_feedback::expect_condition(helper.return_type() != expected, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:306:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(!helper.type_parameters().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:307:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(!helper.annotations().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:308:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(!startup_throws_admitted(program, helper), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:309:12");
        false
    }) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:310:5", None, None)
    }
    let mut locals = BTreeMap::new();
    for ((ty, name), value) in helper.params().iter().zip(args) {
        if ({
            normalizer_feedback::expect_condition(!helper.param_annotations(name).is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:315:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(!matches!(
                assembly_argument(program, owner, ty, value),
                Some(AssemblyArgument::Literal)
            ), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:316:16");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:320:9", None, None)
        }
        locals.insert(name.as_str(), StartupType::scalar(ty)?);
    }
    let (JavaStatement::Return(Some(returned)), prefix) = helper.body()?.split_last()? else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:325:93", None, None)
    };
    let mut slots = locals
        .keys()
        .map(|name| (*name, (*name).into()))
        .collect::<BTreeMap<_, _>>();
    if !closed_startup_body(program, prefix, locals, None) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:332:60", None, None)
    }
    for statement in prefix {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:335:29", None, None)
    }
    startup_scalar_expression(returned, &slots)?;
    Some(StartupScalarValue::Call {
        target,
        arguments: args.clone(),
    })
}

/// Implicit construction of an empty source Error has no source work or
/// business payload to drop. Leave every other Error constructor to the
/// ordinary executable-object pipeline.
pub(super) fn closed_startup_source_error<'a>(
    program: &JavaProgram,
    owner: &JavaClass,
    statement: &'a JavaStatement,
) -> Option<&'a str> {
    let raw = super::type_only_throw_name(statement)?;
    let source = program.find_class(raw)?;
    let parent = source.supertype()?;
    (program.find_class(parent).is_none()
        && normalizer_ir::exception_catalog::builtin_exception_name(parent)
            == Some("java.lang.Error")
        && !source.is_abstract()
        && !source.is_interface()
        && !source.is_record()
        && source.enum_members().is_none()
        && source.annotations().is_empty()
        && source.interfaces().is_empty()
        && source.type_parameters().is_empty()
        && source.fields().is_empty()
        && source.record_static_fields().is_empty()
        && source.methods().is_empty()
        && source.static_initializers().is_empty()
        && source.instance_initializers().is_empty()
        && super::source_member_visible(owner, source, source.is_public_top_level(), false))
    .then_some(raw)
}

fn closed_startup_body<'a>(
    program: &JavaProgram,
    block: &'a [JavaStatement],
    mut locals: BTreeMap<&'a str, StartupType>,
    static_owner: Option<&JavaClass>,
) -> bool {
    fn operand_type(
        value: &JavaExpr,
        locals: &BTreeMap<&str, StartupType>,
        static_owner: Option<&JavaClass>,
    ) -> Option<StartupType> {
        match value {
            JavaExpr::Lit(JavaLit::Int(_)) => Some(StartupType::Int),
            JavaExpr::Lit(JavaLit::Long(_)) => Some(StartupType::Long),
            JavaExpr::Lit(JavaLit::Bool(_)) => Some(StartupType::Boolean),
            JavaExpr::Lit(JavaLit::Null) => Some(StartupType::Null),
            JavaExpr::BinOp {
                op: JavaBinOp::Add | JavaBinOp::Sub | JavaBinOp::Mul,
                left,
                right,
            } => {
                let left = operand_type(left, locals, static_owner)?;
                let right = operand_type(right, locals, static_owner)?;
                if !left.is_integer() || !right.is_integer() {
                    return None;
                }
                Some(if left == StartupType::Long || right == StartupType::Long {
                    StartupType::Long
                } else {
                    StartupType::Int
                })
            }
            JavaExpr::Ident(name) => locals.get(name.as_str()).copied().or_else(|| {
                let field = static_owner?
                    .fields()
                    .iter()
                    .find(|field| field.name() == name)?;
                (({
                    if super::uninitialized_static_integer(field) {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB entry_binding:398:18:398:60:F",
                            None,
                            None,
                        )
                    }
                }) && matches!(
                    super::integral_source(field.java_type()),
                    Some(super::IntegralSource::Int)
                ))
                .then_some(StartupType::Int)
            }),
            _ => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] startup expression has no supported operand type",
                None,
                None,
            ),
        }
    }

    fn guard(
        value: &JavaExpr,
        locals: &BTreeMap<&str, StartupType>,
        static_owner: Option<&JavaClass>,
    ) -> bool {
        if let JavaExpr::BinOp { op, left, right } = value {
            use JavaBinOp::*;
            use StartupType::{Boolean, Null, Reference};
            if matches!(op, And | Or) {
                return ({
                    if guard(left, locals, static_owner) {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB entry_binding:418:24:418:57:F",
                            None,
                            None,
                        )
                    }
                }) && guard(right, locals, static_owner);
            }
            let (Some(left), Some(right)) = (
                operand_type(left, locals, static_owner),
                operand_type(right, locals, static_owner),
            ) else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] startup binary expression failed operand binding",
                    None,
                    None,
                );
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
                _ => normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] startup binary expression has no supported operator",
                    None,
                    None,
                ),
            };
        }
        operand_type(value, locals, static_owner) == Some(StartupType::Boolean)
    }

    block.iter().all(|step| match step {
        JavaStatement::VarDecl {
            java_type,
            name,
            initializer: Some(value),
            nullable: None,
            ..
        } => {
            let Some(to) = StartupType::scalar(java_type) else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] startup cast has no supported scalar destination", None, None);
            };
            // Only assignment-compatible scalar values enter the closed
            // startup scope; widening int to long preserves the value.
            ({ if operand_type(value, &locals, static_owner).is_some_and(|from| {
                from == to || matches!((from, to), (StartupType::Int, StartupType::Long))
            }) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN entry_binding:490:13:492:15:F", None, None) } }) && locals.insert(name.as_str(), to).is_none()
        }
        JavaStatement::If {
            cond,
            then_block,
            else_block: None,
        } => {
            let [statement @ JavaStatement::Throw(value)] = then_block.as_slice() else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:416:76", None, None) };
            ({ if guard(cond, &locals, static_owner) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB entry_binding:465:13:465:47:F", None, None) } })
                && (static_owner.is_some_and(|owner| {
                        closed_startup_source_error(program, owner, statement).is_some()
                    })
                    || super::native_throw_source(program, value).is_some_and(|(class, payload)| {
                    ({
                        if normalizer_ir::exception_catalog::builtin_unchecked_exception(&class) {
                            true
                        } else if program.find_class(&class).and_then(JavaClass::supertype)
                            .is_some_and(normalizer_ir::exception_catalog::builtin_unchecked_exception)
                        {
                            true
                        } else {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:421:21", None, None)
                        }
                    })
                        && payload.is_none_or(|value| {
                            matches!(value, JavaExpr::Lit(JavaLit::Str(_) | JavaLit::StrUnits(_)))
                        })
                }))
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
    ({ normalizer_feedback::expect_condition(ancestors.last().is_some_and(|root| root.supertype().is_none()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:444:5"); true })
        && ancestors.into_iter().all(|class| {
            ({ normalizer_feedback::expect_condition(class.interfaces().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:446:13"); true })
                && ({ normalizer_feedback::expect_condition(class.static_initializers().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:447:20"); true })
                && class.fields().iter().all(|field| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:448:54", None, None))
        })
}

/// An identity cast preserves both the static field and the class used for member lookup.
fn assembled_receiver<'a>(
    expression: &'a JavaExpr,
    initialized: &BTreeMap<&str, &JavaType>,
) -> Option<&'a str> {
    match expression {
        JavaExpr::Ident(name) => Some(name),
        JavaExpr::Cast {
            target_type,
            operand,
        } => {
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
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:476:10", None, None)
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
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:528:14", None, None)
        };
        let Some((target, method)) = super::named_method_for_arity(holder, name, args.len())
            .filter(|(_, method)| method.is_static())
        else {
            return Ok(false);
        };

        let invalid = || -> String {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:509:23", None, None)
        };
        if ({
            normalizer_feedback::expect_condition(*method.return_type() != JavaType::Void, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:541:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(!super::instance_member_visible(root, holder, method), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:542:16");
            false
        }) || ({
            normalizer_feedback::expect_condition(!startup_throws_admitted(program, method), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:543:16");
            false
        }) || ({
            normalizer_feedback::expect_condition(!method.annotations().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:544:16");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:545:9", None, None)
        }
        let mut locals = BTreeMap::new();
        let mut arguments = Vec::new();
        for ((expected, parameter), actual) in method.params().iter().zip(args) {
            if ({
                normalizer_feedback::expect_condition(!matches!(expected, JavaType::Class(name) if ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(program.find_class(name).is_some_and(|class| !class.is_interface()), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:521:102"); true }), true, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:518:102"); true }), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:518:102"); true })), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:551:16");
                false
            }) || ({
                normalizer_feedback::expect_condition(!method.param_annotations(parameter).is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:552:20");
                false
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:553:13", None, None)
            }
            let argument = if matches!(actual, JavaExpr::Lit(JavaLit::Null)) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:556:78", None, None)
            } else {
                let JavaExpr::Ident(field) = actual else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:559:58", None, None)
                };
                if initialized.get(field.as_str()).copied() != Some(expected) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:562:79", None, None)
                }
                startup_reference(root, field).ok_or_else(invalid)?
            };
            locals.insert(parameter.as_str(), StartupType::Reference);
            arguments.push(argument);
        }
        if !method
            .body()
            .is_some_and(|body| closed_startup_body(program, body, locals, None))
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:573:9", None, None)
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
            return Err("static assembly setter needs a named receiver and one argument".into());
        };
        let Some(JavaType::Class(owner)) = initialized.get(receiver).copied() else {
            return Err("static assembly setter receiver used before its declaration".into());
        };
        let holder = program
            .find_class(owner)
            .ok_or("missing static assembly setter owner")?;
        let (key, name) = crate::admission::named_method_for_arity(holder, method, 1)
            .filter(|(_, setter)| {
                ({ normalizer_feedback::expect_condition(!setter.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:609:17"); true })
                    && crate::admission::instance_member_visible(root, holder, setter)
                    && ({ normalizer_feedback::expect_condition(startup_throws_admitted(program, setter), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:611:24"); true })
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
            return (({ normalizer_feedback::expect_condition(receiver == self.field, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:625:21"); true })
                && ({ normalizer_feedback::expect_condition(super::entry_state(holder, assigned), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:626:20"); true })
                && matches!(
                    assembly_argument(program, root, assigned.java_type(), argument),
                    Some(AssemblyArgument::Literal)
                ))
            .then_some(())
            .ok_or_else(|| "static assembly setter requires a compatible entry-state literal".into());
        };
        if !plain_or_nullable_field(holder, assigned) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:634:55", None, None)
        }
        let Some(actual @ JavaType::Class(target)) = initialized.get(operand.as_str()).copied()
        else {
            return Err("static assembly setter dependency used before its declaration".into());
        };
        let dependency = program
            .find_class(target)
            .ok_or("missing statically assembled dependency")?;
        if !assembly_dependency_assignable(program, assigned.java_type(), actual, dependency) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:648:11", None, None)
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

    fn port_left_unbound_by_super_assignment(
        program: &JavaProgram,
        class: &JavaClass,
        arity: usize,
    ) -> bool {
        if class.supertype().is_none()
            || ({
                if !class.instance_initializers().is_empty() {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB entry_binding:726:16:726:57:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
            || !class.fields().iter().any(|field| {
                !field.is_static()
                    && ({
                        if !field.has_initializer() {
                            true
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB entry_binding:729:24:729:48:F",
                                None,
                                None,
                            )
                        }
                    })
                    && super::source_ports::marked(class, field)
            })
        {
            return false;
        }
        let Some((_, constructor)) = super::constructor_for_arity(class, arity) else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] startup allocation has no constructor at the selected arity",
                None,
                None,
            );
        };
        let Some(body) = constructor.body() else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] startup allocation constructor has no body",
                None,
                None,
            );
        };
        // Binding a parent's field cannot initialize an identically named
        // child field. Prove there is no delegation, call, or initializer
        // that could write the child's field by another path.
        ({
            if !body.is_empty() {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB entry_binding:744:9:744:25:F",
                    None,
                    None,
                )
            }
        }) && ({
            if body.iter().all(|statement| {
            matches!(statement,
                JavaStatement::Assign {
                    target: JavaExpr::FieldAccess { target, .. },
                    value: JavaExpr::Ident(parameter), is_compound: false,
                } if matches!(target.as_ref(), JavaExpr::Ident(name) if ({ if name == "super" { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN entry_binding:827:73:827:88:F", None, None) } }))
                    && ({ if constructor.params().iter().any(|(_, name)| name == parameter) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN entry_binding:828:24:828:86:F", None, None) } }))
        }) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFG constructor-direct-super-stores", None, None) }
        }) && super::source_class_chain(program, class)
            .skip(1)
            .all(|parent| {
                ({
                    if parent.instance_initializers().is_empty() {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB entry_binding:756:21:756:62:F",
                            None,
                            None,
                        )
                    }
                }) && ({
                    if parent.fields().iter().all(|field| !field.has_initializer()) {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB entry_binding:757:28:757:88:F",
                            None,
                            None,
                        )
                    }
                }) && parent
                    .methods()
                    .iter()
                    .filter(|method| method.is_constructor())
                    .all(|method| method.body().is_some_and(<[JavaStatement]>::is_empty))
            })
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
        if Self::port_left_unbound_by_super_assignment(program, class, args.len()) {
            return Err("external receiver field must be bound to a declared port object".into());
        }
        if class.is_interface()
            || ({
                normalizer_feedback::expect_condition(class.is_abstract(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:674:16");
                false
            })
            || ({
                normalizer_feedback::expect_condition(!inert_receiver_ancestors(program, class), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:675:16");
                false
            })
            || (!class.static_initializers().is_empty() && !admits_static_startup)
            || ({
                normalizer_feedback::expect_condition(!class.instance_initializers().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:677:16");
                false
            })
        {
            return Err("unsupported receiver assembly class".into());
        }
        for field in class
            .fields()
            .iter()
            .filter(|field| super::entry_state(class, field))
        {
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
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:725:63", None, None)
            }
            let mut seen = BTreeSet::new();
            let mut slots = BTreeMap::new();
            let mut declarations = Vec::new();
            for stmt in constructor
                .body()
                .ok_or("missing receiver constructor body")?
            {
                if let JavaStatement::VarDecl {
                    java_type,
                    name,
                    initializer: Some(value),
                    is_final,
                    nullable,
                } = stmt
                {
                    let value = startup_scalar_expression(value, &slots)
                        .ok_or("receiver constructor needs closed scalar declarations")?;
                    let slot = startup_slot(name);
                    if ({
                        normalizer_feedback::expect_condition(!startup_scalar_type(java_type), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:742:24");
                        false
                    }) || ({
                        normalizer_feedback::expect_condition(slots.insert(name, slot.clone()).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:743:28");
                        false
                    }) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:744:21", None, None)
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
                let JavaStatement::Assign {
                    target,
                    value,
                    is_compound: false,
                } = stmt
                else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:756:93", None, None)
                };
                let field = match target {
                    JavaExpr::FieldAccess { target, field }
                        if matches!(target.as_ref(), JavaExpr::Ident(name) if ({ if name == "this" { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN entry_binding:989:79:989:93:F", None, None) } }))
                            || ({
                                if super::same_receiver_cast(class, target) {
                                    true
                                } else {
                                    normalizer_feedback::raise(
                                        normalizer_feedback::PanicKind::Unexpected,
                                        "[盲点暴力改写] DFB entry_binding:894:32:894:72:F",
                                        None,
                                        None,
                                    )
                                }
                            }) =>
                    {
                        field
                    }
                    JavaExpr::Ident(field)
                        if ({
                            normalizer_feedback::expect_condition(!slots.contains_key(field.as_str()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:767:28");
                            true
                        }) && ({
                            normalizer_feedback::expect_condition(!params.iter().any(|(_, name)| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:768:63", None, None)), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:718:32");
                            true
                        }) =>
                    {
                        field
                    }
                    _ => normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] startup receiver initialization is ambiguous",
                        None,
                        None,
                    ),
                };
                let declaration = class
                    .fields()
                    .iter()
                    .find(|f| f.name() == field && !f.is_static())
                    .ok_or("missing receiver field declaration")?;
                if declaration.is_final()
                    && ({
                        normalizer_feedback::expect_condition(declaration.has_initializer(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:779:46");
                        false
                    })
                {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:779:76", None, None)
                }
                let parameter = match value {
                    JavaExpr::Ident(parameter) => params
                        .iter()
                        .position(|(ty, name)| {
                            name == parameter && (ty == declaration.java_type()
                                || ({ normalizer_feedback::expect_condition(super::integral(ty), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:789:36"); true }) && super::integral(declaration.java_type()))
                        }),
                    _ => None,
                };
                let Some(index) = parameter else {
                    if ({
                        normalizer_feedback::expect_condition(!declaration.is_final(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:794:24");
                        false
                    }) || ({
                        normalizer_feedback::expect_condition(!plain_or_nullable_field(class, declaration), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:795:28");
                        false
                    }) || ({
                        normalizer_feedback::expect_condition(!startup_scalar_type(declaration.java_type()), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:796:28");
                        false
                    }) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:797:21", None, None)
                    }
                    if !seen.insert(field.as_str()) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:802:53", None, None)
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
                    && (({
                        normalizer_feedback::expect_condition(declaration.is_final(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:817:25");
                        false
                    }) || ({
                        normalizer_feedback::expect_condition(super::source_ports::marked(class, declaration), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:818:28");
                        false
                    }) || ({
                        normalizer_feedback::expect_condition(super::entry_state(class, declaration), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:819:28");
                        false
                    }) || ({
                        normalizer_feedback::expect_condition(!matches!(checked_args[index], Ok(AssemblyArgument::Object(_))), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:820:28");
                        false
                    }))
                {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:821:17", None, None)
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
                    _ => {
                        return Err(
                            "external receiver field must be bound to a declared port object"
                                .into(),
                        )
                    }
                }
                fields.port_arguments.insert(field.into(), index);
            } else if !crate::admission::entry_state(class, declaration) {
                let outside_contract =
                    "receiver constructor writes a field outside its entry contract";
                if !plain_or_nullable_field(class, declaration) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:844:65", None, None)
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
                    AssemblyArgument::Literal if ({ normalizer_feedback::expect_condition(declaration.is_final(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:858:50"); true }) => {
                        fields.scalars.insert(field.to_owned(), args[index].clone());
                    }
                    AssemblyArgument::Literal => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:861:50", None, None),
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
                ({ normalizer_feedback::expect_condition(!matches!(value, JavaExpr::Lit(JavaLit::Null)), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:880:17"); true })
                    || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:881:24", None, None)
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
        if ({
            normalizer_feedback::expect_condition(owner == self.owner, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:902:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(blocks.is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:902:35");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:902:53", None, None)
        }
        Self::certify(program, root, class, &[], true).ok()?;
        if !blocks
            .iter()
            .all(|(_, block)| closed_startup_check(program, block))
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:909:9", None, None)
        }
        if {
            normalizer_feedback::expect_condition(self.checked_auxiliary_startups.insert(owner.clone()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:912:12");
            true
        } {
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
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:933:14", None, None)
        };
        let class = program.find_class(name)?;
        if ({
            normalizer_feedback::expect_condition(!assembly_dependency_assignable(program, field.java_type(), actual, class), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:937:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(class.fields().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:938:16");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:939:9", None, None)
        }
        let fields = Self::certify(program, root, class, args, false).ok()?;
        if ({
            normalizer_feedback::expect_condition(!fields.dependencies.is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:943:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(fields.scalars.len() != class.fields().len(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:943:47");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:943:92", None, None)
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
        if root.supertype().is_some()
            && ({
                normalizer_feedback::expect_condition(!inert_assembly_ancestors(program, root), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:961:42");
                false
            })
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:961:83", None, None)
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
                            || self
                                .certify_auxiliary_startup(program, root, field.java_type(), arg)
                                .is_some()
                            || self
                                .certify_configured_dependency(program, root, field, arg)
                                .is_some()
                    });
                    if ({
                        normalizer_feedback::expect_condition(!plain_or_nullable_field(root, field), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:980:24");
                        false
                    }) || !allocated
                    {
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
                if let JavaStatement::VarDecl {
                    java_type,
                    name,
                    initializer: Some(value),
                    ..
                } = stmt
                {
                    let integer = matches!(
                        super::integral_source(java_type),
                        Some(super::IntegralSource::Int)
                    );
                    let known = integer
                        .then(|| super::static_constants::checked_int(value, &integer_locals))
                        .flatten()
                        .ok_or("static assembly local needs a closed int initializer")?;
                    if integer_locals.insert(name.as_str(), known).is_some() {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1002:78", None, None)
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
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1015:21", None, None)
                    }
                    let arguments = args.iter().map(|argument| match argument {
                        JavaExpr::Ident(name) if ({ normalizer_feedback::expect_condition(integer_locals.contains_key(name.as_str()), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1019:50"); false }) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1019:96", None, None) }
                        _ => argument.clone(),
                    }).collect::<Vec<_>>();
                    if !self.certify_startup_static_call(
                        program, root, &initialized, target, method, &arguments,
                    ).unwrap_or_else(|_| normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "coverage blind spot: c4771e051:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:941:1",
                        None,
                        None,
                    )) {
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
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1036:22", None, None)
                };
                let Some(receiver) = assembled_receiver(target, &initialized)
                    .filter(|name| !integer_locals.contains_key(name))
                else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1041:22", None, None)
                };
                let Some(JavaType::Class(owner)) = initialized.get(receiver).copied() else {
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
                    let allocation = (root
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
                                ({ normalizer_feedback::expect_condition(!field.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1083:33"); true })
                                    && ({ normalizer_feedback::expect_condition(startup_scalar_type(field.java_type()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1084:40"); true })
                                    && field.annotations().is_empty()
                            })
                        })
                        .and_then(|field| startup_reference(root, field.name()))).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:983:38", None, None));
                    let value = (startup_scalar_value(program, root, assigned_type, value)).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1003:33", None, None));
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
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1107:81", None, None)
                        } else {
                            initialized.get(name.as_str()).copied() == Some(assigned_type)
                        }
                    }
                    JavaExpr::ArrayAllocation {
                        element_type,
                        length,
                    } if matches!(assigned_type, JavaType::Array(item) if item.as_ref() == element_type)
                        && ({
                            normalizer_feedback::expect_condition(super::integral(element_type), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1117:28");
                            true
                        }) =>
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
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1138:72", None, None)
            };
            let dependency = program
                .find_class(&link.target_class)
                .ok_or("missing statically assembled dependency")?;
            if !dependency.fields().is_empty()
                && ({
                    normalizer_feedback::expect_condition(!self.startup_checks.iter().any(|check| {
                    matches!(&check.body,
                        StartupCheckBody::ScalarFieldWrite { receiver, .. }
                        | StartupCheckBody::ConfiguredDependency { receiver, .. }
                        if ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(receiver.field == *field, true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1059:28"); true }), true, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1056:28"); true }), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1056:28"); true }))
                }), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1145:20");
                    false
                })
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1151:13", None, None)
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
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1181:10", None, None)
    };
    if !args.is_empty() {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1184:25", None, None)
    }
    if let Some(qualifier) = target {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1187:37", None, None)
    }
    let (_, factory) = super::named_method_for_arity(owner, method, 0)?;
    if ({
        normalizer_feedback::expect_condition(!factory.is_static(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1196:8");
        false
    }) || ({
        normalizer_feedback::expect_condition(!factory.type_parameters().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1197:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(!factory.annotations().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1198:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(!startup_throws_admitted(program, factory), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1199:12");
        false
    }) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1200:5", None, None)
    }
    let [JavaStatement::Return(Some(
        allocation @ JavaExpr::New {
            java_type: actual @ JavaType::Class(name),
            ..
        },
    ))] = factory.body()?
    else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1209:10", None, None)
    };
    let allocated = program.find_class(name)?;
    let returned = factory.return_type();
    if !assembly_dependency_assignable(program, returned, actual, allocated) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1214:78", None, None)
    }
    if returned != declared {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1217:29", None, None)
    }
    Some(allocation)
}

/// Prove the final values of superclass startup that has no failure,
/// observations, or effects outside its own plain integer static slots.
/// The proof cannot stand in for executing an arbitrary initializer.
pub(super) fn proven_inherited_integer_startup(
    program: &JavaProgram,
    class: &JavaClass,
) -> Option<BTreeMap<(String, String), i32>> {
    let ancestors = super::source_class_chain(program, class)
        .skip(1)
        .collect::<Vec<_>>();
    if ancestors.last()?.supertype().is_some()
        || !ancestors
            .iter()
            .any(|owner| !owner.static_initializers().is_empty())
    {
        return None;
    }
    let mut values = BTreeMap::new();
    for owner in ancestors.into_iter().rev() {
        if !owner.interfaces().is_empty() || owner.is_record() || owner.enum_members().is_some() {
            return None;
        }
        // Leave executable startup in derived classes to the general class
        // initialization machinery. Only the ancestor root can run blocks here.
        if owner.supertype().is_some() && !owner.static_initializers().is_empty() {
            return None;
        }
        let identity = owner.full_name();
        let mut blank_finals = BTreeSet::new();
        let mut assigned_finals = BTreeSet::new();
        for field in owner.fields().iter().filter(|field| field.is_static()) {
            if field.has_initializer()
                || !field.annotations().is_empty()
                || !matches!(
                    super::integral_source(field.java_type()),
                    Some(super::IntegralSource::Int)
                )
            {
                return None;
            }
            if field.is_final() {
                blank_finals.insert(field.name());
            }
            values.insert((identity.clone(), field.name().to_owned()), 0);
        }
        for (_, block) in owner.static_initializers() {
            for statement in block {
                let JavaStatement::Assign {
                    target: JavaExpr::Ident(field),
                    value,
                    is_compound: false,
                } = statement
                else {
                    return None;
                };
                // Mutable slots can be updated more than once. Blank finals
                // have to be definitely assigned exactly once; their default
                // zero is not a successfully initialized value.
                if blank_finals.contains(field.as_str()) && !assigned_finals.insert(field.as_str())
                {
                    return None;
                }
                *values.get_mut(&(identity.clone(), field.clone()))? = closed_startup_int(value)?;
            }
        }
        if assigned_finals != blank_finals {
            return None;
        }
    }
    Some(values)
}

fn closed_startup_int(value: &JavaExpr) -> Option<i32> {
    match value {
        JavaExpr::Lit(JavaLit::Int(value)) => Some(*value),
        JavaExpr::BinOp {
            op: JavaBinOp::Add,
            left,
            right,
        } => closed_startup_int(left)?.checked_add(closed_startup_int(right)?),
        _ => None,
    }
}

fn inherited_startup_argument(
    program: &JavaProgram,
    holder: &JavaClass,
    values: &BTreeMap<(String, String), i32>,
    expression: &JavaExpr,
) -> Option<i32> {
    match expression {
        JavaExpr::Ident(name) => {
            let (owner, field) = super::source_field(program, holder, name)?;
            if !super::source_member_visible(holder, owner, field.is_public(), field.is_private()) {
                return None;
            }
            values.get(&(owner.full_name(), name.clone())).copied()
        }
        JavaExpr::Lit(JavaLit::Int(value)) => Some(*value),
        JavaExpr::BinOp { op, left, right } => {
            let left = inherited_startup_argument(program, holder, values, left)?;
            let right = inherited_startup_argument(program, holder, values, right)?;
            match op {
                JavaBinOp::Add => left.checked_add(right),
                JavaBinOp::Sub => left.checked_sub(right),
                JavaBinOp::Mul => left.checked_mul(right),
                _ => None,
            }
        }
        _ => None,
    }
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
            ({ normalizer_feedback::expect_condition(parent.static_initializers().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1238:13"); true })
                && ({ normalizer_feedback::expect_condition(parent.interfaces().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1239:20"); true })
                && ({ normalizer_feedback::expect_condition(parent.record_static_fields().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1240:20"); true })
                && !parent.fields().iter().any(JavaField::is_static)
        })
        .last()
        .is_some_and(|root| root.supertype().is_none())
}

fn inert_receiver_ancestors(program: &JavaProgram, class: &JavaClass) -> bool {
    if !inert_superclass_startup(program, class) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1248:50", None, None)
    }
    let chain = super::source_class_chain(program, class);
    chain.clone().zip(chain.skip(1)).all(|(child, parent)| {
        // Entry assembly only carries fields of the certified receiver.
        ({ normalizer_feedback::expect_condition(parent.fields().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1254:9"); true })
            && inert_implicit_super_constructor(program, child, parent)
    })
}

pub(super) fn inert_implicit_super_constructor(
    program: &JavaProgram,
    child: &JavaClass,
    parent: &JavaClass,
) -> bool {
    ({ normalizer_feedback::expect_condition(parent.instance_initializers().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1264:5"); true })
        && (!parent.methods().iter().any(JavaMethod::is_constructor)
            || super::constructor_for_arity(parent, 0).is_some_and(|(_, constructor)| {
                constructor.body().is_some_and(<[JavaStatement]>::is_empty)
                    && ({ normalizer_feedback::expect_condition(constructor.annotations().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1268:24"); true })
                    && ({ normalizer_feedback::expect_condition(super::instance_member_visible(child, parent, constructor), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1269:24"); true })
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
        || ({
            normalizer_feedback::expect_condition(!plain_or_nullable_field(owner, field), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1281:12");
            false
        })
        || (!owner.static_initializers().is_empty() && !closed_class_startup(program, owner))
    {
        return None;
    }
    let inherited = proven_inherited_integer_startup(program, owner);
    if inherited.is_none() && !inert_superclass_startup(program, owner) {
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
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1299:10", None, None)
    };
    let class = program.find_class(target)?;
    if !assembly_dependency_assignable(program, field.java_type(), actual, class) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1303:83", None, None)
    }
    let proven_args;
    let args = if let Some(values) = inherited.as_ref() {
        proven_args = args
            .iter()
            .map(|arg| match arg {
                JavaExpr::Lit(_) | JavaExpr::New { .. } => Some(arg.clone()),
                _ => inherited_startup_argument(program, owner, values, arg)
                    .map(|value| JavaExpr::Lit(JavaLit::Int(value))),
            })
            .collect::<Option<Vec<_>>>()?;
        proven_args.as_slice()
    } else {
        args.as_slice()
    };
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
        && ({
            normalizer_feedback::expect_condition(!class
            .fields()
            .iter()
            .all(|field| fields.covers_immutable_field(class, field)), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1317:12");
            false
        })
    {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1321:5", None, None)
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
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1350:5", None, None)
    }
    let JavaType::Class(declared) = field.java_type() else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1353:60", None, None)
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
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1380:15", None, None)
            }
            let signature =
                super::interface_call_signature(program, self.declared, name, arity, selected)?;
            let key = super::selected_interface_method(program, self.allocated, signature)?;
            let (body_owner, _) = key.rsplit_once('.')?;
            let body_owner = program.find_class(body_owner)?;
            return Some((body_owner, super::method_for_key(body_owner, &key)?, key));
        }
        let class = self.allocated;
        let (key, method) = super::method_for_call(class, name, arity, selected)?;
        (({ normalizer_feedback::expect_condition(!method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1391:10"); true })
            && (method.body().is_some() || ({ if method.is_native() { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB entry_binding:1600:44:1600:62:F", None, None) } }))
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
        (JavaType::Primitive(name), JavaExpr::Lit(JavaLit::Long(_)))
            if matches!(name.as_str(), "long" | "float" | "double") =>
        {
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
        args,
    } = arg
    else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1459:10", None, None)
    };
    let class = program.find_class(name)?;
    let closed_fields = class.fields().is_empty()
        || (class.has_trivial_noarg_constructor(|ctor| startup_throws_admitted(program, ctor))
            && class
                .fields()
                .iter()
                .all(|field| assembled_scalar_field(class, field)));
    (closed_fields
        && ({ normalizer_feedback::expect_condition(args.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1468:12"); true })
        && assembly_dependency_assignable(program, declared, actual, class))
    .then_some(class)
}

fn assembled_scalar_field(owner: &JavaClass, field: &JavaField) -> bool {
    let ty = field.java_type();
    ({
        normalizer_feedback::expect_condition(!field.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1475:5");
        true
    }) && ({
        normalizer_feedback::expect_condition(plain_or_nullable_field(owner, field), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1476:12");
        true
    }) && (super::integral(ty)
        || matches!(ty, JavaType::Primitive(name) if name == "boolean")
        || matches!(ty, JavaType::Class(name) if matches!(name.as_str(), "String" | "java.lang.String")))
        && field
            .initializer()
            .is_none_or(|value| super::accepts_field_initializer(ty, value))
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
        || ({
            normalizer_feedback::expect_condition(super::specialized_interface(program, declared).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1492:12");
            true
        }) && super::implements_specialization(program, class, declared)
}

pub(crate) fn assembly_allocation(program: &JavaProgram, ty: &JavaType, arg: &JavaExpr) -> bool {
    let (JavaType::Class(name), JavaExpr::New { java_type, args }) = (ty, arg) else {
        return false;
    };
    ty == java_type
        && args.is_empty()
        && program.find_class(name).is_some_and(|class| {
            ({ normalizer_feedback::expect_condition(!class.is_interface(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1503:13"); true })
                && ({ normalizer_feedback::expect_condition(!class.is_abstract(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1504:20"); true })
                && class.supertype().is_none()
                && class.static_initializers().is_empty()
                && class.has_trivial_noarg_constructor(|ctor| startup_throws_admitted(program, ctor))
                && class
                    .fields()
                    .iter()
                    .all(|field| ({ normalizer_feedback::expect_condition(!field.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1511:34"); true })
                        && (({ normalizer_feedback::expect_condition(!field.has_initializer(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1512:29"); true }) || assembled_scalar_field(class, field)))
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
        if ({
            let condition = file
                .split('/')
                .any(|part| part.is_empty() || matches!(part, "." | ".."))
                || file.contains('\\');
            if !condition {
                normalizer_feedback::expect_condition(
                    (has_platform_path_prefix(file)),
                    false,
                    "unobserved condition R33",
                );
            }
            condition
        }) || Path::new(file).extension().and_then(|ext| ext.to_str()) != Some("java")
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
        let (target_class, published_class, declared_members, receiver) = if let Some(field) =
            receiver_field
        {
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
                    normalizer_feedback::expect_condition(!super::plain_source_interface(program, published), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1608:24");
                    normalizer_feedback::expect_condition(!super::implements_specialization(program, declaration, field.java_type()), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1609:28");
                    let members = super::effective_interface_members(program, [published])
                        .ok_or_else(|| fail("receiver field interface members are not closed"))?;
                    (None, Some(members))
                } else if super::source_class_chain(program, declaration)
                    .any(|owner| std::ptr::eq(owner, published))
                {
                    (Some(published), None)
                } else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1620:24", None, None)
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
            let fields =
                SourceReceiver::certify(program, class, declaration, args, receiver_is_host)
                    .map_err(|detail| fail(&detail))?;
            fields.validate_assembled_ports(program, declaration, args)?;
            if !fields.dependencies.is_empty() {
                receiver
                    .links
                    .insert(field.name().into(), fields.dependencies);
            }
            receiver.scalar_fields = fields.scalars;
            receiver.port_arguments = fields.port_arguments;
            receiver
                .certify_static_assembly(program, class)
                .map_err(|detail| fail(&detail))?;
            (
                declaration,
                published_class,
                declared_members,
                Some(receiver),
            )
        } else {
            (class, None, None, None)
        };
        let signature_class = published_class.unwrap_or(target_class);
        let declaration_count = if published_class.is_some() {
            program.classes().len()
        } else {
            1
        };
        let mut compatible: Vec<(&JavaClass, usize, &JavaMethod)> = Vec::new();
        for owner in super::source_class_chain(program, signature_class).take(declaration_count) {
            for (index, method) in owner.methods().iter().enumerate() {
                if !method.is_constructor()
                    && method.name() == method_name
                    && ({ normalizer_feedback::expect_condition(method.is_static() == receiver.is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1670:24"); true })
                    && (({ normalizer_feedback::expect_condition(std::ptr::eq(owner, signature_class), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1671:25"); true }) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1671:65", None, None))
                    && ({ normalizer_feedback::expect_condition(declared_members.as_ref().is_none_or(|members| {
                        members.iter().any(|(_, _, declared)| super::override_matches(declared, method))
                    }), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1672:24"); true })
                    && (({ normalizer_feedback::expect_condition(std::ptr::eq(owner, signature_class), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1675:25"); true })
                        || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1676:28", None, None))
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
            let (name, _) = key
                .rsplit_once('.')
                .ok_or_else(|| fail("entry method needs a declaring class"))?;
            let owner = program
                .find_class(name)
                .ok_or_else(|| fail("missing entry implementation class"))?;
            let body = super::method_for_key(owner, &key)
                .ok_or_else(|| fail("missing entry implementation"))?;
            if body.return_type() != method.return_type() {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1741:59", None, None)
            }
            (key, owner, body)
        } else {
            (
                super::method_key(declaring_class, index, method),
                declaring_class,
                method,
            )
        };
        let instance = receiver.as_ref().map(|_| ResolvedInstanceEntry {
            owner: body_owner,
            method: body,
        });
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
        JavaType::Platform(carrier) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/entry_binding.rs:1765:40", None, None),
        JavaType::Array(element) => format!("{}[]", java_type_spelling(element)),
        JavaType::Generic(name, args) => format!(
            "{name}<{}>",
            args.iter()
                .map(java_type_spelling)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        JavaType::Void  => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] void reached startup value type rendering", None, None),
    }
}
