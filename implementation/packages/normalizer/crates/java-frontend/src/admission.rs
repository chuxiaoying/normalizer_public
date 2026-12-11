//! First, deliberately small normalized input profile. No plugin discovery.
//! This structural gate is not a Java type checker or a translation proof.
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_ir::exception_catalog::builtin_exception;
pub(crate) use normalizer_ir::exception_catalog::{
    builtin_exception_name, builtin_exception_names, native_text_exception_type, subtype,
};
pub(crate) mod affine_recursion;
pub(crate) mod entry_binding;
mod external_polling;
pub(crate) mod fixed_for;
pub(crate) mod generic_product;
pub(crate) mod source_ports;
pub(crate) mod static_constants;
mod static_types;

use simulator_parser::{
    AnnotationRef, JavaBinOp as B, JavaClass, JavaExpr as E, JavaLit, JavaMethod, JavaProgram,
    JavaStatement as S, JavaType, JavaUnaryOp as U,
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

fn error(code: &str, at: &str) -> String {
    source_error(code, at, "输入不满足当前规范 Java 合同。")
}

fn unproved_loop(at: &str, header: &str) -> String {
    let header = header.replace(['\r', '\n'], " ");
    source_error(
        "NORM-LOOP",
        at,
        &format!("无法证明循环的有限执行：for ({header})"),
    )
}

fn source_error(code: &str, at: &str, problem: &str) -> String {
    let action = match code {
        "NORM-LOOP" => "先核实源码是否有可证明的循环边界。合规原生循环不应为绕过内核缺口而改写；其余仅在能证明等价时交付正式扩展语义，并保留状态、调用顺序和异常。",
        "NORM-RECURSION" => "按 Skill 消解递归调用环；无法用已有固定语义表达时报告能力缺口，不要截断递归深度。",
        "NORM-UNBOUND-CALL" | "NORM-MISSING-BODY" => "按 Skill 提供闭合函数体或真实外部交互依据；不得用空实现、默认值或伪造输入隐藏缺口。",
        _ => "按纯净工程规范交付源码；遇到内核尚不能分析的类型、状态或语义时报告缺口，不得删除业务行为。",
    };
    crate::preprocess::required(code, at, problem, action)
}
fn integral_literal(e: &E) -> Option<(i128, bool)> {
    match e {
        E::Lit(JavaLit::Int(value)) => Some((i128::from(*value), false)),
        E::Lit(JavaLit::Long(value)) => Some((i128::from(*value), true)),
        E::Lit(JavaLit::Char(unit)) => Some((i128::from(*unit), false)),
        E::UnaryOp {
            op: U::Neg,
            operand,
        } => integral_literal(operand).map(|(value, long)| (-value, long)),
        _ => None,
    }
}

pub(crate) fn admitted_integral_field_value(t: &JavaType, e: &E) -> Option<i64> {
    accepts_field_initializer(t, e)
        .then(|| integral_literal(e))
        .flatten()
        .and_then(|(value, _)| i64::try_from(value).ok())
}

// Static source assignment legality.
pub(crate) fn accepts_field_initializer(t: &JavaType, e: &E) -> bool {
    if let Some(kind) = integral_source(t) {
        let Some((value, long)) = integral_literal(e) else {
            return false;
        };
        return match kind {
            IntegralSource::Byte => !long && i8::try_from(value).is_ok(),
            IntegralSource::Short => !long && i16::try_from(value).is_ok(),
            IntegralSource::Char => !long && u16::try_from(value).is_ok(),
            IntegralSource::Int => !long && i32::try_from(value).is_ok(),
            IntegralSource::Long => i64::try_from(value).is_ok(),
        };
    }
    match (t, e) {
        (JavaType::Primitive(ty), E::Lit(JavaLit::Bool(_))) if ty == "boolean" => true,
        (JavaType::Class(ty), E::Lit(JavaLit::Str(_)))
            if matches!(ty.as_str(), "String" | "java.lang.String") =>
        {
            true
        }
        (JavaType::Class(ty), E::Lit(JavaLit::StrUnits(_)))
            if matches!(ty.as_str(), "String" | "java.lang.String") =>
        {
            true
        }
        (JavaType::Class(_), E::Lit(JavaLit::Null)) => true,
        _ => false,
    }
}

// Keep the admitted integer set and its field check on one discriminator.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum IntegralSource {
    Byte,
    Short,
    Char,
    Int,
    Long,
}

pub(crate) fn integral_source(t: &JavaType) -> Option<IntegralSource> {
    let JavaType::Primitive(name) = t else {
        return None;
    };
    Some(match name.as_str() {
        "byte" => IntegralSource::Byte,
        "short" => IntegralSource::Short,
        "char" => IntegralSource::Char,
        "int" => IntegralSource::Int,
        "long" => IntegralSource::Long,
        _ => return None,
    })
}

pub(crate) fn integral(t: &JavaType) -> bool {
    integral_source(t).is_some()
}
pub(crate) fn native_decimal_type(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Primitive(name) if matches!(name.as_str(), "float" | "double"))
}
pub(crate) fn exact_decimal_type(ty: &JavaType) -> bool {
    // Fully qualified reserved carrier, with exact decimal value semantics
    // only for this profile. java.lang.Double / native double stay separate.
    matches!(
        ty,
        JavaType::Platform(simulator_parser::PlatformCarrier::Decimal)
    )
}

pub(crate) use normalizer_ir::carrier::BoxedScalar;

pub(crate) fn initializer_directive<'a>(
    ty: &JavaType,
    name: &str,
    following: &'a [S],
) -> Option<&'a normalizer_ir::local::LocalIr> {
    use normalizer_ir::local::LocalIr;
    let decimal = exact_decimal_type(ty).then(|| {
        following.iter()
            .take_while(|statement| matches!(statement, S::LocalIr(_) | S::VarDecl { initializer: None, .. }))
            .find(|statement| matches!(statement, S::LocalIr(LocalIr::Decimal(op)) if op.binding == name))
    }).flatten();
    match decimal.or_else(|| following.first()) {
        Some(S::LocalIr(instruction)) if instruction.assigned_local() == name => Some(instruction),
        _ => None,
    }
}

pub(crate) fn boxed_scalar(ty: &JavaType) -> Option<BoxedScalar> {
    match ty {
        JavaType::Class(name) if name == "java.lang.Boolean" => Some(BoxedScalar::Boolean),
        JavaType::Class(name) if name == "java.lang.Integer" => Some(BoxedScalar::Integer),
        _ => None,
    }
}

pub(crate) fn calendar_date_type(ty: &JavaType) -> bool {
    matches!(
        ty,
        JavaType::Platform(simulator_parser::PlatformCarrier::CalendarDate)
    )
}

// The wide carrier is the Java platform Object, not an application
// declaration that happens to use the same short name.
pub(crate) fn root_object_type(program: &JavaProgram, ty: &JavaType) -> bool {
    let JavaType::Class(name) = ty else {
        return false;
    };
    name == "java.lang.Object"
        || (name == "Object"
            && !program
                .classes()
                .iter()
                .any(|class| class.full_name().rsplit('.').next() == Some("Object")))
}

// Java SE 21 java.base declaration, verified against the JDK descriptor
// (Ljava/lang/Object;)Z. Binding the declaration does not supply a body.
pub(crate) const PLATFORM_STRING_EQUALS: &str = "java.lang.String.equals(java.lang.Object)";

pub(crate) fn platform_string_type(program: &JavaProgram, ty: &JavaType) -> bool {
    let JavaType::Class(name) = ty else {
        return false;
    };
    name == "java.lang.String"
        || (name == "String"
            && !program
                .classes()
                .iter()
                .any(|class| class.full_name().rsplit('.').next() == Some("String")))
}

pub(crate) fn native_text_map_type(program: &JavaProgram, ty: &JavaType) -> bool {
    matches!(ty, JavaType::Generic(owner, args) if simulator_parser::native_map_carrier(owner)
        && matches!(args.as_slice(), [key, value]
            if platform_string_type(program, key) && ({ if platform_string_type(program, value) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN admission:202:54:202:90:F", None, None) } })))
}

pub(crate) fn native_text_map_owner_assignable(actual: &str, target: &str) -> bool {
    actual == target
        || target == "java.util.Map"
        || (actual == "java.util.LinkedHashMap" && target == "java.util.HashMap")
}

pub(crate) fn native_text_map_allocation(program: &JavaProgram, ty: &JavaType) -> bool {
    matches!(ty, JavaType::Generic(owner, args)
        if matches!(owner.as_str(), "java.util.HashMap" | "java.util.LinkedHashMap")
            && (args.is_empty() || native_text_map_type(program, ty)))
}

pub(crate) fn text_array(program: &JavaProgram, ty: &JavaType) -> bool {
    matches!(ty, JavaType::Array(element) if platform_string_type(program, element))
}

pub(crate) fn numeric_array(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Array(item) if integral(item))
}

pub(crate) fn text_matrix(program: &JavaProgram, ty: &JavaType) -> bool {
    matches!(ty, JavaType::Array(row) if matches!(row.as_ref(), JavaType::Array(item)
        if platform_string_type(program, item)))
}

pub(crate) fn integer_matrix(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Array(row) if numeric_array(row))
}

fn record_array_component(ty: &JavaType) -> Option<&JavaType> {
    match ty {
        JavaType::Array(component) if matches!(component.as_ref(), JavaType::Class(_)) => {
            Some(component)
        }
        _ => None,
    }
}

pub(crate) fn supported_reference_array_component(
    program: &JavaProgram,
    component: &JavaType,
) -> bool {
    root_object_type(program, component)
        || platform_string_type(program, component)
        || ({
            normalizer_feedback::expect_condition(boxed_scalar(component).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:213:12");
            false
        })
        || matches!(component, JavaType::Class(name) if ({ normalizer_feedback::expect_condition(program.find_class(name).is_some(), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:214:57"); true }))
}

pub(crate) fn reference_component_assignable(
    program: &JavaProgram,
    source: &JavaType,
    target: &JavaType,
) -> bool {
    ({
        normalizer_feedback::expect_condition(supported_reference_array_component(program, source), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:222:5");
        true
    }) && ({
        normalizer_feedback::expect_condition(supported_reference_array_component(program, target), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:223:12");
        true
    }) && (source == target
        || (platform_string_type(program, source)
            && ({
                normalizer_feedback::expect_condition(platform_string_type(program, target), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:225:58");
                true
            }))
        || root_object_type(program, target)
        || matches!(source, JavaType::Class(name) if program.find_class(name)
                .is_some_and(|class| implements_specialization(program, class, target))))
}

fn scalar(t: &JavaType) -> bool {
    integral(t)
        || matches!(t, JavaType::Primitive(n) if n == "boolean")
        || matches!(t, JavaType::Class(n) if matches!(n.as_str(), "Object" | "java.lang.Object" | "String" | "java.lang.String"))
}

fn private_interface_type_parameter(class: &JavaClass, method: &JavaMethod, ty: &JavaType) -> bool {
    class.is_interface()
        && method.is_private()
        && matches!(ty, JavaType::Class(name) if ({ normalizer_feedback::expect_condition(method.type_parameters().contains(name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:240:50"); true }))
}

pub(crate) fn plain_source_interface(program: &JavaProgram, class: &JavaClass) -> bool {
    // Source layouts validate static fields independently of interface methods.
    let closed_value = |ty: &JavaType| {
        scalar(ty)
            || matches!(ty, JavaType::Class(name)
            if program.find_class(name).is_some_and(|result| !result.is_interface()))
    };
    class.is_interface()
        && class.methods().iter().all(|method| {
            let has_correct_body = if method.is_static() || method.is_private() {
                method.body().is_some() && !method.is_default()
            } else {
                method.body().is_some() == method.is_default()
            };
            has_correct_body
                && (method.throws().is_empty()
                    || method.is_default()
                    || ({ normalizer_feedback::expect_condition(method.body().is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:255:24"); true })
                        && ({ normalizer_feedback::expect_condition(method.throws().iter().all(|ty| {
                            normalizer_ir::exception_catalog::builtin_unchecked_exception(ty)
                        }), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:256:28"); true }))
                && method.annotations().is_empty()
                && (method.type_parameters().is_empty() || ({ normalizer_feedback::expect_condition(method.is_private(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:260:60"); true }))
                && (matches!(method.return_type(), JavaType::Void) || closed_value(method.return_type()))
                && method.params().iter().all(|(ty, _)| {
                    closed_value(ty) || private_interface_type_parameter(class, method, ty)
                })
        })
}

/// Check that an interface can remain a source declaration without a
/// specialized calling contract. Its declarations never enter dispatch.
pub(crate) fn abstract_interface_declarations(program: &JavaProgram, root: &JavaClass) -> bool {
    fn erased_type(owner: &JavaClass, ty: &JavaType) -> String {
        match ty {
            JavaType::Primitive(name) => name.clone(),
            JavaType::Class(name) => {
                normalizer_feedback::expect_condition(
                    owner.type_parameters().contains(name),
                    true,
                    "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:275:20",
                );
                "java.lang.Object".into()
            }
            JavaType::Array(_) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:287:38", None, None),
            JavaType::Platform(_) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:288:44", None, None),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:289:18", None, None),
        }
    }

    fn visit(
        program: &JavaProgram,
        owner: &JavaClass,
        visited: &mut BTreeMap<String, bool>,
        signatures: &mut BTreeSet<(String, Vec<String>)>,
    ) -> Option<()> {
        let name = owner.full_name();
        if let Some(done) = visited.get(&name) {
            return done.then_some(());
        }
        if ({
            normalizer_feedback::expect_condition(!owner.is_interface(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:303:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(!owner.fields().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:303:37");
            false
        }) || ({
            normalizer_feedback::expect_condition(!owner.annotations().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:303:67");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:303:99", None, None)
        }
        visited.insert(name.clone(), false);
        for parent in owner.interfaces() {
            if ({
                if !owner.interface_arguments(parent).is_empty() {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB admission:364:16:364:61:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            }) {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] interface closure encountered generic inherited arguments",
                    None,
                    None,
                );
            }
            visit(program, program.find_class(parent)?, visited, signatures)?;
        }
        for method in owner.methods() {
            if method.body().is_some()
                || ({
                    normalizer_feedback::expect_condition(method.is_static(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:315:20");
                    false
                })
                || method.is_private()
                || ({
                    normalizer_feedback::expect_condition(method.is_native(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:317:20");
                    false
                })
                || ({
                    normalizer_feedback::expect_condition(method.is_default(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:318:20");
                    false
                })
                || ({
                    normalizer_feedback::expect_condition(!method.type_parameters().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:319:20");
                    false
                })
                || !method.annotations().is_empty()
                || ({
                    normalizer_feedback::expect_condition(!method.throws().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:321:20");
                    false
                })
            {
                return None;
            }
            if {
                normalizer_feedback::expect_condition(method.return_type() != &JavaType::Void, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:325:16");
                true
            } {
                erased_type(owner, method.return_type());
            }
            let parameters = method
                .params()
                .iter()
                .map(|(ty, name)| {
                    method
                        .param_annotations(name)
                        .is_empty()
                        .then(|| erased_type(owner, ty))
                })
                .collect::<Option<Vec<_>>>()?;
            // Resolving collisions with inherited erased signatures would
            // require a source override proof, which this subset has none of.
            if !signatures.insert((method.name().into(), parameters)) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:340:71", None, None)
            }
        }
        visited.insert(name, true);
        Some(())
    }

    let mut visited = BTreeMap::new();
    visit(program, root, &mut visited, &mut BTreeSet::new()).is_some()
        && visited.keys().any(|name| {
            program
                .find_class(name)
                .is_some_and(|owner| !owner.type_parameters().is_empty())
        })
}

pub(crate) fn override_matches(
    interface: &simulator_parser::JavaMethod,
    concrete: &simulator_parser::JavaMethod,
) -> bool {
    override_matches_return(
        interface,
        concrete,
        interface.return_type() == concrete.return_type(),
    )
}

fn source_override_matches(
    program: &JavaProgram,
    interface: &JavaMethod,
    concrete: &JavaMethod,
) -> bool {
    let expected = interface.return_type();
    let actual = concrete.return_type();
    let same_or_subclass = expected == actual
        || match (expected, actual) {
            (JavaType::Class(base), JavaType::Class(derived)) => {
                program.find_class(derived).is_some_and(|owner| {
                    source_class_chain(program, owner).any(|parent| parent.full_name() == *base)
                })
            }
            _ => false,
        };
    override_matches_return(interface, concrete, same_or_subclass)
}

fn override_matches_return(
    interface: &JavaMethod,
    concrete: &JavaMethod,
    compatible_return: bool,
) -> bool {
    ({
        if interface.name() == concrete.name() {
            true
        } else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFB admission:466:5:466:40:F",
                None,
                None,
            )
        }
    }) && !concrete.is_static()
        && concrete.is_public()
        && (concrete.body().is_some()
            || ({
                normalizer_feedback::expect_condition(concrete.is_native(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:364:42");
                true
            }))
        && compatible_return
        && interface
            .params()
            .iter()
            .map(|(ty, _)| ty)
            .eq(concrete.params().iter().map(|(ty, _)| ty))
}

pub(crate) fn source_record_accessor<'a>(
    class: &'a JavaClass,
    member: &str,
    arity: usize,
) -> Option<(&'a str, &'a JavaType)> {
    if arity != 0 {
        return None;
    }
    if let Some((_, method)) = named_method_for_arity(class, member, arity) {
        if method.is_static() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:382:31", None, None)
        }
        let [S::Return(Some(returned))] = method.body()? else {
            return None;
        };
        let name = match returned {
            E::Ident(name) => name,
            E::FieldAccess { target, field } if matches!(target.as_ref(), E::Ident(name) if name == "this") => {
                field
            }
            _ => return None,
        };
        let field = class
            .fields()
            .iter()
            .find(|field| !field.is_static() && field.name() == name)?;
        return (method.return_type() == field.java_type())
            .then(|| (field.name(), field.java_type()));
    }
    if !class.is_record() {
        return None;
    }
    // Parsed record fields are exactly its non-static header components.
    class
        .fields()
        .iter()
        .find(|field| field.name() == member)
        .map(|field| (field.name(), field.java_type()))
}

/// Source records synthesize a component accessor only when no explicit
/// member supplies that zero-argument signature. An explicit accessor
/// retains its own executable body.
pub(crate) fn implicit_record_accessor(class: &JavaClass, member: &str, arity: usize) -> bool {
    class.is_record()
        && !class
            .methods()
            .iter()
            .any(|method| method.name() == member && method.arity() == arity)
        && source_record_accessor(class, member, arity).is_some()
}

/// Check the source shape of a terminal protected suite. The engine, not
/// admission, supplies the local frame at each return or throw.
fn closed_terminal_block(body: &[S]) -> bool {
    fn isolated(statement: &S) -> bool {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:428:40", None, None)
    }
    let Some((last, prefix)) = body.split_last() else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:458:55", None, None)
    };
    normalizer_feedback::expect_condition(
        prefix.iter().all(isolated),
        true,
        "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:461:5",
    );
    match last {
        S::Return(_) | S::Throw(_) => true,
        S::Block(body) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:464:31", None, None),
        S::If {
            then_block,
            else_block: Some(other),
            ..
        } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:469:18", None, None),
        // With no resource setup and no continuing handler, a nested
        // protected region cannot fall through. A finally can preserve
        // or replace its completion, not turn it into fallthrough.
        // Its independent admission and IR slots are checked as usual.
        S::Try {
            resource: None,
            body,
            catches,
            ..
        } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:479:18", None, None) }
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:484:18", None, None),
    }
}

fn same_receiver_cast(owner: &JavaClass, expression: &E) -> bool {
    matches!(expression, E::Cast { target_type: JavaType::Class(class), operand }
        if ({ normalizer_feedback::expect_condition(class == &owner.full_name(), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:443:12"); true }) && matches!(operand.as_ref(), E::Ident(name) if ({ normalizer_feedback::expect_condition(name == "this", true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:443:88"); true })))
}

/// Certify the field written by a preselected instance method's setter body.
fn direct_source_setter_field<'a>(class: &JavaClass, method: &'a JavaMethod) -> Option<&'a str> {
    let [(input_type, input)] = method.params() else {
        return None;
    };
    let [S::Assign {
        target,
        value: E::Ident(value),
        is_compound: false,
    }] = method.body()?
    else {
        return None;
    };
    let field = match target {
        E::Ident(field) if field != input => field,
        E::FieldAccess { target, field } if matches!(target.as_ref(), E::Ident(name) if ({ normalizer_feedback::expect_condition(name == "this", true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:461:89"); true })) => {
            field
        }
        _ => return None,
    };
    (value == input
        && matches!(method.return_type(), JavaType::Void)
        && class.fields().iter().any(|declared| {
            !declared.is_static() && declared.name() == field && declared.java_type() == input_type
        }))
    .then_some(field.as_str())
}

/// Use the same source declaration lookup for class and interface receivers.
fn source_local_type<'a>(method: &'a JavaMethod, local: &str) -> Option<&'a JavaType> {
    method
        .params()
        .iter()
        .find(|(_, name)| name == local)
        .map(|(ty, _)| ty)
        .or_else(|| {
            method.body()?.iter().find_map(|statement| match statement {
                S::VarDecl {
                    java_type, name, ..
                } if name == local => Some(java_type),
                _ => None,
            })
        })
}

fn source_local_class<'a>(
    program: &'a JavaProgram,
    method: &JavaMethod,
    local: &str,
) -> Option<&'a JavaClass> {
    let declared = source_local_type(method, local);
    let Some(JavaType::Class(owner)) = declared else {
        return None;
    };
    program.find_class(owner)
}

fn source_record_local(
    program: &JavaProgram,
    method: &JavaMethod,
    local: &str,
    member: &str,
    arity: usize,
) -> bool {
    let Some(class) = source_local_class(program, method, local) else {
        return false;
    };
    source_record_accessor(class, member, arity).is_some()
}

type InterfaceMember<'a> = (&'a JavaClass, usize, &'a JavaMethod);

fn extends_interface(program: &JavaProgram, child: &JavaClass, ancestor: &str) -> bool {
    has_interface_ancestor(program, child, |name| name == ancestor)
}

fn has_interface_ancestor(
    program: &JavaProgram,
    child: &JavaClass,
    matches: impl Fn(&str) -> bool,
) -> bool {
    let mut remaining: Vec<_> = child.interfaces().iter().map(String::as_str).collect();
    let mut seen = BTreeSet::new();
    while let Some(name) = remaining.pop() {
        if matches(name) {
            return true;
        }
        if seen.insert(name) {
            if let Some(class) = program
                .find_class(name)
                .filter(|class| class.is_interface())
            {
                remaining.extend(class.interfaces().iter().map(String::as_str));
            }
        }
    }
    false
}

// Collect effective declarations by signature, not by declaration order.
// A more-specific abstract declaration shadows a default just as a more-
// specific default does. Unrelated maximal declarations are not discarded.
pub(crate) fn effective_interface_members<'a>(
    program: &'a JavaProgram,
    roots: impl IntoIterator<Item = &'a JavaClass>,
) -> Option<Vec<InterfaceMember<'a>>> {
    fn visit<'a>(
        program: &'a JavaProgram,
        interface: &'a JavaClass,
        seen: &mut BTreeSet<String>,
        active: &mut BTreeSet<String>,
        out: &mut Vec<InterfaceMember<'a>>,
    ) -> Option<()> {
        if !plain_source_interface(program, interface) {
            return None;
        }
        let name = interface.full_name();
        if active.contains(&name) {
            return None;
        }
        if !seen.insert(name.clone()) {
            return Some(());
        }
        active.insert(name.clone());
        for parent in interface.interfaces() {
            if builtin_resource_interface(program, parent)
                && ({
                    normalizer_feedback::expect_condition(interface.interface_arguments(parent).is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:614:20");
                    true
                })
            {
                continue;
            }
            let declaration = program.find_class(parent)?;
            // The parent signatures are independent of the child's
            // specialization only when this inheritance edge has no arguments.
            if ({
                normalizer_feedback::expect_condition(!interface.interface_arguments(parent).is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:621:16");
                false
            }) || !declaration.type_parameters().is_empty()
            {
                return None;
            }
            visit(program, declaration, seen, active, out)?;
        }
        out.extend(
            interface
                .methods()
                .iter()
                .enumerate()
                .filter(|(_, m)| !m.is_static() && !m.is_private())
                .map(|(i, m)| (interface, i, m)),
        );
        active.remove(&name);
        Some(())
    }
    let mut declarations = Vec::new();
    let mut seen = BTreeSet::new();
    let mut active = BTreeSet::new();
    for root in roots {
        visit(program, root, &mut seen, &mut active, &mut declarations)?;
    }
    let mut maximal = Vec::new();
    for &(owner, i, method) in &declarations {
        let mut shadowed = false;
        for &(other, _, candidate) in &declarations {
            if method.name() != candidate.name() || !same_parameters(method, candidate) {
                continue;
            }
            // This closed scalar subset has no covariant-return proof.
            if method.return_type() != candidate.return_type() {
                return None;
            }
            if extends_interface(program, other, &owner.full_name()) {
                shadowed = true;
            }
        }
        if !shadowed {
            maximal.push((owner, i, method));
        }
    }
    Some(maximal)
}

fn conflicting_default(members: &[InterfaceMember<'_>], method: &JavaMethod) -> bool {
    let mut matches = members
        .iter()
        .filter(|(_, _, other)| method.name() == other.name() && same_parameters(method, other));
    ({
        normalizer_feedback::expect_condition(
            (matches.next().is_some()),
            true,
            "unobserved condition R8",
        );
        matches.next().is_some()
    }) && members.iter().any(|(_, _, other)| {
        other.is_default()
            && ({
                if method.name() == other.name() {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB admission:771:31:771:60:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
            && normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFE java-default-method-peer",
                None,
                None,
            )
    })
}

/// Detect an unambiguous source error before dispatch-profile restrictions
/// can obscure it. This proves collisions only for fully bound interface
/// edges; raw or unresolved edges proceed to their ordinary admission.
fn known_default_conflict<'a>(program: &'a JavaProgram, root: &'a JavaClass) -> Option<&'a str> {
    fn bind(ty: &JavaType, names: &[String], args: &[JavaType]) -> JavaType {
        match ty {
            JavaType::Class(name) => names
                .iter()
                .position(|key| key == name)
                .map_or_else(|| ty.clone(), |index| args[index].clone()),
            JavaType::Array(item) => JavaType::Array(Box::new(bind(item, names, args))),
            JavaType::Generic(name, params) => JavaType::Generic(
                name.clone(),
                params
                    .iter()
                    .map(|param| bind(param, names, args))
                    .collect(),
            ),
            _ => ty.clone(),
        }
    }

    let signature = |method: &JavaMethod, owner: &JavaClass, args: &[JavaType]| {
        method
            .params()
            .iter()
            .map(|(ty, _)| bind(ty, owner.type_parameters(), args))
            .collect::<Vec<_>>()
    };
    let root_args: Vec<_> = root
        .type_parameters()
        .iter()
        .cloned()
        .map(JavaType::Class)
        .collect();
    let mut pending = vec![(root, root_args.clone())];
    let mut seen = Vec::new();
    let mut members = Vec::new();
    while let Some((owner, args)) = pending.pop() {
        let name = owner.full_name();
        if seen
            .iter()
            .any(|(old, bound)| old == &name && bound == &args)
        {
            continue;
        }
        if ({
            if seen.len() >= 512 {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:821:12:821:29:T",
                    None,
                    None,
                )
            } else {
                false
            }
        }) {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] interface closure did not settle within its admitted size",
                None,
                None,
            );
        }
        for parent in owner.interfaces() {
            if builtin_resource_interface(program, parent) {
                continue;
            }
            let declaration = program.find_class(parent)?;
            let actual = owner.interface_arguments(parent);
            if declaration.type_parameters().len() != actual.len() {
                return None;
            }
            let arguments = actual
                .iter()
                .map(|ty| bind(ty, owner.type_parameters(), &args))
                .collect();
            pending.push((declaration, arguments));
        }
        if owner.is_interface() {
            members.extend(
                owner
                    .methods()
                    .iter()
                    .filter(|method| {
                        !method.is_static()
                            && !method.is_private()
                            && method.type_parameters().is_empty()
                    })
                    .map(|method| (owner, method, signature(method, owner, &args))),
            );
        }
        seen.push((name, args));
    }
    let same = |left: &JavaMethod, right: &JavaMethod, a: &[JavaType], b: &[JavaType]| {
        left.name() == right.name() && a == b
    };
    let maximal: Vec<_> = members
        .iter()
        .filter(|(owner, method, parameters)| {
            !members.iter().any(|(other, candidate, bound)| {
                same(method, candidate, parameters, bound)
                    && extends_interface(program, other, &owner.full_name())
            })
        })
        .collect();
    for (index, (owner, method, parameters)) in maximal.iter().enumerate() {
        if !method.is_default() {
            continue;
        }
        if !root.is_interface() {
            let local = root.methods().iter().any(|local| {
                !local.is_constructor()
                    && !local.is_static()
                    && !local.is_private()
                    && same(
                        method,
                        local,
                        parameters,
                        &signature(local, root, &root_args),
                    )
            });
            // A superclass declaration can resolve which implementation
            // is inherited. Leave those cases to the class-dispatch proof.
            let inherited = source_class_chain(program, root).skip(1).any(|parent| {
                parent.methods().iter().any(|local| {
                    ({
                        if local.name() == method.name() {
                            true
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB admission:888:34:888:63:F",
                                None,
                                None,
                            )
                        }
                    }) && local.arity() == method.arity()
                })
            });
            if local || inherited {
                continue;
            }
        }
        if maximal
            .iter()
            .enumerate()
            .any(|(other_index, (other, candidate, bound))| {
                index != other_index
                    && owner.full_name() != other.full_name()
                    && candidate.is_default()
                    && same(method, candidate, parameters, bound)
            })
        {
            return Some(method.name());
        }
    }
    None
}

/// Lexical interface bodies are deliberately not in the virtual table.
pub(crate) fn lexical_interface_method<'a>(
    owner: &'a JavaClass,
    member: &str,
    arity: usize,
) -> Option<(String, &'a JavaMethod)> {
    owner
        .is_interface()
        .then(|| named_method_for_arity(owner, member, arity))?
        .filter(|(_, target)| {
            target.body().is_some() && (target.is_static() || target.is_private())
        })
}

fn dispatch_interface_roots<'a>(
    program: &'a JavaProgram,
    owner: &'a JavaClass,
) -> impl Iterator<Item = &'a JavaClass> {
    let declared = owner.is_interface().then_some(owner);
    let implemented = owner
        .interfaces()
        .iter()
        .filter(move |_| declared.is_none())
        .filter_map(|name| program.find_class(name))
        .filter(|interface| plain_source_interface(program, interface));
    declared.into_iter().chain(implemented)
}

pub(crate) fn interface_member<'a>(
    program: &'a JavaProgram,
    interface: &'a JavaClass,
    member: &str,
    arity: usize,
) -> Option<InterfaceMember<'a>> {
    interface_member_matching(program, interface, member, arity, |_| true)
}

pub(crate) fn interface_member_matching<'a>(
    program: &'a JavaProgram,
    owner: &'a JavaClass,
    member: &str,
    arity: usize,
    matches: impl Fn(&JavaMethod) -> bool,
) -> Option<InterfaceMember<'a>> {
    let members = effective_interface_members(program, dispatch_interface_roots(program, owner))?;
    let mut methods = members
        .iter()
        .copied()
        .filter(|(_, _, m)| m.name() == member && m.arity() == arity && matches(m));
    let selected = methods.next()?;
    if {
        normalizer_feedback::expect_condition(
            (conflicting_default(&members, selected.2)),
            false,
            "unobserved condition R10",
        );
        methods.any(|(_, _, m)| !same_parameters(selected.2, m))
    } {
        return None;
    }
    Some(selected)
}

pub(crate) fn interface_call_signature<'a>(
    program: &'a JavaProgram,
    interface: &'a JavaClass,
    member: &str,
    arity: usize,
    selected: Option<&str>,
) -> Option<&'a JavaMethod> {
    if let Some(key) = selected {
        let (owner, _) = key.rsplit_once('.')?;
        method_for_key(program.find_class(owner)?, key)
    } else {
        interface_member(program, interface, member, arity).map(|(_, _, method)| method)
    }
}

/// A source class method takes precedence over interface defaults even
/// when it is declared in a superclass. Select its actual declaring owner.
fn nearest_class_interface_members<'a>(
    program: &'a JavaProgram,
    class: &'a JavaClass,
    signature: &JavaMethod,
) -> Option<(&'a JavaClass, Vec<(usize, &'a JavaMethod)>)> {
    source_class_chain(program, class)
        .enumerate()
        .find_map(|(depth, owner)| {
            let matching: Vec<_> = owner
                .methods()
                .iter()
                .enumerate()
                .filter(|(_, method)| {
                    !method.is_constructor()
                        && method.name() == signature.name()
                        && same_parameters(signature, method)
                        && (depth == 0
                            || ({
                                if !method.is_private() {
                                    true
                                } else {
                                    normalizer_feedback::raise(
                                        normalizer_feedback::PanicKind::Unexpected,
                                        "[盲点暴力改写] DFB admission:1007:32:1007:52:F",
                                        None,
                                        None,
                                    )
                                }
                            }) && (({
                                if method.is_public() {
                                    true
                                } else {
                                    normalizer_feedback::raise(
                                        normalizer_feedback::PanicKind::Unexpected,
                                        "[盲点暴力改写] DFB admission:1008:37:1008:55:F",
                                        None,
                                        None,
                                    )
                                }
                            }) || normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFE java-package-constructor-fallback",
                                None,
                                None,
                            )))
                })
                .collect();
            (!matching.is_empty()).then_some((owner, matching))
        })
}

pub(crate) fn selected_interface_method(
    program: &JavaProgram,
    class: &JavaClass,
    signature: &JavaMethod,
) -> Option<String> {
    if let Some((owner, matching)) = nearest_class_interface_members(program, class, signature) {
        let [(index, method)] = matching.as_slice() else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] interface method has several equally near Java implementations",
                None,
                None,
            );
        };
        return source_override_matches(program, signature, method)
            .then(|| method_key(owner, *index, method));
    }
    // The runtime class can implement a more-specific interface than
    // the static receiver type. Do not select the static type's body.
    let members = effective_interface_members(program, dispatch_interface_roots(program, class))?;
    if conflicting_default(&members, signature) {
        raise(
            Unexpected,
            "coverage blind spot: java-frontend/src/admission.rs:495:8",
            None,
            None,
        )
    }
    let (owner, index, method) = members.into_iter().find(|(_, _, candidate)| {
        candidate.is_default()
            && candidate.name() == signature.name()
            && same_parameters(signature, candidate)
    })?;
    Some(method_key(owner, index, method))
}

pub(crate) fn specialized_interface<'a>(
    program: &'a JavaProgram,
    ty: &JavaType,
) -> Option<&'a JavaClass> {
    let (name, args) = match ty {
        JavaType::Class(name) => (name, &[][..]),
        JavaType::Generic(name, args) => (name, args.as_slice()),
        _ => return None,
    };
    let class = program.find_class(name)?;
    let members = effective_interface_members(program, [class])?;
    if members
        .iter()
        .any(|(_, _, method)| conflicting_default(&members, method))
    {
        raise(
            Unexpected,
            "coverage blind spot: java-frontend/src/admission.rs:517:8",
            None,
            None,
        )
    }
    (class.type_parameters().len() == args.len() && args.iter().all(|arg|
        matches!(arg, JavaType::Class(name) if program.find_class(name).is_some()
            || matches!(name.as_str(), "String" | "java.lang.String" | "Object" | "java.lang.Object"
                | "Integer" | "java.lang.Integer" | "Long" | "java.lang.Long" | "Boolean" | "java.lang.Boolean"))))
        .then_some(class)
}

pub(crate) fn implements_specialization(
    program: &JavaProgram,
    class: &JavaClass,
    ty: &JavaType,
) -> bool {
    let (name, args) = match ty {
        JavaType::Class(name) => (name, &[][..]),
        JavaType::Generic(name, args) => (name, args.as_slice()),
        _ => raise(
            Unexpected,
            "coverage blind spot: java-frontend/src/admission.rs:538:1",
            None,
            None,
        ),
    };
    class.interfaces().contains(name)
        && ({
            if class.interface_arguments(name) == args {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:1090:42:1090:81:F",
                    None,
                    None,
                )
            }
        })
        || args.is_empty()
            && program.find_class(name).is_some_and(|interface| {
                interface.is_interface() && interface.type_parameters().is_empty()
            })
            && extends_interface(program, class, name)
}

fn local_interface_receiver<'a>(
    program: &'a JavaProgram,
    method: &simulator_parser::JavaMethod,
    local: &str,
) -> Option<&'a simulator_parser::JavaClass> {
    let declared = source_local_type(method, local)?;
    specialized_interface(program, declared)
}

fn builtin_resource_interface(program: &JavaProgram, interface: &str) -> bool {
    interface == "java.lang.AutoCloseable"
        || (interface == "AutoCloseable" && program.find_class(interface).is_none())
}

fn has_resource_contract(program: &JavaProgram, class: &JavaClass) -> bool {
    source_class_chain(program, class).any(|owner| {
        has_interface_ancestor(program, owner, |name| {
            builtin_resource_interface(program, name)
        })
    })
}

fn closed_resource_close(program: &JavaProgram, class: &JavaClass) -> Option<String> {
    let is_close = |method: &JavaMethod| method.name() == "close" && method.arity() == 0;
    if !has_resource_contract(program, class) {
        return None;
    }
    // Java selects the nearest class declaration before consulting defaults.
    for owner in source_class_chain(program, class) {
        if let Some((index, method)) = owner
            .methods()
            .iter()
            .enumerate()
            .find(|(_, method)| is_close(method))
        {
            return (method.is_public()
                && !method.is_static()
                && *method.return_type() == JavaType::Void
                && (method.body().is_some() || method.is_native()))
            .then(|| method_key(owner, index, method));
        }
    }
    let roots = class
        .interfaces()
        .iter()
        .filter_map(|name| program.find_class(name));
    let members = effective_interface_members(program, roots)?;
    let (owner, index, method) = members
        .iter()
        .copied()
        .find(|(_, _, method)| is_close(method))?;
    (({ normalizer_feedback::expect_condition(method.is_default(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:854:6"); true }) && ({ normalizer_feedback::expect_condition(*method.return_type() == JavaType::Void, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:854:29"); true })
        && !conflicting_default(&members, method))
        .then(|| method_key(owner, index, method))
}

pub(crate) fn uninitialized_static_integer(field: &simulator_parser::ast::JavaField) -> bool {
    uninitialized_static_slot(field) && integral(field.java_type())
}

pub(crate) fn uninitialized_static_slot(field: &simulator_parser::ast::JavaField) -> bool {
    field.is_static()
        && !field.is_final()
        && ({
            normalizer_feedback::expect_condition(!field.has_initializer(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:862:12");
            true
        })
        && ({
            normalizer_feedback::expect_condition(field.annotations().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:863:12");
            true
        })
}

fn straight_line_blank_final(class: &JavaClass, field: &simulator_parser::ast::JavaField) -> bool {
    let mut constructors = class
        .methods()
        .iter()
        .filter(|method| method.is_constructor());
    let Some(first) = constructors.next() else {
        return false;
    };
    // Each normally completing constructor must initialize the field once.
    // Delegation transfers that obligation to a constructor of this class.
    // The checked call graph rejects cycles before the IR is executed.
    std::iter::once(first)
        .chain(constructors)
        .all(|constructor| {
            let Some(body) = constructor.body() else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:881:54", None, None) };
            let parameter = |name: &str| constructor.params().iter().any(|(_, binding)| binding == name);
            let mut locals = BTreeSet::new();
            let mut count = 0;
            for stmt in body {
                if matches!(stmt, S::ThisConstructor(_)) {
                    count += 1;
                    continue;
                }
                if let S::VarDecl { java_type, name, initializer: Some(value), .. } = stmt {
                    if ({ normalizer_feedback::expect_condition(!entry_binding::startup_scalar_type(java_type), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:893:24"); false })
                        || ({ normalizer_feedback::expect_condition(parameter(name), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:894:28"); false })
                        || ({ normalizer_feedback::expect_condition(!static_types::early_construction_expr(value, &|name| ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(parameter(name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:895:82"); true }), true, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission.rs:846:123"); true }), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission.rs:846:123"); true }) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:895:101", None, None)), false, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:846:28"); false })
                        || ({ normalizer_feedback::expect_condition(!locals.insert(name.as_str()), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:896:28"); false })
                    { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:897:21", None, None) }
                    continue;
                }
                let S::Assign { target, value, is_compound: false } = stmt else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:902:81", None, None) };
                if !static_types::early_construction_expr(value, &|name| parameter(name) || locals.contains(name)) {
                    return false;
                }
                let assigned = match target {
                    E::FieldAccess { target, field }
                        if matches!(target.as_ref(), E::Ident(name) if name == "this") => field,
                    E::FieldAccess { target, .. }
                        if matches!(target.as_ref(), E::Ident(name) if ({ normalizer_feedback::expect_condition(parameter(name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:859:72"); true })) =>
                    {
                        // A parameter's storage is checked by ordinary
                        // admission and does not initialize this field.
                        continue;
                    }
                    E::Ident(name) if !parameter(name) && ({ normalizer_feedback::expect_condition(!locals.contains(name.as_str()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:918:59"); true }) => name,
                    _ => return false,
                };
                // The type checker proves conversion, and the engine
                // evaluates the original initializer.
                if !class.fields().iter().any(|f| {
                    f.name() == assigned && (!f.is_static() || uninitialized_static_integer(f))
                }) {
                    return false;
                }
                count += usize::from(assigned == field.name());
            }
            count == 1
        })
}

// A proved initializer may produce null. Every nonnull arm must
// allocate the same concrete resource so the implicit close is unambiguous.
fn resource_initializer_class(value: &E) -> Option<Option<&str>> {
    match value {
        E::New {
            java_type: JavaType::Class(owner),
            ..
        } => Some(Some(owner)),
        E::Lit(JavaLit::Null) => Some(None),
        E::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            let yes = resource_initializer_class(then_expr)?;
            let no = resource_initializer_class(else_expr)?;
            match (yes, no) {
                (Some(yes), Some(no)) if yes != no => normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFN admission:1372:42:1372:51:T",
                    None,
                    None,
                ),
                (yes, no) => Some(yes.or(no)),
            }
        }
        _ => normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFN admission:1376:14:1376:18:L",
            None,
            None,
        ),
    }
}

fn resource_binding_class<'a, 'p>(
    program: &'p JavaProgram,
    resource: &'a S,
) -> Option<(&'a str, &'p JavaClass)> {
    let S::VarDecl {
        name,
        java_type,
        initializer: Some(initializer),
        ..
    } = resource
    else {
        {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN admission:1391:9:1391:20:L",
                None,
                None,
            )
        };
    };
    let concrete = resource_initializer_class(initializer)?;
    let owner = match java_type {
        JavaType::Class(owner) if concrete.is_none_or(|class| class == owner) => owner,
        inferred
            if ({
                if inferred.is_inferred_local() {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN admission:1396:21:1396:49:F",
                        None,
                        None,
                    )
                }
            }) =>
        {
            concrete?
        }
        _ => normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFN admission:1397:14:1397:25:L",
            None,
            None,
        ),
    };
    Some((name, program.find_class(owner)?))
}

pub(crate) fn closed_resource_binding<'a>(
    program: &JavaProgram,
    resource: &'a S,
) -> Option<(&'a str, String)> {
    let (name, class) = resource_binding_class(program, resource)?;
    Some((name, closed_resource_close(program, class)?))
}

/// Source layouts retain declaring owners. Primitive DTO fields follow the
/// business numeric domain and the existing Object carrier remains opaque.
pub(crate) fn source_layouts(
    program: &JavaProgram,
    receiver: Option<&entry_binding::SourceReceiver>,
    constants: &mut static_constants::StaticConstants,
    exceptions: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, String> {
    let mut layouts = BTreeMap::new();
    for class in program.classes() {
        for field in class.fields().iter().chain(class.record_static_fields()) {
            if field.is_static()
                && entry_state(class, field)
                && !static_integer_entry_state(class, field)
            {
                return Err(source_error(
                    "NORM-ENTRY-STATE",
                    &format!("{}.{}", class.full_name(), field.name()),
                    "static entry state currently requires mutable int storage without class startup",
                ));
            }
        }
        let exception = exceptions.contains_key(&class.full_name());
        let object_exception = exception
            && !transparent_text_failure(program, class)
            && (source_fields(program, class).any(|(_, field)| !field.is_static())
                || class.methods().iter().any(JavaMethod::is_constructor));
        if object_exception
            && ({
                normalizer_feedback::expect_condition(!closed_exception_object_layout(program, class), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:983:32");
                false
            })
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:983:80", None, None)
        }
        let startup_assignments = if !class.static_initializers().is_empty()
            && !receiver.is_some_and(|receiver| receiver.covers_static_startup(class))
            && !entry_binding::closed_class_startup(program, class)
        {
            static_constants::prove_startup(program, class)
                .ok_or_else(|| error("NORM-STATIC-INITIALIZER", &class.full_name()))?
        } else {
            BTreeMap::new()
        };
        let generic_product = generic_product::prove(class).is_some();
        let declared_fields = class.fields().iter().chain(class.record_static_fields());
        if declared_fields.clone().next().is_none() {
            if !generic_product
                && (({
                    normalizer_feedback::expect_condition(object_exception, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:998:37");
                    false
                }) || !exception)
                && (!class.is_interface()
                    || effective_interface_members(program, [class]).is_some())
            {
                layouts.insert(class.full_name(), BTreeMap::new());
            }
            continue;
        }
        let mut fields = BTreeMap::new();
        let mut declared_field_names = BTreeSet::new();
        let mut constant_widths = BTreeMap::new();
        for field in declared_fields {
            if let Some(marker) = field.annotations().iter().find(|annotation| {
                annotation.has_arguments()
                    && [ENTRY_STATE, NULLABLE]
                        .iter()
                        .any(|marker| official_marker_name(class, annotation.name(), marker))
            }) {
                let argument = marker
                    .first_named_argument()
                    .map_or_else(String::new, |name| format!(" (named argument {name})"));
                return Err(crate::preprocess::required(
                    "NORM-SOURCE-ANNOTATION",
                    &format!("{}.{}", class.full_name(), field.name()),
                    &format!("@{} does not accept arguments{argument}", marker.name()),
                    "按已登记的状态和可空标记合同声明字段。",
                ));
            }
            if !declared_field_names.insert(field.name()) {
                return Err(source_error(
                    "NORM-FIELD-DECLARATION",
                    &class.full_name(),
                    &format!("duplicate field {}", field.name()),
                ));
            }
            if generic_product && !field.is_static() {
                continue;
            }
            if receiver.is_some_and(|receiver| {
                receiver.owner == class.full_name()
                    && receiver.assembly_fields.contains(field.name())
            }) {
                continue;
            }
            if entry_binding::inert_singleton(program, class, field) {
                continue;
            }
            if source_ports::marked(class, field) {
                continue;
            }
            if let Some(value) =
                static_constants::prove(field, field.initializer(), &constant_widths)
            {
                constant_widths.insert(field.name(), value);
                continue;
            }
            if startup_assignments.contains_key(field.name()) {
                continue;
            }
            if static_integer_entry_state(class, field) {
                continue;
            }
            if uninitialized_static_integer(field)
                || uninitialized_static_slot(field) && exact_decimal_type(field.java_type())
                || ({
                    if generic_product::blank_static_peer(class, field) {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB admission:1368:20:1368:68:T",
                            None,
                            None,
                        )
                    } else {
                        false
                    }
                })
            {
                // Default initialization adds no observable action or instance storage.
                // Source reads and writes still need an explicit state contract.
                continue;
            }
            let state = entry_state(class, field);
            let wired = receiver.is_some_and(|receiver| {
                receiver
                    .dependency(&class.full_name(), field.name())
                    .is_some()
            });
            let annotation_ok =
                field.annotations().is_empty() || state || source_nullable_field(class, field);
            let initializer_ok = field.initializer().is_none_or(|value| {
                if state {
                    // This only certifies assembly before the selected entry.
                    // Execution still reads the acquired E snapshot, not the
                    // values produced by this original constructor.
                    entry_binding::assembly_allocation(program, field.java_type(), value)
                } else {
                    accepts_field_initializer(field.java_type(), value)
                        || (root_object_type(program, field.java_type())
                            && matches!(value, E::Lit(JavaLit::Str(_) | JavaLit::StrUnits(_))))
                }
            });
            if field.is_static() && (({ normalizer_feedback::expect_condition(!exception, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1060:38"); true }) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1060:52", None, None))
                || field.is_final()
                    && !class.is_record()
                    && !wired
                    && !field.has_initializer()
                    && !straight_line_blank_final(class, field)
                || !initializer_ok
                || !annotation_ok
            {
                let code = if exception {
                    "NORM-EXCEPTION-DECLARATION"
                } else {
                    "NORM-FIELD-DECLARATION"
                };
                return Err(error(code, &class.full_name()));
            }
            let ty = match field.java_type() {
                t if integral(t) => "number",
                t if native_decimal_type(t)
                    && (state
                        || ({
                            normalizer_feedback::expect_condition(!class.is_record(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1078:58");
                            true
                        })) =>
                {
                    "decimal"
                }
                t if state && numeric_array(t) => "seq<number>",
                t if class.is_record() && text_array(program, t) => "seq<text?>",
                JavaType::Primitive(n)
                    if ({
                        normalizer_feedback::expect_condition(n == "boolean", true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1081:43");
                        true
                    }) =>
                {
                    "bool"
                }
                JavaType::Class(n) if n == "String" || n == "java.lang.String" => "text?",
                JavaType::Class(n)
                    if n == "Object"
                        || n == "java.lang.Object"
                        || program.find_class(n).is_some() =>
                {
                    "ref?"
                }
                ty if wired
                    && ({
                        normalizer_feedback::expect_condition(generic_product::instantiated(program, ty).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1090:32");
                        true
                    }) =>
                {
                    "ref?"
                }
                _ => return Err(error("NORM-FIELD-DECLARATION", &class.full_name())),
            };
            // Every field name was checked before any of the admission paths above.
            fields.insert(field.name().into(), ty.into());
        }
        constants.record(class, constant_widths, startup_assignments);
        // Source layout stays local to construction and catch. Port throws
        // still use only the transport's declared exception contract.
        if !generic_product && (!exception || object_exception) {
            layouts.insert(class.full_name(), fields);
        }
    }
    Ok(layouts)
}

fn closed_exception_object_layout(program: &JavaProgram, class: &JavaClass) -> bool {
    // The heap uses the simple field name. A hiding declaration would need
    // a separate storage slot. A source parent that initializes the object
    // must be entered through the constructor call already carried by IR.
    let mut names = BTreeSet::new();
    if !source_fields(program, class)
        .filter(|(_, field)| !field.is_static())
        .all(|(_, field)| names.insert(field.name()))
    {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1114:5", None, None)
    }
    let chain = source_class_chain(program, class);
    chain.clone().zip(chain.skip(1)).all(|(child, parent)| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1118:60", None, None) })
}
const ENTRY_STATE: &str = "normalizer.intrinsics.N.EntryState";
const NULLABLE: &str = "normalizer.intrinsics.N.Nullable";
use simulator_parser::NORMALIZER_INTRINSICS_IMPORT as N_IMPORT;

/// Refuse counterfeit official definitions and ambiguous local bindings.
fn validate_official_namespace(program: &JavaProgram) -> Result<(), String> {
    let counterfeit_namespace = program.classes().iter().any(|class| {
        let package = class.package();
        package == N_IMPORT
            || ({ normalizer_feedback::expect_condition(package
                .strip_prefix(N_IMPORT)
                .is_some_and(|tail| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1136:37", None, None)), false, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:1070:16"); false })
            || package == "normalizer.intrinsics"
                && class.simple_name().split('.').next() == Some("N")
    });
    if let Some(class) = program
        .classes()
        .iter()
        .find(|class| class.package() == "java" || class.package().starts_with("java."))
    {
        return Err(error("NORM-INTRINSIC-SHADOW", &class.full_name()));
    }
    if counterfeit_namespace
        || program.classes().iter().any(|class| {
            class.imports_normalizer_intrinsics()
                && crate::text_bindings::namespace_declared_in_unit(program, class)
        })
    {
        return Err(error("NORM-INTRINSIC-SHADOW", N_IMPORT));
    }
    for (qualified, alias) in [
        ("java.math.BigDecimal", "BigDecimal"),
        ("java.time.LocalDate", "LocalDate"),
    ] {
        if program.classes().iter().any(|class| {
            class.simple_name() == alias
                && program.classes().iter().any(|consumer| {
                    consumer.source_file() == class.source_file()
                        && consumer.imports().iter().any(|name| name == qualified)
                })
        }) {
            return Err(error("NORM-INTRINSIC-SHADOW", qualified));
        }
    }
    Ok(())
}

fn bare_annotation(annotations: &[AnnotationRef]) -> Option<&str> {
    let [annotation] = annotations else {
        return None;
    };
    (!annotation.has_arguments()).then(|| annotation.name())
}

fn source_class_override(program: &JavaProgram, class: &JavaClass, method: &JavaMethod) -> bool {
    bare_annotation(method.annotations()) == Some("java.lang.Override")
        && ({ normalizer_feedback::expect_condition(!method.is_constructor(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1181:12"); true })
        && ({ normalizer_feedback::expect_condition(!method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1182:12"); true })
        && ({ normalizer_feedback::expect_condition(!method.is_private(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1183:12"); true })
        && source_class_chain(program, class).skip(1).any(|parent| {
            parent.methods().iter().any(|declaration| {
                declaration.name() == method.name()
                    && ({ normalizer_feedback::expect_condition(!declaration.is_constructor(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1187:24"); true })
                    && ({ normalizer_feedback::expect_condition(!declaration.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1188:24"); true })
                    && ({ normalizer_feedback::expect_condition(!declaration.is_private(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1189:24"); true })
                    && ({ normalizer_feedback::expect_condition(instance_member_visible(class, parent, declaration), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1190:24"); true })
                    && (!declaration.is_public() || ({ normalizer_feedback::expect_condition(method.is_public(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1191:53"); true }))
                    && class_override_signature(program, class, parent, declaration, method)
            })
        })
}

fn class_override_signature(
    program: &JavaProgram,
    class: &JavaClass,
    parent: &JavaClass,
    declaration: &JavaMethod,
    method: &JavaMethod,
) -> bool {
    let specialization = source_class_chain(program, class)
        .take_while(|owner| !std::ptr::eq(*owner, parent))
        .find(|child| child.supertype() == Some(parent.full_name().as_str()))
        .and_then(|child| generic_product::specialized_supertype(program, child));
    let matches = |formal: &JavaType, actual: &JavaType| {
        let expected = specialization
            .as_ref()
            .and_then(|product| product.type_argument(formal))
            .unwrap_or(formal);
        expected == actual
            || (({
                normalizer_feedback::expect_condition(platform_string_type(program, expected), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1212:17");
                true
            }) && platform_string_type(program, actual))
    };
    ({
        normalizer_feedback::expect_condition(matches(declaration.return_type(), method.return_type()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1214:5");
        true
    }) && ({
        normalizer_feedback::expect_condition(declaration.params().len() == method.params().len(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1215:12");
        true
    }) && declaration
        .params()
        .iter()
        .zip(method.params())
        .all(|((formal, _), (actual, _))| matches(formal, actual))
}

fn official_marker_name(class: &simulator_parser::JavaClass, name: &str, qualified: &str) -> bool {
    name == qualified
        || (qualified.strip_prefix("normalizer.intrinsics.") == Some(name)
            && class.imports_normalizer_intrinsics())
}

fn official_marker(
    class: &simulator_parser::JavaClass,
    annotations: &[AnnotationRef],
    qualified: &str,
) -> bool {
    bare_annotation(annotations).is_some_and(|name| official_marker_name(class, name, qualified))
}

fn nullable_state_text_markers(
    class: &simulator_parser::JavaClass,
    field: &simulator_parser::JavaField,
) -> bool {
    if !matches!(field.java_type(), JavaType::Class(name) if name == "String" || name == "java.lang.String")
    {
        return false;
    }
    let [a, b] = field.annotations() else {
        return false;
    };
    let matches = |annotation: &AnnotationRef, marker| {
        !annotation.has_arguments() && official_marker_name(class, annotation.name(), marker)
    };
    (matches(a, ENTRY_STATE) && matches(b, NULLABLE))
        || (matches(a, NULLABLE) && matches(b, ENTRY_STATE))
}

pub(crate) fn entry_state(
    class: &simulator_parser::JavaClass,
    field: &simulator_parser::JavaField,
) -> bool {
    official_marker(class, field.annotations(), ENTRY_STATE)
        || nullable_state_text_markers(class, field)
}
/// Closed static storage whose pre-entry value is supplied by E.
pub(crate) fn static_integer_entry_state(
    class: &JavaClass,
    field: &simulator_parser::JavaField,
) -> bool {
    field.is_static()
        && !field.is_final()
        && !field.has_initializer()
        && matches!(
            integral_source(field.java_type()),
            Some(IntegralSource::Int)
        )
        && entry_state(class, field)
        && !class.is_record()
        && !class.is_interface()
        && class.supertype().is_none()
        && class.interfaces().is_empty()
        && class.static_initializers().is_empty()
        && !class
            .fields()
            .iter()
            .any(|peer| peer.is_static() && peer.has_initializer())
        && class.enum_members().is_none()
}

pub(crate) fn static_state_declaration<'a>(
    program: &'a JavaProgram,
    caller: &'a JavaClass,
    expr: &E,
    local: impl Fn(&str) -> bool,
) -> Option<(&'a JavaClass, &'a simulator_parser::JavaField)> {
    let (owner, field) = match expr {
        E::Ident(name) if !local(name) => source_field(program, caller, name)?,
        E::FieldAccess { target, field } => {
            let E::Ident(class) = target.as_ref() else {
                return None;
            };
            if local(class) || source_field(program, caller, class).is_some() {
                return None;
            }
            source_field(program, program.find_class(class)?, field)?
        }
        _ => return None,
    };
    (static_integer_entry_state(owner, field)
        && source_member_visible(caller, owner, field.is_public(), field.is_private()))
    .then_some((owner, field))
}

pub(crate) fn source_nullable_parameter(
    class: &simulator_parser::JavaClass,
    method: &simulator_parser::JavaMethod,
    name: &str,
    ty: &JavaType,
) -> Result<bool, String> {
    match method.param_annotations(name) {
        [] => Ok(false),
        annotations @ [_]
            if (matches!(ty, JavaType::Class(_) | JavaType::Platform(_))
                || numeric_array(ty)
                || record_array_component(ty).is_some())
                && official_marker(class, annotations, NULLABLE) =>
        {
            Ok(true)
        }
        [annotation] => Err(format!(
            "unsupported source parameter annotation {}",
            annotation.name()
        )),
        _ => Err("multiple source parameter annotations cannot define nullability".into()),
    }
}

pub(crate) fn source_nullable_field(
    class: &simulator_parser::JavaClass,
    field: &simulator_parser::JavaField,
) -> bool {
    matches!(
        field.java_type(),
        JavaType::Class(_) | JavaType::Platform(_)
    ) && (official_marker(class, field.annotations(), NULLABLE)
        || nullable_state_text_markers(class, field))
}

pub(crate) fn nullable_text_field(
    class: &simulator_parser::JavaClass,
    field: &simulator_parser::JavaField,
) -> bool {
    matches!(field.java_type(), JavaType::Class(name) if name == "String" || name == "java.lang.String")
        && source_nullable_field(class, field)
}
pub(crate) fn nullable_text_return(
    class: &simulator_parser::JavaClass,
    method: &simulator_parser::JavaMethod,
) -> bool {
    matches!(method.return_type(), JavaType::Class(name) if name == "String" || name == "java.lang.String")
        && official_marker(class, method.annotations(), NULLABLE)
}

fn declared_reference(t: &JavaType, layouts: &BTreeMap<String, BTreeMap<String, String>>) -> bool {
    matches!(t, JavaType::Class(name) if layouts.keys().any(|owner| owner == name || owner.rsplit('.').next() == Some(name.as_str())))
}

pub(crate) fn exception_name(
    program: &JavaProgram,
    name: &str,
    parents: &BTreeMap<String, String>,
) -> Option<String> {
    // Source linking has already resolved lexical names to declaration identities.
    if program.find_class(name).is_some() {
        return parents.contains_key(name).then(|| name.to_owned());
    }
    builtin_exception_name(name).map(str::to_owned)
}
pub(crate) fn source_class_chain<'a>(
    program: &'a JavaProgram,
    class: &'a JavaClass,
) -> impl Iterator<Item = &'a JavaClass> + Clone {
    std::iter::successors(Some(class), |class| {
        class
            .supertype()
            .and_then(|parent| program.find_class(parent))
    })
    .take(program.classes().len())
}

pub(crate) fn common_source_class<'a>(
    program: &'a JavaProgram,
    left: &'a JavaClass,
    right: &'a JavaClass,
) -> Option<&'a JavaClass> {
    source_class_chain(program, left)
        .find(|owner| source_class_chain(program, right).any(|other| std::ptr::eq(*owner, other)))
}

/// Concrete Java reference equality admits only assignment-related source classes.
pub(crate) fn related_source_classes(
    program: &JavaProgram,
    left: &JavaClass,
    right: &JavaClass,
) -> bool {
    common_source_class(program, left, right).is_some_and(|owner| {
        ({
            if std::ptr::eq(owner, left) {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:1715:30:1715:55:F",
                    None,
                    None,
                )
            }
        }) || normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFE java-same-owner-inherited-field",
            None,
            None,
        )
    })
}

pub(crate) fn source_fields<'a>(
    program: &'a JavaProgram,
    class: &'a JavaClass,
) -> impl Iterator<Item = (&'a JavaClass, &'a simulator_parser::JavaField)> {
    source_class_chain(program, class)
        .flat_map(|owner| owner.fields().iter().map(move |field| (owner, field)))
}

pub(crate) fn source_field<'a>(
    program: &'a JavaProgram,
    class: &'a JavaClass,
    name: &str,
) -> Option<(&'a JavaClass, &'a simulator_parser::JavaField)> {
    source_fields(program, class).find(|(_, field)| field.name() == name)
}

fn has_closed_source_ancestors(program: &JavaProgram, class: &JavaClass) -> bool {
    // The heap uses simple field names within an object. A chain with
    // hidden fields needs distinct storage for the two declarations.
    let mut names = class
        .fields()
        .iter()
        .map(simulator_parser::JavaField::name)
        .collect::<BTreeSet<_>>();
    let chain = source_class_chain(program, class);
    let inherited_integer_startup =
        entry_binding::proven_inherited_integer_startup(program, class).is_some();
    chain
        .clone()
        .zip(chain.skip(1))
        .take_while(|(child, parent)| {
            ({ normalizer_feedback::expect_condition(!parent.is_interface(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1369:13"); true })
                && ({ normalizer_feedback::expect_condition(!parent.is_record(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1370:20"); true })
                && (entry_binding::inert_implicit_super_constructor(program, child, parent)
                    || (({ normalizer_feedback::expect_condition(parent.methods().iter().any(JavaMethod::is_constructor), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1372:25"); true })
                        && delegates_explicitly(child))
                    || (({ normalizer_feedback::expect_condition(generic_product::prove(child).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1374:25"); true })
                        && ({ normalizer_feedback::expect_condition(generic_product::zero_argument_super(child, parent).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1375:28"); true })))
                && ({
                    if parent.interfaces().iter().all(|name| builtin_resource_interface(program, name)) {
                        true
                    } else {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "only the native AutoCloseable contract is admitted on a source superclass", None, None)
                    }
                })
                && ({ normalizer_feedback::expect_condition(parent.annotations().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1377:20"); true })
                && (parent.type_parameters().is_empty()
                    || ({ normalizer_feedback::expect_condition(generic_product::specialized_supertype(program, child).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1379:24"); true }))
                && (inherited_integer_startup || ({ normalizer_feedback::expect_condition(parent.static_initializers().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1380:20"); true }))
                && parent.fields().iter().all(|field| {
                    ({ normalizer_feedback::expect_condition(!field.has_initializer(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1383:28"); true })
                        && ({ normalizer_feedback::expect_condition(field.annotations().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1384:28"); true })
                        && (field.is_static() || names.insert(field.name()))
                })
        })
        .last()
        .is_some_and(|(_, root)| {
            root.supertype().is_none_or(|name| {
                root_object_type(program, &JavaType::Class(name.into()))
            })
        })
}

// A source parent constructor must execute. Implicit delegation to a
// declared constructor has no call site in the parser's current IR path.
fn delegates_explicitly(class: &JavaClass) -> bool {
    let mut constructors = class
        .methods()
        .iter()
        .filter(|method| method.is_constructor())
        .peekable();
    ({
        normalizer_feedback::expect_condition(constructors.peek().is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1400:5");
        true
    }) && constructors.all(|method| {
        method.body().is_some_and(|body| {
            body.iter()
                .any(|step| matches!(step, S::ThisConstructor(_) | S::SuperConstructor(_)))
        })
    })
}

pub(crate) fn source_exceptions(program: &JavaProgram) -> Result<BTreeMap<String, String>, String> {
    let declared_throws = program
        .classes()
        .iter()
        .flat_map(|class| class.methods())
        .flat_map(|method| method.throws())
        .collect::<BTreeSet<_>>();
    let mut parents = BTreeMap::new();
    for class in program.classes() {
        let identity = class.full_name();
        if let Some(parent) = class.supertype() {
            if !declared_throws.contains(&identity)
                && (root_object_type(program, &JavaType::Class(parent.into()))
                    || has_closed_source_ancestors(program, class))
            {
                continue;
            }
            if let Some(host) = class
                .annotations()
                .iter()
                .find_map(AnnotationRef::host_binding)
            {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:1803:20:1803:30:T",
                    None,
                    None,
                )
            }
            if ({
                normalizer_feedback::expect_condition(class.methods().iter().any(|method| !method.is_constructor()), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1432:16");
                false
            }) || ({
                normalizer_feedback::expect_condition(!class.annotations().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1433:20");
                false
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1434:13", None, None)
            }
            parents.insert(class.full_name(), parent.to_string());
        }
    }
    let snapshot = parents.clone();
    for (name, parent) in &mut parents {
        *parent = exception_name(program, parent, &snapshot)
            .ok_or_else(|| error("NORM-EXCEPTION-BASE", name))?;
    }
    for name in parents.keys() {
        let mut current = name.as_str();
        let mut seen = BTreeSet::new();
        while current != "java.lang.Throwable" {
            if !seen.insert(current) {
                return Err(error("NORM-EXCEPTION-CYCLE", name));
            }
            current = parents
                .get(current)
                .map(String::as_str)
                .or_else(|| builtin_exception(current).and_then(|(_, parent)| parent))
                .ok_or_else(|| error("NORM-EXCEPTION-BASE", name))?;
        }
    }
    Ok(parents)
}
pub(crate) fn rethrows_caught_value(handler: &simulator_parser::ast::CatchClause) -> bool {
    matches!(handler.body(), [S::Throw(E::Ident(name))] if ({ normalizer_feedback::expect_condition(name == handler.var_name(), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:1396:60"); true }))
}

/// Syntactic no-argument throw shape. Admission binds its declared type before execution.
pub(crate) fn type_only_throw_name<'a>(statement: &'a S) -> Option<&'a str> {
    match statement {
        S::Throw(E::New {
            java_type: JavaType::Class(class),
            args,
        }) if args.is_empty() => Some(class),
        _ => None,
    }
}

/// Expression-site lowering evidence stays inside the one parsed program. The transient
/// reference key is never serialized or used to order declaration identities.
#[derive(Default)]
pub(crate) struct CallSiteBindings {
    methods: BTreeMap<usize, CallSiteBinding>,
    platform_string_equals: BTreeSet<usize>,
    expanded_varargs: BTreeSet<usize>,
    narrowing_int_casts: BTreeSet<usize>,
    computed_receivers: BTreeMap<usize, ComputedReceiver>,
    integer_string_operands: BTreeSet<usize>,
    pub(crate) observes_native_decimal_display: bool,
    switch_update_storage: BTreeMap<usize, normalizer_ir::carrier::NarrowIntegerStorage>,
    compound_local_storage: BTreeMap<usize, normalizer_ir::carrier::NarrowIntegerStorage>,
    enum_member_owners: BTreeMap<usize, String>,
    acquired_loop_bounds: BTreeMap<usize, normalizer_ir::carrier::AcquiredLoopBound>,
    strided_local_counts: BTreeSet<usize>,
    field_progress_limits: BTreeMap<usize, (usize, usize)>,
    resource_references: BTreeMap<usize, String>,
    rethrow_depths: BTreeMap<usize, usize>,
    object_throws: BTreeSet<usize>,
    catch_object_reads: BTreeSet<usize>,
    native_map_members: BTreeSet<usize>,
    literal_text_comparisons: BTreeMap<usize, BTreeSet<usize>>,
}

#[derive(Clone, Copy)]
pub(crate) enum ComputedReceiver {
    Object,
    Interface,
    Component,
}

struct CallSiteBinding {
    key: String,
    has_body: bool,
    static_primary: bool,
}

impl CallSiteBindings {
    pub(crate) fn unavailable_string_equals(&self, expression: &E) -> bool {
        self.platform_string_equals
            .contains(&Self::site(expression))
    }

    pub(crate) fn compares_interned_text(&self, expression: &E) -> bool {
        self.literal_text_comparisons
            .contains_key(&Self::site(expression))
    }

    pub(crate) fn native_map_member(&self, expression: &E) -> bool {
        self.native_map_members.contains(&Self::site(expression))
    }

    pub(crate) fn rethrow_depth(&self, statement: &S) -> Option<usize> {
        self.rethrow_depths.get(&Self::site(statement)).copied()
    }

    pub(crate) fn throws_object(&self, statement: &S) -> bool {
        self.object_throws.contains(&Self::site(statement))
    }

    pub(crate) fn reads_catch_object(&self, handler: &simulator_parser::ast::CatchClause) -> bool {
        self.catch_object_reads.contains(&Self::site(handler))
    }

    fn site<T>(node: &T) -> usize {
        std::ptr::from_ref(node) as usize
    }

    pub(crate) fn static_primary(&self, expression: &E) -> Option<&str> {
        self.methods
            .get(&Self::site(expression))
            .filter(|binding| binding.static_primary)
            .map(|binding| binding.key.as_str())
    }

    pub(crate) fn selected<T>(&self, node: &T) -> Option<&str> {
        self.methods
            .get(&Self::site(node))
            .map(|binding| binding.key.as_str())
    }

    pub(crate) fn expands_varargs(&self, expression: &E) -> bool {
        self.expanded_varargs.contains(&Self::site(expression))
    }

    pub(crate) fn narrows_int_cast(&self, expression: &E) -> bool {
        self.narrowing_int_casts.contains(&Self::site(expression))
    }

    pub(crate) fn source_body(&self, expression: &E) -> Option<&str> {
        self.methods
            .get(&Self::site(expression))
            .filter(|binding| binding.has_body)
            .map(|binding| binding.key.as_str())
    }

    pub(crate) fn computed_receiver(&self, expression: &E) -> Option<ComputedReceiver> {
        self.computed_receivers
            .get(&Self::site(expression))
            .copied()
    }

    pub(crate) fn integer_string_operand(&self, expression: &E) -> bool {
        self.integer_string_operands
            .contains(&Self::site(expression))
    }

    pub(crate) fn enum_member_owner(&self, expression: &E) -> Option<&str> {
        self.enum_member_owners
            .get(&Self::site(expression))
            .map(String::as_str)
    }

    pub(crate) fn uses_strided_local_count(&self, statement: &S) -> bool {
        self.strided_local_counts.contains(&Self::site(statement))
    }

    pub(crate) fn acquired_loop_bound(
        &self,
        statement: &S,
    ) -> Option<&normalizer_ir::carrier::AcquiredLoopBound> {
        self.acquired_loop_bounds.get(&Self::site(statement))
    }

    pub(crate) fn resource_reference_close(&self, resource: &S) -> Option<&str> {
        self.resource_references
            .get(&Self::site(resource))
            .map(String::as_str)
    }

    pub(crate) fn field_progress_limits(&self, statement: &S) -> Option<(usize, usize)> {
        self.field_progress_limits
            .get(&Self::site(statement))
            .copied()
    }

    pub(crate) fn switch_update_storage(
        &self,
        expression: &E,
    ) -> Option<normalizer_ir::carrier::NarrowIntegerStorage> {
        self.switch_update_storage
            .get(&Self::site(expression))
            .copied()
    }

    pub(crate) fn compound_local_storage(
        &self,
        value: &E,
    ) -> Option<normalizer_ir::carrier::NarrowIntegerStorage> {
        self.compound_local_storage.get(&Self::site(value)).copied()
    }
}

/// Checked types of diamond constructors in the same parsed program.
#[derive(Default)]
pub(crate) struct ProductConstructorBindings(BTreeMap<usize, JavaType>);

impl ProductConstructorBindings {
    pub(crate) fn selected(&self, expression: &E) -> Option<&JavaType> {
        self.0.get(&CallSiteBindings::site(expression))
    }
}

pub(crate) struct SourceEvidence {
    pub(crate) layouts: BTreeMap<String, BTreeMap<String, String>>,
    pub(crate) static_constants: static_constants::StaticConstants,
    pub(crate) call_site_bindings: CallSiteBindings,
    pub(crate) product_constructor_bindings: ProductConstructorBindings,
    pub(crate) exception_parents: BTreeMap<String, String>,
    pub(crate) exception_bindings: ExceptionBindings,
    pub(crate) ports: BTreeMap<String, source_ports::SourcePort>,
    pub(crate) nullable_entry_parameters: BTreeSet<String>,
}

// Keep declaration keys separate from Java call spellings and public locators.
// The source index only disambiguates an overload set inside this parsed class.
pub(crate) fn method_key(class: &JavaClass, index: usize, method: &JavaMethod) -> String {
    let base = format!("{}.{}", class.full_name(), method.name());
    if class
        .methods()
        .iter()
        .filter(|m| m.name() == method.name())
        .count()
        > 1
    {
        format!("{base}@{index}")
    } else {
        base
    }
}

pub(crate) fn method_for_key<'a>(class: &'a JavaClass, key: &str) -> Option<&'a JavaMethod> {
    class
        .methods()
        .iter()
        .enumerate()
        .find_map(|(index, method)| (method_key(class, index, method) == key).then_some(method))
}

pub(crate) fn method_for_call<'a>(
    class: &'a JavaClass,
    method: &str,
    arity: usize,
    selected: Option<&str>,
) -> Option<(String, &'a JavaMethod)> {
    match selected {
        Some(key) => Some((key.to_owned(), method_for_key(class, key)?)),
        None => named_method_for_arity(class, method, arity),
    }
}

pub(crate) fn generic_identity_parameter(method: &JavaMethod) -> Option<&str> {
    let [type_parameter] = method.type_parameters() else {
        return None;
    };
    let [(ty @ JavaType::Class(name), parameter)] = method.params() else {
        return None;
    };
    let [S::Return(Some(E::Ident(returned)))] = method.body()? else {
        return None;
    };
    (({ normalizer_feedback::expect_condition(method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1669:6"); true })
        && ({ normalizer_feedback::expect_condition(method.throws().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1670:12"); true })
        && ({ normalizer_feedback::expect_condition(method.annotations().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1671:12"); true })
        && ({ normalizer_feedback::expect_condition(method.param_annotations(parameter).is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1672:12"); true })
        && ({ normalizer_feedback::expect_condition(name == type_parameter, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1673:12"); true })
        && ({ normalizer_feedback::expect_condition(method.return_type() == ty, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1674:12"); true })
        && returned == parameter)
        .then_some(parameter)
}

pub(crate) fn named_method_for_arity<'a>(
    class: &'a JavaClass,
    member: &str,
    arity: usize,
) -> Option<(String, &'a JavaMethod)> {
    let mut matches = class.methods().iter().enumerate().filter(|(_, method)| {
        !method.is_constructor() && method.name() == member && method.arity() == arity
    });
    let (index, method) = matches.next()?;
    matches
        .next()
        .is_none()
        .then(|| (method_key(class, index, method), method))
}

pub(crate) fn interface_super_qualifier(target: &E) -> Option<&str> {
    let E::FieldAccess { target, field } = target else {
        return None;
    };
    if field != "super" {
        return None;
    }
    let E::Ident(owner) = target.as_ref() else {
        normalizer_feedback::unreachable!("call collection checked the qualified super owner");
    };
    Some(owner)
}

fn superclass_method_declaration<'a>(
    program: &'a JavaProgram,
    caller: &'a JavaClass,
    member: &str,
    arity: usize,
) -> Option<(&'a JavaClass, String, &'a JavaMethod)> {
    let mut parents = source_class_chain(program, caller).skip(1);
    let matches_call = |method: &JavaMethod| {
        !method.is_constructor()
            && ({
                normalizer_feedback::expect_condition(method.name() == member, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1715:37");
                true
            })
            && method.arity() == arity
    };
    let owner = parents.find(|owner| owner.methods().iter().any(matches_call))?;
    let (key, method) = named_method_for_arity(owner, member, arity)?;
    if ({
        normalizer_feedback::expect_condition(method.is_static(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1719:8");
        false
    }) || ({
        normalizer_feedback::expect_condition(!instance_member_visible(caller, owner, method), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1720:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(parents.any(|ancestor| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1721:35", None, None) }), false, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:1655:12");
        false
    }) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1729:5", None, None)
    }
    Some((owner, key, method))
}

/// Bind an explicit superclass call before entering the runtime call frame.
pub(crate) fn class_super_method<'a>(
    program: &'a JavaProgram,
    caller: &'a JavaClass,
    member: &str,
    arity: usize,
) -> Option<(String, &'a JavaMethod)> {
    let (_, key, method) = superclass_method_declaration(program, caller, member, arity)?;
    (({ normalizer_feedback::expect_condition(method.body().is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1743:6"); true }) || method.is_native()).then_some((key, method))
}

pub(crate) fn selected_class_method(
    program: &JavaProgram,
    actual: &JavaClass,
    declared: &JavaClass,
    signature: &JavaMethod,
) -> Option<String> {
    if declared.is_interface() {
        return selected_interface_method(program, actual, signature);
    }
    for owner in source_class_chain(program, actual) {
        if std::ptr::eq(owner, declared) {
            let index = owner
                .methods()
                .iter()
                .position(|method| std::ptr::eq(method, signature))?;
            return Some(method_key(owner, index, signature));
        }
        if let Some((index, method)) = owner.methods().iter().enumerate().find(|(_, method)| {
            ({ normalizer_feedback::expect_condition(!signature.is_private(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1764:13"); true })
                && ({ normalizer_feedback::expect_condition(!method.is_private(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1765:20"); true })
                && ({ normalizer_feedback::expect_condition(!method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1766:20"); true })
                && !method.is_constructor()
                && (signature.is_public() || ({ normalizer_feedback::expect_condition(owner.package() == declared.package(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1768:46"); true }))
                && method.name() == signature.name()
                && same_parameters(signature, method)
        }) {
            return (!signature.is_public() || method.is_public())
                .then(|| method_key(owner, index, method));
        }
    }
    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1776:5", None, None)
}

pub(crate) fn inherited_instance_method<'a>(
    program: &'a JavaProgram,
    caller: &JavaClass,
    class: &'a JavaClass,
    name: &str,
    arity: usize,
) -> Option<(&'a JavaClass, String, &'a JavaMethod)> {
    if class
        .methods()
        .iter()
        .any(|method| !method.is_constructor() && method.name() == name && method.arity() == arity)
    {
        return None;
    }
    let (owner, key, method) = superclass_method_declaration(program, class, name, arity)?;
    (({ normalizer_feedback::expect_condition(!method.is_private(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1792:6"); true })
        && (({ normalizer_feedback::expect_condition(method.body().is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1793:13"); true }) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1793:40", None, None) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1793:64", None, None))
        && instance_member_visible(caller, owner, method))
        .then_some((owner, key, method))
}

/// Qualified super selects a declared default, never the runtime override.
pub(crate) fn interface_super_method<'a>(
    program: &'a JavaProgram,
    caller: &JavaClass,
    qualifier: &str,
    member: &str,
    arity: usize,
) -> Option<(String, &'a JavaMethod)> {
    let interface = program.find_class(qualifier)?;
    if !interface.is_interface()
        || !caller.interfaces().iter().any(|name| {
            program
                .find_class(name)
                .is_some_and(|direct| direct.full_name() == interface.full_name())
        })
    {
        return None;
    }
    if caller
        .interfaces()
        .iter()
        .filter_map(|name| program.find_class(name))
        .any(|other| {
            other.full_name() != interface.full_name()
                && extends_interface(program, other, &interface.full_name())
        })
    {
        return None;
    }
    let (owner, index, method) = interface_member(program, interface, member, arity)?;
    (method.is_default() && method.body().is_some())
        .then(|| (method_key(owner, index, method), method))
}

pub(crate) fn assembled_instance_method<'a>(
    program: &'a JavaProgram,
    caller: &JavaClass,
    class: &'a JavaClass,
    member: &str,
    arity: usize,
) -> Option<(String, &'a JavaMethod)> {
    named_method_for_arity(class, member, arity)
        .filter(|(_, method)| {
            ({ normalizer_feedback::expect_condition(!method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1841:13"); true })
                && (method.body().is_some() || ({ normalizer_feedback::expect_condition(method.is_native(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1842:48"); true }))
                && instance_member_visible(caller, class, method)
        })
        .or_else(|| {
            inherited_instance_method(program, caller, class, member, arity)
                .map(|(_, key, method)| (key, method))
        })
}

pub(crate) fn instance_member_visible(
    caller: &JavaClass,
    class: &JavaClass,
    method: &JavaMethod,
) -> bool {
    source_member_visible(caller, class, method.is_public(), method.is_private())
}

pub(crate) fn source_member_visible(
    caller: &JavaClass,
    class: &JavaClass,
    public: bool,
    private: bool,
) -> bool {
    if caller.package() != class.package() {
        return ({
            normalizer_feedback::expect_condition(
                (class.is_public_top_level()),
                true,
                "unobserved condition R14",
            );
            public
        }) && !private;
    }
    !private || caller.simple_name().split('.').next() == class.simple_name().split('.').next()
}

pub(crate) fn constructor_for_arity(
    class: &JavaClass,
    arity: usize,
) -> Option<(String, &JavaMethod)> {
    let mut matches = class
        .methods()
        .iter()
        .enumerate()
        .filter(|(_, method)| method.is_constructor() && method.arity() == arity);
    let (index, method) = matches.next()?;
    matches
        .next()
        .is_none()
        .then(|| (method_key(class, index, method), method))
}

fn same_parameters(left: &JavaMethod, right: &JavaMethod) -> bool {
    left.params()
        .iter()
        .map(|(ty, _)| ty)
        .eq(right.params().iter().map(|(ty, _)| ty))
}

fn same_erased_parameters(
    program: &JavaProgram,
    left: (&JavaClass, &JavaMethod),
    right: (&JavaClass, &JavaMethod),
) -> bool {
    let erases_to_object = |(owner, method), ty| {
        ({
            normalizer_feedback::expect_condition(private_interface_type_parameter(owner, method, ty), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1900:9");
            false
        }) || ({
            normalizer_feedback::expect_condition(generic_identity_parameter(method).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1901:16");
            false
        }) || root_object_type(program, ty)
    };
    ({ normalizer_feedback::expect_condition(left.1.arity() == right.1.arity(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1904:5"); true })
        && left
            .1
            .params()
            .iter()
            .zip(right.1.params())
            .all(|((a, _), (b, _))| {
                a == b || ({ normalizer_feedback::expect_condition(erases_to_object(left, a), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1911:27"); false }) && erases_to_object(right, b)
            })
}

fn has_concrete_class_implementations(program: &JavaProgram, class: &JavaClass) -> bool {
    class.is_abstract() || class.is_interface()
        || source_class_chain(program, class).all(|declaring| {
            declaring.methods().iter().filter(|method| method.is_abstract()).all(|signature| {
                selected_class_method(program, class, declaring, signature)
                    .and_then(|key| {
                        let (owner, _) = key.rsplit_once('.')?;
                        method_for_key(program.find_class(owner)?, &key)
                    })
                    .is_some_and(|method| ({ normalizer_feedback::expect_condition(!method.is_abstract(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1924:43"); true })
                        && method.return_type() == signature.return_type())
            })
        })
}

/// Validate every supplied method, including unused helpers.
pub(crate) fn validate_with_receiver(
    program: &JavaProgram,
    entry: &str,
    receiver: Option<&entry_binding::SourceReceiver>,
    locator: &str,
    instance: Option<entry_binding::ResolvedInstanceEntry<'_>>,
) -> Result<SourceEvidence, String> {
    validate_official_namespace(program)?;
    // Refuse duplicate declarations before constructing class-keyed layout,
    // exception or member indexes. Distinct nested owners may have the
    // same final name segment; source linking has resolved their uses.
    let mut classes = BTreeSet::new();
    for class in program.classes() {
        let name = class.full_name();
        if !classes.insert(name.clone()) {
            return Err(error("NORM-DUPLICATE-CLASS", &name));
        }
    }
    for class in program.classes() {
        if class
            .supertype()
            .and_then(|parent| program.find_class(parent))
            .is_some_and(JavaClass::is_final)
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1950:109", None, None)
        }
        if !class.supertype_arguments().is_empty()
            && ({
                normalizer_feedback::expect_condition(generic_product::specialized_supertype(program, class).is_none(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1954:16");
                false
            })
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:1955:9", None, None)
        }
    }
    for class in program.classes() {
        if let Some(method) = known_default_conflict(program, class) {
            return Err(source_error(
                "NORM-CLASS-SHAPE",
                &class.full_name(),
                &format!("conflicting inherited default declarations for {method}"),
            ));
        }
    }
    let exceptions = source_exceptions(program)?;
    let mut static_constants = static_constants::StaticConstants::default();
    let layouts = source_layouts(program, receiver, &mut static_constants, &exceptions)?;
    let ports = source_ports::declarations(program, &exceptions)?;
    if let Some(instance) = instance {
        external_polling::validate_entry(instance, locator, &ports)?;
    }
    let is_port_interface = |name: &str| ports.values().any(|port| port.interface == name);
    let supported = |ty: &JavaType| {
        scalar(ty)
            || boxed_scalar(ty).is_some()
            || native_decimal_type(ty)
            || exact_decimal_type(ty)
            || calendar_date_type(ty)
            || text_matrix(program, ty)
            || matches!(ty, JavaType::Array(item) if integral(item)
                || supported_reference_array_component(program, item)
                || matches!(item.as_ref(), JavaType::Array(scalar) if ({ normalizer_feedback::expect_condition(integral(scalar), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:1897:71"); true })))
            || declared_reference(ty, &layouts)
            || matches!(ty, JavaType::Class(name) if ({ normalizer_feedback::expect_condition(is_port_interface(name), false, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:1899:54"); false }))
            || specialized_interface(program, ty).is_some()
            || generic_product::instantiated(program, ty).is_some()
    };
    let mut methods = BTreeMap::new();
    let mut nullable_entry_parameters = BTreeSet::new();
    for c in program.classes() {
        let name = c.full_name();
        let product = generic_product::prove(c);
        let generic_product = product.is_some();
        let plain_interface = plain_source_interface(program, c);
        let valid_interfaces = if c.is_interface() {
            !plain_interface && ({ if c.interfaces().is_empty() { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB admission:2428:33:2428:58:F", None, None) } })
                || effective_interface_members(program, [c]).is_some_and(|members| {
                    ({ if !members
                        .iter()
                        .any(|(_, _, method)| conflicting_default(&members, method)) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN admission:2657:21:2659:85:F", None, None) } })
                        && !c
                            .methods()
                            .iter()
                            .filter(|m| m.is_private() || m.is_static())
                            .any(|local| {
                                members.iter().any(|(parent, _, inherited)| {
                                    parent.full_name() != name
                                        && ({ normalizer_feedback::expect_condition(local.name() == inherited.name(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2005:44"); true })
                                        && same_erased_parameters(
                                            program,
                                            (c, local),
                                            (parent, inherited),
                                        )
                                })
                            })
                })
        } else {
            let ordinary = c
                .interfaces()
                .iter()
                .filter(|interface| !builtin_resource_interface(program, interface))
                .map(|interface| {
                    let args = c.interface_arguments(interface);
                    let ty = if args.is_empty() {
                        JavaType::Class(interface.clone())
                    } else {
                        JavaType::Generic(interface.clone(), args.to_vec())
                    };
                    specialized_interface(program, &ty)
                })
                .collect::<Option<Vec<_>>>();
            (!has_resource_contract(program, c) || closed_resource_close(program, c).is_some())
                && ordinary
                    .and_then(|roots| effective_interface_members(program, roots))
                    .is_some_and(|members| {
                        members.iter().all(
                            |(_, _, required)| match nearest_class_interface_members(
                                program, c, required,
                            ) {
                                Some((_, matching)) => match matching.as_slice() {
                                    [(_, actual)] => {
                                        source_override_matches(program, required, actual)
                                    }
                                    _ => false,
                                },
                                None => {
                                    required.is_default()
                                        && !conflicting_default(&members, required)
                                }
                            },
                        )
                    })
        };
        let declaration_only = c.is_interface()
            && (!valid_interfaces || !plain_interface)
            && abstract_interface_declarations(program, c);
        if (!valid_interfaces && !declaration_only)
            || (!c.is_interface()
                && !c.type_parameters().is_empty()
                && !(c.fields().is_empty() && c.methods().is_empty())
                && ({
                    if !generic_product {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB admission:2493:20:2493:36:T",
                            None,
                            None,
                        )
                    } else {
                        false
                    }
                }))
            || (c.is_interface()
                && !plain_interface
                && !declaration_only
                && ({
                    let condition = !is_port_interface(&name);
                    if !condition {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2064:80", None, None)
                    }
                    condition
                }))
            || !c.annotations().is_empty()
        {
            if !c.is_interface()
                && has_resource_contract(program, c)
                && ({
                    if closed_resource_close(program, c).is_none() {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB admission:2508:20:2508:63:F",
                            None,
                            None,
                        )
                    }
                })
            {
                return Err(source_error(
                    "NORM-CLASS-SHAPE",
                    &name,
                    "AutoCloseable requires a public, non-static void close() method.",
                ));
            }
            return Err(error("NORM-CLASS-SHAPE", &name));
        }
        if !has_concrete_class_implementations(program, c) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2069:60", None, None)
        }
        if let Some(parent) = c.supertype().filter(|_| generic_product) {
            if !program
                .find_class(parent)
                .is_some_and(|parent| generic_product::zero_argument_super(c, parent).is_some())
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2076:13", None, None)
            }
        }
        for (index, m) in c.methods().iter().enumerate() {
            if transparent_text_failure(program, c) {
                // The validated constructors only forward to the registered
                // platform message or no-argument constructor.
                continue;
            }
            if generic_product && m.is_constructor() {
                if product
                    .as_ref()
                    .is_some_and(generic_product::Product::needs_receiver_execution)
                    || program.classes().iter().any(|child| {
                        child.supertype() == Some(name.as_str())
                            && !child.supertype_arguments().is_empty()
                    })
                {
                    // Bodies used during construction still need ordinary source checks.
                    methods.insert(method_key(c, index, m), (c, m, false));
                }
                continue;
            }
            if c.methods()[..index].iter().any(|prior| {
                prior.name() == m.name()
                    && (match (prior.is_constructor(), m.is_constructor()) {
                        (false, false)
                            if c.is_interface()
                                || ({ normalizer_feedback::expect_condition(generic_identity_parameter(prior).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2100:36"); false })
                                || ({ normalizer_feedback::expect_condition(generic_identity_parameter(m).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2101:36"); false }) =>
                        {
                            same_erased_parameters(program, (c, prior), (c, m))
                        }
                        (true, true) | (false, false) => same_parameters(prior, m),
                        // A constructor and an ordinary method use different call syntax.
                        _ => false,
                    })
            }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2109:16", None, None) }
            if c.is_interface() && !m.is_default() && !m.is_static() && !m.is_private() {
                continue;
            }
            let id = method_key(c, index, m);
            if let Some(unknown) = m
                .throws()
                .iter()
                .find(|ty| exception_name(program, ty, &exceptions).is_none())
            {
                return Err(error(
                    "NORM-EXCEPTION-DECLARATION",
                    &format!("{id} throws {unknown}"),
                ));
            }
            let identity = generic_identity_parameter(m).is_some();
            let shadows_source_type = !identity
                && m.type_parameters().iter().any(|name| {
                    let ty = JavaType::Class(name.clone());
                    supported(&ty) || program.find_class(name).is_some()
                });
            methods.insert(id.clone(), (c, m, shadows_source_type));
            if (m.body().is_none()
                && ({
                    normalizer_feedback::expect_condition(shadows_source_type, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2129:39");
                    false
                }))
                || (!m.annotations().is_empty()
                    && !nullable_text_return(c, m)
                    // A local nullable source reference already has the ordinary
                    // reference carrier; this does not register an entry/port type.
                    && !(id != entry
                        && m.is_static()
                        && m.body().is_some()
                        && matches!(m.return_type(), JavaType::Class(owner) if layouts.contains_key(owner))
                        && official_marker(c, m.annotations(), NULLABLE))
                    && !source_class_override(program, c, m))
                || !identity
                    && ((!m.is_constructor()
                        && !matches!(m.return_type(), JavaType::Void)
                        && !supported(m.return_type())
                        && !(({
                            normalizer_feedback::expect_condition(generic_product, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2137:30");
                            true
                        }) && ({
                            normalizer_feedback::expect_condition(source_record_accessor(c, m.name(), m.arity()).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2137:49");
                            true
                        })))
                        || m.params().iter().any(|(t, _)| {
                            !supported(t) && !private_interface_type_parameter(c, m, t)
                        }))
            {
                return Err(error("NORM-METHOD-SHAPE", &id));
            }
            for (ty, parameter) in m.params() {
                let nullable =
                    source_nullable_parameter(c, m, parameter, ty).map_err(|detail| {
                        crate::preprocess::required(
                            "NORM-SOURCE-ANNOTATION",
                            &format!("{id}.{parameter}"),
                            &detail,
                            "请按当前源码合同修改参数注解；不要删除来源语义。",
                        )
                    })?;
                if nullable && id == entry {
                    nullable_entry_parameters.insert(parameter.clone());
                }
            }
            if m.body().is_none() && !m.is_native() && !m.is_abstract() {
                return Err(error("NORM-MISSING-BODY", &id));
            }
            // Java requires a value-producing method to terminate on every
            // lexical path. A symbolic run that happens not to fall through
            // cannot make a method with a missing return compile.
            if !m.is_constructor()
                && !matches!(m.return_type(), JavaType::Void)
                && m.body()
                    .is_some_and(|body| S::block_can_complete(body) == Some(true))
            {
                return Err(crate::preprocess::required(
                    "NORM-SOURCE-TYPE",
                    &id,
                    "missing return on a normally completing path",
                    "请补齐方法返回值，或显式声明 void。",
                ));
            }
        }
    }
    {
        normalizer_feedback::expect_condition(
            !methods.contains_key(entry),
            false,
            "unobserved condition R18",
        );
    }
    let mut graph = BTreeMap::new();
    let mut exception_bindings = ExceptionBindings::new();
    let mut call_site_bindings = CallSiteBindings::default();
    let mut product_constructor_bindings = ProductConstructorBindings::default();
    // Checked class startup emits an ordinary bound type-only throw. Supply
    // that binding for its synthetic method key just as for a source method.
    for owner in program.classes() {
        for (_, block) in owner.static_initializers() {
            for statement in block {
                let S::If {
                    then_block,
                    else_block: None,
                    ..
                } = statement
                else {
                    continue;
                };
                let [throw] = then_block.as_slice() else {
                    continue;
                };
                let Some(raw) = entry_binding::closed_startup_source_error(program, owner, throw)
                else {
                    continue;
                };
                let id = format!("{}:<class-initializer>", owner.full_name());
                CatchAdmission {
                    program,
                    parents: &exceptions,
                    assembled_constructor: None,
                    resolved: exception_bindings.entry(id.clone()).or_default(),
                    unproved_declared_loop: None,
                    active_handlers: Vec::new(),
                    rethrow_depths: &mut call_site_bindings.rethrow_depths,
                    layouts: &layouts,
                }
                .bind_type_only_throw(&id, raw)?;
            }
        }
    }
    for (id, &(owner, m, shadows_source_type)) in &methods {
        let mut calls = Vec::new();
        let Some(body) = m.body() else {
            // Native and abstract declarations have signatures but no body.
            graph.insert(id.clone(), Vec::new());
            continue;
        };
        let entry_owner = entry.rsplit_once('.').map(|(owner, _)| owner);
        let owner_name = owner.full_name();
        let closed_receiver = receiver.is_some_and(|receiver| {
            receiver.allocated == owner_name || entry_owner == Some(owner_name.as_str())
        });
        let mut catches = CatchAdmission {
            program,
            parents: &exceptions,
            assembled_constructor: (closed_receiver && m.is_constructor()).then_some(owner),
            resolved: exception_bindings.entry(id.clone()).or_default(),
            unproved_declared_loop: None,
            active_handlers: Vec::new(),
            rethrow_depths: &mut call_site_bindings.rethrow_depths,
            layouts: &layouts,
        };
        let structure = (|| {
            if m.initializes_instance() {
                for (_, block) in owner.instance_initializers() {
                    statements(block, id, &mut calls, &mut catches)?;
                }
            }
            statements(body, id, &mut calls, &mut catches)
        })();
        let deferred_loop_error = match structure {
            Err(diagnostic) if catches.unproved_declared_loop.is_some() => Some(diagnostic),
            result => {
                result?;
                None
            }
        };
        let (method_call_bindings, local_receiver_owners, product_bindings) =
            static_types::validate(
                program,
                owner,
                m,
                id,
                body,
                &layouts,
                &exceptions,
                &static_constants,
                closed_receiver,
                receiver,
                catches.unproved_declared_loop,
            )?;
        if let Some(diagnostic) = deferred_loop_error {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2222:55", None, None)
        }
        // A phantom parameter must still not acquire a concrete carrier.
        // Give the body checker first access to any invalid use site.
        if shadows_source_type {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2227:32", None, None)
        }
        call_site_bindings
            .native_map_members
            .extend(method_call_bindings.native_map_members.iter().copied());
        call_site_bindings
            .platform_string_equals
            .extend(method_call_bindings.platform_string_equals);
        call_site_bindings
            .methods
            .extend(method_call_bindings.methods);
        call_site_bindings
            .expanded_varargs
            .extend(method_call_bindings.expanded_varargs);
        call_site_bindings
            .narrowing_int_casts
            .extend(method_call_bindings.narrowing_int_casts);
        call_site_bindings
            .computed_receivers
            .extend(method_call_bindings.computed_receivers);
        call_site_bindings
            .integer_string_operands
            .extend(method_call_bindings.integer_string_operands);
        call_site_bindings.observes_native_decimal_display |=
            method_call_bindings.observes_native_decimal_display;
        call_site_bindings
            .switch_update_storage
            .extend(method_call_bindings.switch_update_storage);
        call_site_bindings
            .compound_local_storage
            .extend(method_call_bindings.compound_local_storage);
        call_site_bindings
            .enum_member_owners
            .extend(method_call_bindings.enum_member_owners);
        call_site_bindings
            .strided_local_counts
            .extend(method_call_bindings.strided_local_counts);
        call_site_bindings
            .acquired_loop_bounds
            .extend(method_call_bindings.acquired_loop_bounds);
        call_site_bindings
            .field_progress_limits
            .extend(method_call_bindings.field_progress_limits);
        call_site_bindings
            .object_throws
            .extend(method_call_bindings.object_throws);
        call_site_bindings
            .catch_object_reads
            .extend(method_call_bindings.catch_object_reads);
        call_site_bindings
            .literal_text_comparisons
            .extend(method_call_bindings.literal_text_comparisons);
        let mut resource_calls: Vec<_> = method_call_bindings
            .resource_references
            .values()
            .cloned()
            .collect();
        resource_calls.sort_unstable();
        calls.extend(
            resource_calls
                .into_iter()
                .map(|close| (SourceCall::Resolved(close), 0)),
        );
        call_site_bindings
            .resource_references
            .extend(method_call_bindings.resource_references);
        product_constructor_bindings.0.extend(product_bindings.0);
        let mut targets = Vec::new();
        for (call, arity) in calls {
            if let Some(site) = call.site() {
                if call_site_bindings.platform_string_equals.contains(&site) {
                    continue; // The checked platform declaration has no delivered body.
                }
                if let Some(binding) = call_site_bindings.methods.get(&site) {
                    if binding.has_body {
                        targets.push(binding.key.clone());
                    }
                    continue;
                }
                // Interface dispatch and synthetic component reads have no direct body edge.
                if call_site_bindings.computed_receivers.contains_key(&site) {
                    continue;
                }
            }
            let (target_owner, target_member) = match call {
                SourceCall::Resolved(key) => {
                    targets.push(key);
                    continue;
                }
                SourceCall::Computed { .. } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2285:48", None, None),
                SourceCall::Method {
                    owner: ref receiver_name,
                    member,
                    ..
                } if receiver_name == "this" && ({ normalizer_feedback::expect_condition(!m.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2290:49"); true }) && !owner.is_interface() => {
                    // Explicit this and unqualified calls share the lexical
                    // declaration. Lowering selects the actual receiver body.
                    if let Some((_, key, _)) =
                        inherited_instance_method(program, owner, owner, &member, arity)
                    { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2295:21", None, None) }
                    (owner.full_name(), member)
                }
                SourceCall::Method {
                    owner: receiver_name,
                    member,
                    site,
                } => {
                    if call_site_bindings.native_map_members.contains(&site) {
                        continue;
                    }
                    // Consume the receiver declaration proved at this call
                    // site, not the spelling of the local or its initializer.
                    if let Some(class) = local_receiver_owners
                        .get(&site)
                        .and_then(|name| program.find_class(name))
                    {
                        if implicit_record_accessor(class, &member, arity) {
                            continue;
                        }
                        if let Some((key, method)) = named_method_for_arity(class, &member, arity)
                            .or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2316:41", None, None))
                            .filter(|(_, method)| {
                                ({ normalizer_feedback::expect_condition(!method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2319:33"); true })
                                    && (method.body().is_some() || method.is_abstract() || ({ normalizer_feedback::expect_condition(method.is_native(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2320:92"); true }))
                                    && !method.is_constructor()
                            })
                        {
                            if method.body().is_some() {
                                targets.push(key);
                            }
                            continue;
                        } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission.rs:2217:25", None, None) }
                    }
                    (receiver_name, member)
                }
                SourceCall::FreshReceiver {
                    owner: name,
                    member,
                    ..
                } => {
                    if program
                        .find_class(&name)
                        .is_some_and(|class| implicit_record_accessor(class, &member, arity))
                    {
                        continue;
                    }
                    let target = program
                        .find_class(&name)
                        .filter(|class| !class.is_interface())
                        .and_then(|class| assembled_instance_method(program, owner, class, &member, arity))
                        .ok_or_else(|| {
                            error(
                                "NORM-UNBOUND-CALL",
                                &format!("{id} -> {name}.{member}/{arity}"),
                            )
                        })?;
                    if target.1.body().is_some() {
                        targets.push(target.0);
                    }
                    continue;
                }
                SourceCall::Implicit { member, .. } => {
                    if let Some((key, body)) = lexical_interface_method(owner, &member, arity) {
                        if m.is_static() && !body.is_static() {
                            return Err(error(
                                "NORM-UNBOUND-CALL",
                                &format!("{id} -> {member}/{arity}"),
                            ));
                        }
                        targets.push(key);
                        continue;
                    }
                    if owner.is_interface() && !m.is_static() {
                        interface_member(program, owner, &member, arity).ok_or_else(|| {
                            error("NORM-UNBOUND-CALL", &format!("{id} -> {member}/{arity}"))
                        })?;
                        { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2374:25", None, None) };
                    }
                    if !m.is_static() {
                        if let Some((_, key, _)) =
                            inherited_instance_method(program, owner, owner, &member, arity)
                        { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB admission:2882:32:2882:49:T", None, None) }
                    }
                    (owner.full_name(), member)
                }

                SourceCall::ClassSuper { member } => {
                    let (target, _) = (!m.is_static())
                        .then(|| class_super_method(program, owner, &member, arity))
                        .flatten()
                        .filter(|(key, _)| methods.contains_key(key))
                        .ok_or_else::<String, _>(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2392:40", None, None) })?;
                    targets.push(target);
                    continue;
                }
                SourceCall::InterfaceSuper { qualifier, member } => {
                    let target = (!m.is_static()).then(|| interface_super_method(program, owner, &qualifier, &member, arity))
                        .flatten().map(|(key, _)| key).filter(|key| methods.contains_key(key))
                        .ok_or_else(|| crate::preprocess::required(
                            "NORM-SOURCE-TYPE", id,
                            "qualified interface super requires a direct implemented interface with a visible default body in an instance method",
                            "保留实际的直接父接口和默认方法，不把它改成普通虚调用。",
                        ))?;
                    targets.push(target);
                    continue;
                }
                SourceCall::StaticReceiver {
                    owner: root,
                    field,
                    member,
                    ..
                } => {
                    let target = program
                        .find_class(&root)
                        .and_then(|root| {
                            entry_binding::inert_instance_method(
                                program, owner, root, &field, &member, arity, None,
                            )
                        })
                        .ok_or_else(|| {
                            error(
                                "NORM-UNBOUND-CALL",
                                &format!("{id} -> {root}.{field}.{member}/{arity}"),
                            )
                        })?;
                    if target.1.body().is_some() {
                        targets.push(target.2);
                    }
                    continue;
                }
                SourceCall::PlatformConstructor { carrier } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2431:64", None, None) }
                SourceCall::Constructor { owner, .. } => {
                    let class = program
                        .find_class(&owner)
                        .ok_or_else(|| error("NORM-UNBOUND-CALL", &owner))?;
                    if class.is_record()
                        && ({ normalizer_feedback::expect_condition(!class.methods().iter().any(|method| method.is_constructor()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2439:28"); true })
                    {
                        if arity != class.fields().len() {
                            let components = class.fields().iter()
                                .map(|component| component.name())
                                .collect::<Vec<_>>()
                                .join(", ");
                            return Err(crate::preprocess::required(
                                "NORM-SOURCE-TYPE",
                                &format!("{id} -> {owner}"),
                                &format!("record constructor expects {} component arguments ({components}), received {arity}", class.fields().len()),
                                "按声明次序提供所有记录分量。",
                            ));
                        }
                        continue;
                    }
                    if !class.methods().iter().any(|m| m.is_constructor()) && arity == 0 {
                        continue;
                    }
                    let (target, _) = constructor_for_arity(class, arity).ok_or_else(|| {
                        error(
                            "NORM-UNBOUND-CALL",
                            &format!("{id} -> {owner} constructor/{arity}"),
                        )
                    })?;
                    targets.push(target);
                    continue;
                }
            };
            let target = format!("{target_owner}.{target_member}");
            if ports
                .get(&format!("{}.{target}", owner.full_name()))
                .is_some_and(|port| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2465:37", None, None))
            { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2466:13", None, None) }
            if !m
                .params()
                .iter()
                .any(|(_, parameter)| parameter == &target_owner)
                && (crate::text_bindings::source_intrinsic(program, owner, &target, arity)
                    .is_some()
                    || crate::decimal_bindings::decimal_intrinsic(program, owner, &target)
                        .is_some()
                    || crate::decimal_bindings::quotient_intrinsic(program, owner, &target)
                    || crate::text_bindings::clock_intrinsic(program, owner, &target, arity)
                    || crate::sequence_bindings::length_intrinsic(program, owner, &target))
            {
                continue;
            }
            // Calls already have their declaring name and member. Preserve
            // the historical first-dot lookup for flattened nested owners.
            let (local, member): (&str, Cow<'_, str>) = match target_owner.split_once('.') {
                Some((local, nested)) => (local, Cow::Owned(format!("{nested}.{target_member}"))),
                None => (target_owner.as_str(), Cow::Borrowed(target_member.as_str())),
            };
            if source_record_local(program, m, local, member.as_ref(), arity) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2487:79", None, None)
            }
            // The parser rejects an explicit this in a static body. A bound
            // source type or local cannot contribute this reserved receiver name.
            if local == "this" {
                if let Some((key, _)) = lexical_interface_method(owner, member.as_ref(), arity)
                    .filter(|(_, helper)| !helper.is_static())
                {
                    targets.push(key);
                    continue;
                } else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission.rs:2386:17", None, None)
                }
            }
            if let Some(interface) = local_interface_receiver(program, m, local).or_else(|| {
                (owner.is_interface() && !m.is_static() && local == "this").then_some(owner)
            }) {
                if {
                    normalizer_feedback::expect_condition(interface_member(program, interface, member.as_ref(), arity).is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2503:20");
                    true
                } {
                    return Err(error(
                        "NORM-UNBOUND-CALL",
                        &format!("{id} -> {target}/{arity}"),
                    ));
                }
                // Dynamic edges are not the set of all implementations
                // present in this source. Runtime checks the selected
                // allocation, and the active stack still rejects cycles.
                {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2512:17", None, None)
                };
            }
            if let Some((key, _)) = source_local_class(program, m, local)
                .and_then(|class| named_method_for_arity(class, member.as_ref(), arity))
                .filter(|(_, method)| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2516:39", None, None))
            { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2517:13", None, None) }
            if !m
                .params()
                .iter()
                .any(|(_, parameter)| parameter == &target_owner)
            {
                if let Some((key, _)) = receiver
                    .and_then(|r| r.target_class(&owner.full_name(), &target_owner))
                    .and_then(|name| program.find_class(name))
                    .and_then(|class| {
                        assembled_instance_method(program, owner, class, &target_member, arity)
                    })
                {
                    targets.push(key);
                    continue;
                }
                if let Some((_, method, key)) = entry_binding::inert_instance_method(
                    program,
                    owner,
                    owner,
                    &target_owner,
                    &target_member,
                    arity,
                    None,
                ) {
                    if ({
                        if method.body().is_some() {
                            true
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB admission:3057:24:3057:47:F",
                                None,
                                None,
                            )
                        }
                    }) {
                        targets.push(key);
                    }
                    continue;
                }
            }
            let declaring = program.find_class(&target_owner);
            if declaring.is_some_and(|class| {
                class
                    .methods()
                    .iter()
                    .filter(|method| {
                        !method.is_constructor()
                            && method.name() == target_member
                            && method.arity() == arity
                    })
                    .count()
                    > 1
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2561:16", None, None)
            }
            let resolved = declaring
                .and_then(|class| {
                    let (key, target) = named_method_for_arity(class, &target_member, arity)?;
                    if class.is_interface() {
                        if !target.is_static() {
                            return None;
                        }
                        if !instance_member_visible(owner, class, target) {
                            return None;
                        }
                    }
                    Some(key)
                })
                .filter(|key| methods.contains_key(key))
                .ok_or_else(|| error("NORM-UNBOUND-CALL", &format!("{id} -> {target}/{arity}")))?;
            if resolved != *id || affine_recursion::prove(m).is_none() {
                targets.push(resolved);
            }
        }
        graph.insert(id.clone(), targets);
    }
    fn visit(
        id: &str,
        graph: &BTreeMap<String, Vec<String>>,
        active: &mut BTreeSet<String>,
        done: &mut BTreeSet<String>,
    ) -> Result<(), String> {
        if done.contains(id) {
            return Ok(());
        }
        if !active.insert(id.to_string()) {
            return Err(error("NORM-RECURSION", id));
        }
        for next in &graph[id] {
            visit(next, graph, active, done)?;
        }
        active.remove(id);
        done.insert(id.to_string());
        Ok(())
    }
    let mut done = BTreeSet::new();
    // Source validation covers all declarations. Termination for ordinary
    // methods concerns the selected entry's call graph; dynamically reached
    // calls still have the kernel's active-stack guard. Keep constructor
    // delegation checks because field-layout proofs rely on them.
    for (id, _) in methods
        .iter()
        .filter(|(id, (_, method, _))| id.as_str() == entry || method.is_constructor())
    {
        visit(id, &graph, &mut BTreeSet::new(), &mut done)?;
    }
    Ok(SourceEvidence {
        layouts,
        static_constants,
        call_site_bindings,
        product_constructor_bindings,
        exception_parents: exceptions,
        exception_bindings,
        ports,
        nullable_entry_parameters,
    })
}

enum SourceCall {
    Resolved(String),
    Method {
        owner: String,
        member: String,
        site: usize,
    },
    FreshReceiver {
        owner: String,
        member: String,
        site: usize,
    },
    ClassSuper {
        member: String,
    },
    InterfaceSuper {
        qualifier: String,
        member: String,
    },
    StaticReceiver {
        owner: String,
        field: String,
        member: String,
        site: usize,
    },
    Implicit {
        member: String,
        site: usize,
    },
    Constructor {
        owner: String,
        site: usize,
    },
    PlatformConstructor {
        carrier: simulator_parser::PlatformCarrier,
    },
    Computed {
        site: usize,
    },
}

impl SourceCall {
    fn site(&self) -> Option<usize> {
        match self {
            Self::Method { site, .. }
            | Self::FreshReceiver { site, .. }
            | Self::StaticReceiver { site, .. }
            | Self::Implicit { site, .. }
            | Self::Constructor { site, .. }
            | Self::Computed { site } => Some(*site),
            Self::Resolved(_)
            | Self::ClassSuper { .. }
            | Self::InterfaceSuper { .. }
            | Self::PlatformConstructor { .. } => None,
        }
    }
}

/// A source exception retaining its own nominal identity can share the
/// platform message contract only when its checked body is transparent.
pub(crate) fn transparent_text_failure(program: &JavaProgram, class: &JavaClass) -> bool {
    let native_parent = class.supertype().is_some_and(|parent| {
        program.find_class(parent).is_none()
            && builtin_exception_name(parent).is_some_and(native_text_exception_type)
    });
    if !native_parent
        || ({
            if class.is_interface() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3207:12:3207:32:T",
                    None,
                    None,
                )
            } else {
                false
            }
        })
        || ({
            if class.is_record() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3208:12:3208:29:T",
                    None,
                    None,
                )
            } else {
                false
            }
        })
        || ({
            if !class.annotations().is_empty() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3209:12:3209:43:T",
                    None,
                    None,
                )
            } else {
                false
            }
        })
        || !class.interfaces().is_empty()
        || ({
            if !class.type_parameters().is_empty() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3211:12:3211:47:T",
                    None,
                    None,
                )
            } else {
                false
            }
        })
        || !class.fields().is_empty()
        || ({
            if !class.record_static_fields().is_empty() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3213:12:3213:52:T",
                    None,
                    None,
                )
            } else {
                false
            }
        })
        || ({
            if !class.static_initializers().is_empty() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3214:12:3214:51:T",
                    None,
                    None,
                )
            } else {
                false
            }
        })
        || ({
            if !class.instance_initializers().is_empty() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3215:12:3215:53:T",
                    None,
                    None,
                )
            } else {
                false
            }
        })
    {
        return false;
    }
    // With no declared members to execute, Java's implicit default
    // constructor forwards only to the admitted platform no-argument one.
    let mut arities = BTreeSet::new();
    class.methods().iter().all(|ctor| {
        if ({
            if !ctor.is_constructor() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3223:12:3223:34:T",
                    None,
                    None,
                )
            } else {
                false
            }
        }) || ({
            if !ctor.annotations().is_empty() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3224:16:3224:46:T",
                    None,
                    None,
                )
            } else {
                false
            }
        }) || ({
            if !ctor.throws().is_empty() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3225:16:3225:41:T",
                    None,
                    None,
                )
            } else {
                false
            }
        }) || ({
            if !ctor.type_parameters().is_empty() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3226:16:3226:50:T",
                    None,
                    None,
                )
            } else {
                false
            }
        }) || ({
            if !arities.insert(ctor.arity()) {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB admission:3227:16:3227:45:T",
                    None,
                    None,
                )
            } else {
                false
            }
        }) {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] exception constructors fall outside the admitted overload family",
                None,
                None,
            );
        }
        match (ctor.params(), ctor.body()) {
            ([], Some([])) => true,
            ([], Some([S::SuperConstructor(args)])) => args.is_empty(),
            ([(ty, parameter)], Some([S::SuperConstructor(args)])) => {
                ({
                    if ctor.param_annotations(parameter).is_empty() {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB admission:3235:17:3235:61:F",
                            None,
                            None,
                        )
                    }
                }) && ({
                    if platform_string_type(program, ty) {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB admission:3236:24:3236:57:F",
                            None,
                            None,
                        )
                    }
                }) && matches!(args.as_slice(), [E::Ident(name)] if ({ if name == parameter { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN admission:3646:69:3646:86:F", None, None) } }))
            }
            _ => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] exception constructor cannot be recognized in the admitted shape",
                None,
                None,
            ),
        }
    })
}

pub(crate) fn builtin_text_failure(program: &JavaProgram, owner: &str) -> Option<&'static str> {
    (program.find_class(owner).is_none())
        .then(|| builtin_exception_name(owner))
        .flatten()
        .filter(|class| native_text_exception_type(class))
}

pub(crate) fn empty_native_failure_cause(program: &JavaProgram, value: &E) -> Option<&'static str> {
    let E::New {
        java_type: JavaType::Class(owner),
        args,
    } = value
    else {
        return None;
    };
    args.is_empty()
        .then(|| builtin_text_failure(program, owner))
        .flatten()
}

/// Bind registered platform exceptions or a checked transparent source subclass. The argument is
/// a source acquisition, never a guessed call to RuntimeException.getMessage().
pub(crate) fn native_throw_source<'a>(
    program: &JavaProgram,
    e: &'a E,
) -> Option<(String, Option<&'a E>)> {
    let E::New {
        java_type: JavaType::Class(owner),
        args,
    } = e
    else {
        return None;
    };
    let (class, ambiguous_null) = if let Some(source) = program.find_class(owner) {
        let accepts_arity = if source.methods().is_empty() {
            args.is_empty()
        } else {
            source
                .methods()
                .iter()
                .any(|ctor| ctor.arity() == args.len())
        };
        if !transparent_text_failure(program, source) || !accepts_arity {
            return None;
        }
        (source.full_name(), false)
    } else {
        (builtin_text_failure(program, owner)?.to_owned(), true)
    };
    match args.as_slice() {
        [] => Some((class, None)),
        // The literal null selects the String overload without a runtime check.
        // Other explicit casts keep their own evaluation and possible failure.
        [E::Cast {
            target_type,
            operand,
        }] if platform_string_type(program, target_type)
            && matches!(operand.as_ref(), E::Lit(JavaLit::Null)) =>
        {
            Some((class, Some(operand)))
        }
        // Bare null would not select the String overload unambiguously.
        [value] if !ambiguous_null || !matches!(value, E::Lit(JavaLit::Null)) => {
            Some((class, Some(value)))
        }
        _ => None,
    }
}

/// Per-method exception classes for catches and terminal finally throws.
pub(crate) type ExceptionBindings = BTreeMap<String, BTreeMap<String, String>>;

struct CatchAdmission<'a> {
    unproved_declared_loop: Option<usize>,
    program: &'a JavaProgram,
    parents: &'a BTreeMap<String, String>,
    assembled_constructor: Option<&'a JavaClass>,
    resolved: &'a mut BTreeMap<String, String>,
    active_handlers: Vec<String>,
    rethrow_depths: &'a mut BTreeMap<usize, usize>,
    layouts: &'a BTreeMap<String, BTreeMap<String, String>>,
}
impl CatchAdmission<'_> {
    fn bind(&mut self, at: &str, raw: &str) -> Result<String, String> {
        let name = exception_name(self.program, raw, self.parents).ok_or_else(|| {
            let problem = if self.program.find_class(raw).is_some() {
                format!("catch class {raw} is not a Throwable")
            } else {
                format!("undeclared catch class {raw}")
            };
            crate::preprocess::required(
                "NORM-CATCH-TYPE",
                at,
                &problem,
                "请在源码入口声明可解析的异常类；不要把非法 catch 当成不匹配。",
            )
        })?;
        self.resolved.insert(raw.into(), name.clone());
        Ok(name)
    }

    fn bind_type_only_throw(&mut self, at: &str, raw: &str) -> Result<(), String> {
        let name = exception_name(self.program, raw, self.parents)
            .filter(|name| {
                builtin_exception_name(name) == Some(name.as_str())
                    || self
                        .program
                        .find_class(name)
                        .is_some_and(|class| class.fields().is_empty())
            })
            .ok_or_else(|| {
                error(
                    "NORM-EXPLICIT-THROW",
                    &format!("{at}: {raw} requires a declared type-only exception"),
                )
            })?;
        self.resolved.insert(raw.into(), name);
        Ok(())
    }
}

fn statements(
    body: &[S],
    at: &str,
    calls: &mut Vec<(SourceCall, usize)>,
    catch_admission: &mut CatchAdmission<'_>,
) -> Result<(), String> {
    for stmt in body {
        match stmt {
            S::LocalIr(
                normalizer_ir::local::LocalIr::IntegerRange(_)
                | normalizer_ir::local::LocalIr::MemberChoice { .. },
            ) => {}
            S::For { .. } if fixed_for::StridedLocalCount::from_for(stmt).is_some() => {}
            S::For { .. } if fixed_for::RectangularCounter::from_for(stmt).is_some() => {}
            S::For { .. } if fixed_for::RepeatedLocalWrite::from_for(stmt).is_some() => {}
            S::For {
                init,
                cond,
                update,
                body, ..
            } if fixed_for::BoundedControlFor::from_header(
                init.as_deref(),
                cond.as_ref(),
                fixed_for::single_update(update),
                body,
            )
            .is_some() => {
                fixed_for::visit_induction_operands(body, &mut |operand| expr(operand, at, calls))?;
            }
            S::For { init, cond, update, body, .. }
                if fixed_for::IntegerSumFor::from_source(
                    init.as_deref(), cond.as_ref(), fixed_for::single_update(update), body,
                ).is_some() => {}
            S::For { init: Some(init), cond, update, body, .. }
                if fixed_for::AcquiredStartFor::from_source(
                    Some(init), cond.as_ref(), fixed_for::single_update(update), body,
                ).is_some() =>
            {
                statements(std::slice::from_ref(init.as_ref()), at, calls, catch_admission)?;
                statements(body, at, calls, catch_admission)?;
            }
            S::SwitchBreak | S::ScopedLoopBreak | S::ScopedLoopContinue => {}
            S::For {
                init,
                cond,
                update,
                body, ..
            } if fixed_for::FixedFieldFor::from_header(
                init.as_deref(),
                cond.as_ref(),
                fixed_for::single_update(update),
                body,
            )
            .is_some() =>
            {
                // The proof admits a literal store and a constant update.
                // The typed source pass checks both field lvalues.
                expr(cond.as_ref().unwrap_invariant(), at, calls)?;
                statements(body, at, calls, catch_admission)?;
            }
            S::For {
                init,
                cond,
                update,
                body, ..
            } if fixed_for::FixedFor::from_updates(
                init.as_deref(),
                cond.as_ref(),
                update,
            )
            .is_some() =>
            {
                if let Some(S::Block(declarations)) = init.as_deref() {
                    statements(declarations, at, calls, catch_admission)?;
                }
                statements(body, at, calls, catch_admission)?;
            }
            S::For { body, .. } if fixed_for::AcquiredEndFor::from_for(stmt).is_some() => {
                statements(body, at, calls, catch_admission)?;
            }
            S::Try {
                resource,
                body,
                catches,
                finally_block,
            } => {
                if let Some(resource) = resource {
                    if !matches!(resource.as_ref(), S::ExprStmt(E::Ident(_))) {
                        let program = catch_admission.program;
                        if let S::VarDecl { java_type, .. } = resource.as_ref() {
                            match java_type {
                                JavaType::Primitive(_) => return Err(source_error(
                                    "NORM-SOURCE-TYPE",
                                    at,
                                    "an automatic resource must be an AutoCloseable reference, not a primitive",
                                )),
                                JavaType::Class(name) | JavaType::Generic(name, _) if program
                                    .find_class(name)
                                    .is_some_and(|class| !has_resource_contract(program, class)) =>
                                {
                                    return Err(source_error(
                                        "NORM-SOURCE-TYPE",
                                        at,
                                        &format!("resource type {name} does not implement AutoCloseable"),
                                    ));
                                }
                                _ => {}
                            }
                        } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN admission:3822:32:3822:60:F", None, None) }
                        let (_, class) = resource_binding_class(program, resource)
                            .ok_or_else(|| error("NORM-RESOURCE-CLOSURE", at))?;
                        let close = closed_resource_close(program, class).ok_or_else(|| {
                            if ({ if !has_resource_contract(program, class) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN admission:3845:32:3845:70:F", None, None) } }) {
                                source_error(
                                    "NORM-SOURCE-TYPE",
                                    at,
                                    &format!("resource type {} does not implement AutoCloseable", class.full_name()),
                                )
                            } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN admission:3851:36:3853:30:L", None, None) }
                        })?;
                        statements(std::slice::from_ref(resource.as_ref()), at, calls, catch_admission)?;
                        calls.push((SourceCall::Resolved(close), 0));
                    }
                }
                // Protected code and handlers use the same statement contracts as other
                // lexical scopes. Their region controls which completion runs next.
                statements(body, at, calls, catch_admission)?;
                let mut prior_types: Vec<String> = Vec::new();
                for handler in catches {
                    let mut alternatives: Vec<String> = Vec::new();
                    for name in handler.exception_classes() {
                        let class = catch_admission.bind(at, name)?;
                        if let Some(other) = alternatives.iter().find(|other| {
                            subtype(&class, other, catch_admission.parents)
                                || subtype(other, &class, catch_admission.parents)
                        }) {
                            return Err(crate::preprocess::required(
                                "NORM-CATCH-TYPE",
                                at,
                                &format!("multi-catch alternatives {class} and {other} overlap"),
                                "并列的异常类型不能相同，也不能互为父子类。",
                            ));
                        }
                        if let Some(prior) = prior_types
                            .iter()
                            .find(|prior| subtype(&class, prior, catch_admission.parents))
                        {
                            return Err(crate::preprocess::required(
                                "NORM-CATCH-ORDER",
                                at,
                                &format!("catch class {class} is already caught by {prior}"),
                                "把更具体的异常处理器放在父类之前，不要删除处理分支。",
                            ));
                        }
                        alternatives.push(class);
                    }
                    prior_types.extend(alternatives);
                    catch_admission.active_handlers.push(handler.var_name().into());
                    statements(handler.body(), at, calls, catch_admission)?;
                    catch_admission.active_handlers.pop();
                }
                if let Some(finally) = finally_block {
                    statements(finally, at, calls, catch_admission)?;
                }
            }
            S::LocalIr(
                normalizer_ir::local::LocalIr::ProjectedUnionCount { .. }
                | normalizer_ir::local::LocalIr::SqlWrite(_)
                | normalizer_ir::local::LocalIr::Relation(_)
                | normalizer_ir::local::LocalIr::Decimal(_),
            ) => {}
            // Self-reference invalidates inference even if the initializer
            // also uses an expression outside the structural profile.
            S::VarDecl {
                java_type,
                name,
                initializer: Some(init),
                ..
            } if java_type.is_inferred_local() && static_types::uses_inferred_name(init, name) => {
                return Err(crate::preprocess::required(
                    "NORM-SOURCE-TYPE",
                    at,
                    "var initializer cannot use its own binding",
                    "请修正源码中的名称或静态类型；不要删除未执行的路径来绕过入口检查。",
                ));
            }
            S::VarDecl {
                java_type,
                initializer: Some(init),
                ..
            } if generic_product::instantiated(catch_admission.program, java_type).is_some() => {
                expr(init, at, calls)?
            }
            S::VarDecl {
                java_type,
                initializer: None,
                ..
            } if scalar(java_type)
                || numeric_array(java_type)
                || ({ normalizer_feedback::expect_condition(integer_matrix(java_type), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2938:20"); false })
                || record_array_component(java_type).is_some()
                || matches!(
                    java_type,
                    JavaType::Generic(..) | JavaType::Class(_) | JavaType::Platform(_)
                ) => {}
            S::VarDecl {
                java_type,
                initializer: Some(e @ E::Ident(_)),
                ..
            } if record_array_component(java_type).is_some() => expr(e, at, calls)?,
            S::VarDecl {
                java_type,
                initializer: Some(e),
                ..
            } if scalar(java_type)
                || native_decimal_type(java_type)
                || matches!(
                    java_type,
                    JavaType::Class(_) | JavaType::Generic(..) | JavaType::Platform(_)
                )
                || numeric_array(java_type)
                || integer_matrix(java_type)
                || ({ normalizer_feedback::expect_condition(text_array(catch_admission.program, java_type), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:2961:20"); true }) =>
            {
                expr(e, at, calls)?
            }
            S::Assign {
                target: E::ArrayAccess { target, index },
                value,
                is_compound,
            } => {
                expr(target, at, calls)?;
                expr(index, at, calls)?;
                let value = if *is_compound {
                    array_compound_rhs(value)
                        .ok_or_else(|| error("NORM-STATEMENT", at))?
                        .1
                } else {
                    value
                };
                expr(value, at, calls)?;
            }
            S::Assign {
                target: E::FieldAccess { target, .. },
                value,
                is_compound,
            } => {
                if !catch_admission.assembled_constructor.is_some_and(|owner| same_receiver_cast(owner, target)) {
                    expr(target, at, calls)?;
                }
                let value = if *is_compound {
                    field_compound_rhs(value)
                        .ok_or_else(|| error("NORM-STATEMENT", at))?
                        .1
                } else {
                    value
                };
                expr(value, at, calls)?;
            }
            S::Assign {
                target: E::Ident(_),
                value,
                ..
            } => expr(value, at, calls)?,
            S::Throw(E::Lit(JavaLit::Null)) => (),
            S::Throw(e) => {
                if let E::Ident(name) = e {
                    if let Some(depth) = catch_admission.active_handlers.iter().rev()
                        .position(|bound| bound == name)
                    {
                        catch_admission.rethrow_depths.insert(CallSiteBindings::site(stmt), depth);
                    }
                    // A non-handler identifier is an ordinary local read.
                    // Static admission proves its declared exception type.
                } else if let Some((class, message)) = native_throw_source(catch_admission.program, e) {
                    if let Some(message) = message {
                        if builtin_text_failure(catch_admission.program, &class).is_none()
                            || empty_native_failure_cause(catch_admission.program, message).is_none()
                        {
                            expr(message, at, calls)?;
                        }
                    }
                } else if let Some(class) = type_only_throw_name(stmt)
                    .filter(|class| !catch_admission.parents.contains_key(*class)
                        || !catch_admission.layouts.contains_key(*class))
                {
                    catch_admission.bind_type_only_throw(at, class)?;
                } else {
                    expr(e, at, calls)?;
                }
            }
            S::ObjectSuperConstructor => (),
            S::ThisConstructor(args) | S::SuperConstructor(args) => {
                let owner = at
                    .rsplit_once('.')
                    .expect_invariant("constructor key has an owner")
                    .0;
                let owner = if matches!(stmt, S::SuperConstructor(_)) {
                    catch_admission
                        .program
                        .find_class(owner)
                        .and_then(JavaClass::supertype)
                        .ok_or_else(|| error("NORM-UNBOUND-CALL", at))?
                } else {
                    owner
                };
                for a in args {
                    expr(a, at, calls)?;
                }
                calls.push((
                    SourceCall::Constructor { owner: owner.into(), site: CallSiteBindings::site(stmt) },
                    args.len(),
                ));
            }
            S::ExprStmt(e) if source_local_update(e).is_some() => {}
            S::ExprStmt(e) if source_array_update(e).is_some() => {
                let (target, index, _) = source_array_update(e)
                    .expect_invariant("the statement guard identified an array update");
                expr(target, at, calls)?;
                expr(index, at, calls)?;
            }
            S::Return(Some(e)) | S::ExprStmt(e) => expr(e, at, calls)?,
            S::Return(None) => (),
            S::Block(b) => statements(b, at, calls, catch_admission)?,
            S::If {
                cond,
                then_block,
                else_block,
            } => {
                expr(cond, at, calls)?;
                statements(then_block, at, calls, catch_admission)?;
                if let Some(b) = else_block {
                    statements(b, at, calls, catch_admission)?;
                }
            }
            S::Switch {
                selector,
                cases,
                default,
                ..
            } => {
                if source_local_update(selector).is_none() {
                    expr(selector, at, calls)?;
                }
                for (_, body) in cases {
                    statements(body, at, calls, catch_admission)?;
                }
                statements(default, at, calls, catch_admission)?;
            }
            S::ForEach {
                var_type,
                iterable,
                body,
                ..
            } if integral(var_type) || ({ normalizer_feedback::expect_condition(var_type.is_inferred_local(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:3087:40"); true }) => {
                expr(iterable, at, calls)?;
                statements(body, at, calls, catch_admission)?;
            }
            S::DoWhile { cond, body } => {
                // Acquire the body first; the shared runtime checks whether
                // any continuing path would enter an unproved second pass.
                statements(body, at, calls, catch_admission)?;
                expr(cond, at, calls)?;
            }
            S::While { cond, body } => {
                expr(cond, at, calls)?;
                statements(body, at, calls, catch_admission)?;
            }
            S::For { init: None, cond: None, update, body, .. } if update.is_empty() => {
                statements(body, at, calls, catch_admission)?;
                if !closed_terminal_block(body) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:3103:49", None, None) }
            }
            S::For { header, init: Some(init), .. }
                if matches!(init.as_ref(), S::VarDecl { .. } | S::Block(_)) =>
            {
                // The native declarations can carry a name or type error
                // even when this loop has no supported execution shape.
                let declarations = match init.as_ref() {
                    S::Block(declarations) => declarations.as_slice(),
                    declaration => std::slice::from_ref(declaration),
                };
                statements(declarations, at, calls, catch_admission)?;
                catch_admission.unproved_declared_loop = Some(CallSiteBindings::site(stmt));
                return Err(unproved_loop(at, header));
            }
            S::For { header, .. } | S::ForEach { header, .. } => {
                return Err(unproved_loop(at, header))
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:3123:18", None, None),
        }
    }
    Ok(())
}
/// The parser stores a compound assignment as its original destination
/// plus a binary expression with a cloned old-read target. Recover only the
/// original RHS so dependency checking and IR lowering never replay it.
pub(crate) fn array_compound_rhs(value: &E) -> Option<(B, &E)> {
    let E::BinOp { op, left, right } = value else {
        raise(Unexpected, "unobserved path R23", None, None)
    };
    (matches!(left.as_ref(), E::ArrayAccess { .. })
        && matches!(op, B::Add | B::Sub | B::Mul | B::Div | B::Mod))
    .then_some((*op, right.as_ref()))
}

pub(crate) fn field_compound_rhs(value: &E) -> Option<(B, &E)> {
    let E::BinOp { op, left, right } = value else {
        raise(Unexpected, "unobserved path R24", None, None)
    };
    matches!(left.as_ref(), E::FieldAccess { .. }).then_some((*op, right.as_ref()))
}

// These compound operations stay integral when the decimal operand
// is exactly integral. Division with a floating operand has other rules.
pub(crate) fn integral_decimal_compound_operand(
    op: B,
    rhs: &E,
) -> Option<normalizer_ir::source_literals::LiteralOperand> {
    match (op, rhs) {
        (B::Add | B::Sub | B::Mul, E::Lit(JavaLit::Decimal { digits, radix, power, .. })) => {
            normalizer_ir::source_literals::integral_from_radix_digits(digits, *radix, (*power)?)
        }
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:3157:14", None, None),
    }
}

// Match one full accumulator update and reject every other loop shape at
// one boundary. One closed integer addition to the element is supported.
pub(crate) fn array_sum<'a>(item: &str, body: &'a [S]) -> Option<(&'a str, i64)> {
    let [S::Assign {
        target: E::Ident(total),
        value: E::BinOp {
            op: B::Add,
            left,
            right,
        },
        ..
    }] = body
    else {
        return None;
    };
    if item == total.as_str() {
        return None;
    }
    let names =
        |expression: &E, expected: &str| matches!(expression, E::Ident(name) if name == expected);
    let element = if names(left, total) {
        right
    } else if names(right, total) {
        left
    } else {
        return None;
    };
    let offset = match element.as_ref() {
        E::Ident(name) if name == item => Some(0),
        E::BinOp {
            op: B::Add,
            left,
            right,
        } if names(left, item) => integer_token(right),
        E::BinOp {
            op: B::Add,
            left,
            right,
        } if names(right, item) => integer_token(left),
        _ => None,
    }?;
    Some((total.as_str(), offset))
}

pub(crate) fn integer_token(e: &E) -> Option<i64> {
    match e {
        E::Lit(JavaLit::Int(n)) => Some(i64::from(*n)),
        E::Lit(JavaLit::Long(n)) => Some(*n),
        _ => None,
    }
}

/// A nonnegative low-bit mask is one less than a power of two. Its
/// result is the nonnegative residue even when the source integer is signed.
pub(crate) fn low_bit_mask<'a>(left: &'a E, right: &'a E) -> Option<(&'a E, u64)> {
    let modulus = |mask| {
        let modulus = u64::try_from(integer_token(mask)?).ok()? + 1;
        modulus.is_power_of_two().then_some(modulus)
    };
    modulus(right)
        .map(|divisor| (left, divisor))
        .or_else(|| modulus(left).map(|divisor| (right, divisor)))
}

pub(crate) fn java_int(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Primitive(name) if name == "int")
}

pub(crate) fn int_array_component(ty: &JavaType) -> bool {
    match ty {
        JavaType::Array(element) => int_array_component(element),
        _ => java_int(ty),
    }
}

/// A unary update whose result is discarded by the statement.
pub(crate) fn source_array_update(expression: &E) -> Option<(&E, &E, i64)> {
    let E::UnaryOp { op, operand } = expression else {
        return None;
    };
    let E::ArrayAccess { target, index } = operand.as_ref() else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:3267:66", None, None)
    };
    let delta = match op {
        U::PreInc | U::PostInc => 1,
        U::PreDec | U::PostDec => -1,
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:3273:14", None, None),
    };
    Some((target, index, delta))
}

/// A direct unary update of a declared lexical slot; the engine applies it.
pub(crate) fn source_local_update(expression: &E) -> Option<(&str, U)> {
    let E::UnaryOp {
        op: op @ (U::PreInc | U::PreDec | U::PostInc | U::PostDec),
        operand,
    } = expression
    else {
        return None;
    };
    let E::Ident(name) = operand.as_ref() else {
        return None;
    };
    Some((name, *op))
}

fn expr(e: &E, at: &str, calls: &mut Vec<(SourceCall, usize)>) -> Result<(), String> {
    match e {
        E::Ident(_)
        | E::Lit(JavaLit::Bool(_) | JavaLit::Str(_) | JavaLit::StrUnits(_) | JavaLit::Null) => (),
        E::Lit(JavaLit::Int(_) | JavaLit::Long(_) | JavaLit::Char(_) | JavaLit::Decimal { .. }) => {
            ()
        }
        E::ScopedLocalValue { declaration, value } => {
            let S::VarDecl { initializer: Some(initializer), .. } = declaration.as_ref() else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:3301:95", None, None) };
            expr(initializer, at, calls)?;
            expr(value, at, calls)?;
        }
        E::LinkedClosure { helper, captures, arity, .. } => {
            for value in captures {
                expr(value, at, calls)?;
            }
            calls.push((SourceCall::Implicit {
                member: helper.clone(), site: CallSiteBindings::site(e),
            }, captures.len() + arity));
        }
        E::LinkedClosureCall { args, .. } => {
            for value in args {
                expr(value, at, calls)?;
            }
            calls.push((SourceCall::Computed { site: CallSiteBindings::site(e) }, args.len()));
        }
        E::Cast {
            target_type,
            operand,
        } if matches!(target_type, JavaType::Primitive(n) if matches!(n.as_str(), "int" | "long"))
            || matches!(target_type, JavaType::Class(n) if matches!(n.as_str(), "String" | "java.lang.String")) =>
        {
            expr(operand, at, calls)?
        }
        E::BinOp {
            op:
                B::Eq
                | B::Ne
                | B::Lt
                | B::Le
                | B::Gt
                | B::Ge
                | B::And
                | B::Or
                | B::EagerAnd
                | B::EagerOr
                | B::EagerXor
                | B::ShiftLeft
                | B::ShiftRight
                | B::Add
                | B::Sub
                | B::Mul
                | B::Div
                | B::Mod,
            left,
            right,
        } => {
            expr(left, at, calls)?;
            expr(right, at, calls)?;
        }
        E::New {
            java_type: JavaType::Class(owner),
            args,
        } => {
            for arg in args {
                expr(arg, at, calls)?;
            }
            calls.push((
                SourceCall::Constructor { owner: owner.clone(), site: CallSiteBindings::site(e) },
                args.len(),
            ));
        }
        E::New {
            java_type: JavaType::Platform(carrier),
            args,
        } => {
            for arg in args {
                expr(arg, at, calls)?;
            }
            calls.push((SourceCall::PlatformConstructor { carrier: *carrier }, args.len()));
        }
        E::New {
            java_type: JavaType::Generic(_, _),
            args,
        } => {
            // The typed pass binds this source constructor with its actual
            // type arguments; no host or raw generic is dispatched here.
            for arg in args {
                expr(arg, at, calls)?;
            }
        }
        E::ArrayInitializer {
            element_type,
            elements,
        } if integral(element_type)
            || int_array_component(element_type)
            || matches!(element_type, JavaType::Class(name) if ({ normalizer_feedback::expect_condition(name == "String", true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission.rs:3243:64"); true })) =>
        {
            for element in elements {
                expr(element, at, calls)?;
            }
        }
        E::ArrayAllocation {
            element_type,
            length,
        } if ({ normalizer_feedback::expect_condition(integral(element_type), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:3398:14"); true }) => {
            expr(length, at, calls)?;
        }
        E::SizedArrayAllocation { dimensions, .. } => {
            for dimension in dimensions {
                expr(dimension, at, calls)?;
            }
        }
        E::FieldAccess { target, .. } => expr(target, at, calls)?,
        E::ArrayAccess { target, index } => {
            expr(target, at, calls)?;
            expr(index, at, calls)?;
        }
        E::Assign { target, value, .. } if matches!(target.as_ref(), E::Ident(_)) => {
            // Only the RHS contributes call edges; the typed pass verifies
            // the writable local and its assignment conversion.
            expr(value, at, calls)?
        }
        E::Assign { target, value, is_compound: false }
            if matches!(target.as_ref(), E::ArrayAccess { .. }) =>
        {
            expr(target, at, calls)?;
            expr(value, at, calls)?;
        }
        e if source_local_update(e).is_some() => (),
        E::UnaryOp {
            op: U::Not | U::Neg | U::BitNot,
            operand,
        } => expr(operand, at, calls)?,
        E::InstanceOf { value, .. } => expr(value, at, calls)?,
        E::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            expr(cond, at, calls)?;
            expr(then_expr, at, calls)?;
            expr(else_expr, at, calls)?;
        }
        E::MethodCall {
            target,
            method,
            args,
        } => {
            let call = match target {
                Some(t) => match t.as_ref() {
                    E::New {
                        java_type: JavaType::Class(owner),
                        ..
                    } => {
                        // Record the real receiver's constructor/argument
                        // edges before the method and its own argument edges.
                        expr(t, at, calls)?;
                        SourceCall::FreshReceiver {
                            owner: owner.clone(),
                            member: method.clone(),
                            site: CallSiteBindings::site(e),
                        }
                    }
                    E::FieldAccess { target, field } => {
                        expr(t, at, calls)?;
                        let site = CallSiteBindings::site(e);
                        match target.as_ref() {
                            E::Ident(owner) if field == "super" => SourceCall::InterfaceSuper {
                                qualifier: owner.clone(),
                                member: method.clone(),
                            },
                            E::Ident(owner) if owner == "this" => SourceCall::Method {
                                owner: field.clone(),
                                member: method.clone(),
                                site,
                            },
                            E::Ident(owner) => SourceCall::StaticReceiver {
                                owner: owner.clone(),
                                field: field.clone(),
                                member: method.clone(),
                                site,
                            },
                            _ => SourceCall::Computed { site },
                        }
                    }
                    E::Ternary { .. } | E::MethodCall { .. } => {
                        expr(t, at, calls)?;
                        SourceCall::Computed { site: CallSiteBindings::site(e) }
                    }
                    E::Ident(name) if name == "super" => SourceCall::ClassSuper {
                        member: method.clone(),
                    },
                    t => SourceCall::Method {
                        owner: source_ports::receiver(t)
                            .ok_or_else(|| error("NORM-CALL-TARGET", at))?
                            .into(),
                        member: method.clone(),
                        site: CallSiteBindings::site(e),
                    },
                },
                None => SourceCall::Implicit {
                    member: method.clone(),
                    site: CallSiteBindings::site(e),
                },
            };
            calls.push((call, args.len()));
            for a in args {
                expr(a, at, calls)?;
            }
        }
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission.rs:3499:14", None, None),
    }
    Ok(())
}
