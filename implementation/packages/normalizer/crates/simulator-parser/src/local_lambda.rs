//! Source linking for non-escaping local scalar SAMs. No closure value is
//! published. The certified callee gets ordinary Java argument evaluation
//! and completion; defining the lambda does not run that callee.
use crate::ast::*;
use normalizer_ir::exception_catalog::builtin_unchecked_exception;
use std::collections::{BTreeMap, BTreeSet};

type Names = BTreeSet<String>;
type Callables = BTreeMap<String, Callable>;
type SourceMembers = BTreeMap<(String, String, usize), SourceSignature>;
type LocalInterfaces = BTreeMap<String, LocalInterface>;

struct InstanceMembers {
    declared: SourceMembers,
    bound_overloads: BTreeMap<(String, String, usize), Vec<SourceSignature>>,
    parents: BTreeMap<String, String>,
}

impl InstanceMembers {
    fn bound_member(
        &self,
        owner: &str,
        name: &str,
        sam: &JavaMethod,
    ) -> Option<(&SourceSignature, bool)> {
        let key = (owner.to_owned(), name.to_owned(), sam.params.len());
        let Some(members) = self.bound_overloads.get(&key) else {
            return self
                .member(owner, name, sam.params.len())
                .map(|member| (member, false));
        };
        let applicable: Vec<_> = members
            .iter()
            .filter(|member| {
                sam.params
                    .iter()
                    .zip(&member.parameters)
                    .all(|((from, _), to)| scalar_assignable(from, to))
            })
            .collect();
        // Java compares applicable candidates componentwise, not by number
        // of conversions or source declaration order.
        let mut most_specific = applicable.iter().copied().filter(|candidate| {
            applicable.iter().all(|other| {
                candidate
                    .parameters
                    .iter()
                    .zip(&other.parameters)
                    .all(|(from, to)| scalar_assignable(from, to))
            })
        });
        let selected = most_specific.next()?;
        most_specific.next().is_none().then_some((selected, true))
    }

    fn member(&self, owner: &str, name: &str, arity: usize) -> Option<&SourceSignature> {
        std::iter::successors(Some(owner), |owner| {
            self.parents.get(*owner).map(String::as_str)
        })
        .take(self.parents.len() + 1)
        .find_map(|owner| self.declared.get(&(owner.into(), name.into(), arity)))
    }
}

struct LocalInterface {
    sam: JavaMethod,
    defaults: BTreeSet<(String, usize)>,
}

struct SourceSignature {
    package: String,
    parameters: Vec<JavaType>,
    returns: JavaType,
}

#[derive(Clone)]
struct Callable {
    interface: String,
    helper: String,
    captured: Vec<String>,
}

fn error(message: &str) -> String {
    format!("[JAVA-LOCAL-LAMBDA] {message}")
}

fn scalar(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Primitive(name) if matches!(name.as_str(), "int" | "long" | "boolean"))
}

fn capturable_value(ty: &JavaType) -> bool {
    // Arrays carry the acquired reference, not their elements.
    scalar(ty) || matches!(ty, JavaType::Array(_))
}

fn scalar_assignable(source: &JavaType, target: &JavaType) -> bool {
    source == target
        || matches!((source, target), (JavaType::Primitive(from), JavaType::Primitive(to))
            if from == "int" && to == "long")
}

fn scalar_member(method: &JavaMethod) -> bool {
    !method.is_private
        && !method.is_native
        && !method.is_constructor
        && (method.body.is_some() || method.is_abstract)
        && method.throws.is_empty()
        && scalar(&method.return_type)
        && method.params.iter().all(|(ty, _)| scalar(ty))
}

fn source_signature(class: &JavaClass, method: &JavaMethod) -> SourceSignature {
    SourceSignature {
        package: class.package.clone(),
        parameters: method.params.iter().map(|(ty, _)| ty.clone()).collect(),
        returns: method.return_type.clone(),
    }
}

pub(crate) fn link(program: &mut JavaProgram) -> Result<(), String> {
    let interfaces: LocalInterfaces = program
        .classes
        .iter()
        .filter_map(|class| {
            if !class.is_interface
                || !class.interfaces.is_empty()
                || !class.type_parameters.is_empty()
            {
                return None;
            }
            // A default, static, or private method with its own body
            // does not add another abstract callable. Keep those source
            // bodies intact; a local SAM proof only binds its abstract member.
            let mut abstract_methods = class.methods.iter().filter(|method| method.body.is_none());
            let sam = abstract_methods.next()?;
            if abstract_methods.next().is_some()
                || class
                    .methods
                    .iter()
                    .filter(|method| method.body.is_some())
                    .any(|other| {
                        let duplicate = sam.name == other.name
                            && sam
                                .params
                                .iter()
                                .map(|(ty, _)| ty)
                                .eq(other.params.iter().map(|(ty, _)| ty));
                        duplicate || !(other.is_default || other.is_static || other.is_private)
                    })
            {
                return None;
            }
            (!sam.is_static
                && !sam.is_private
                && sam.type_parameters.is_empty()
                && ({ normalizer_feedback::expect_condition(sam.throws.iter().all(|ty| builtin_unchecked_exception(ty)), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:99:20"); true })
                && scalar(&sam.return_type)
                && sam.params.iter().all(|(ty, _)| scalar(ty)))
            .then(|| (class.full_name(), LocalInterface {
                sam: sam.clone(),
                defaults: class.methods.iter()
                    .filter(|method| method.is_default)
                    .map(|method| (method.name.clone(), method.params.len()))
                    .collect(),
            }))
        })
        .collect();
    let mut source_members = InstanceMembers {
        declared: SourceMembers::new(),
        bound_overloads: BTreeMap::new(),
        parents: program
            .classes
            .iter()
            .filter_map(|class| Some((class.full_name(), class.supertype.clone()?)))
            .collect(),
    };
    let mut static_members = SourceMembers::new();
    for class in program.classes.iter().filter(|class| !class.is_interface) {
        for method in &class.methods {
            if !scalar_member(method) {
                continue;
            }
            let same_arity = class.methods.iter().filter(|candidate| {
                candidate.name == method.name && candidate.params.len() == method.params.len()
            });
            let key = (class.full_name(), method.name.clone(), method.params.len());
            if same_arity.clone().count() == 1 {
                let members = if method.is_static {
                    &mut static_members
                } else {
                    &mut source_members.declared
                };
                members.insert(key, source_signature(class, method));
            } else if class.supertype.is_none()
                && class.interfaces.is_empty()
                && !class
                    .methods
                    .iter()
                    .any(|candidate| candidate.name == method.name && candidate.variable_arity)
                && same_arity.clone().all(|candidate| {
                    scalar_member(candidate)
                        && !candidate.is_static
                        && candidate.type_parameters.is_empty()
                })
            {
                // Keep this closed set separate from ordinary lambda-body
                // lookup. A SAM signature supplies source argument types;
                // finding a name and arity alone does not resolve overloads.
                source_members
                    .bound_overloads
                    .entry(key)
                    .or_insert_with(|| {
                        same_arity
                            .map(|candidate| source_signature(class, candidate))
                            .collect()
                    });
            }
        }
    }
    let fields_by_class: BTreeMap<_, _> = program
        .classes
        .iter()
        .map(|class| {
            let mut fields = Names::new();
            let mut seen = Names::new();
            let mut remaining = vec![class.full_name()];
            while let Some(name) = remaining.pop() {
                if !seen.insert(name.clone()) {
                    continue;
                }
                if let Some(owner) = program.find_class(&name) {
                    fields.extend(
                        owner
                            .fields
                            .iter()
                            .chain(&owner.record_static_fields)
                            .map(|field| field.name.clone()),
                    );
                    remaining.extend(owner.supertype.iter().chain(&owner.interfaces).cloned());
                    if let Some((enclosing, _)) = name.rsplit_once('.') {
                        remaining.push(enclosing.into());
                    }
                }
            }
            (class.full_name(), fields)
        })
        .collect();
    for class in &mut program.classes {
        let mut helpers = Vec::new();
        let class_name = class.full_name();
        let fields = &fields_by_class[&class_name];
        for method in &mut class.methods {
            let class_binding = |name: &str| {
                ({
                    if fields.contains(name) {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB local_lambda:193:17:193:38:T",
                            None,
                            None,
                        )
                    } else {
                        false
                    }
                }) || class
                    .type_parameters
                    .iter()
                    .chain(&method.type_parameters)
                    .any(|ty| ty == name)
            };
            if let Some(body) = &mut method.body {
                lower(
                    body,
                    &method.params,
                    &interfaces,
                    &source_members,
                    &static_members,
                    &class.package,
                    class_binding,
                    &mut helpers,
                )
                .map_err(|error| {
                    error.strip_prefix("[NORM-SOURCE-NAME] ").map_or_else(
                        || error.clone(),
                        |detail| {
                            format!("[NORM-SOURCE-NAME] {class_name}.{}: {detail}", method.name)
                        },
                    )
                })?;
            }
        }
        class.methods.extend(helpers);
    }
    Ok(())
}

fn lower(
    body: &mut Vec<JavaStatement>,
    parameters: &[(JavaType, String)],
    interfaces: &LocalInterfaces,
    source_members: &InstanceMembers,
    static_members: &SourceMembers,
    caller_package: &str,
    class_binding: impl Fn(&str) -> bool,
    helpers: &mut Vec<JavaMethod>,
) -> Result<(), String> {
    let mut declarations = BTreeMap::<String, usize>::new();
    let mut receiver_calls = BTreeMap::<String, BTreeSet<(String, usize)>>::new();
    let mut found = false;
    scan(
        body,
        &mut |expr| match expr {
            JavaExpr::LocalLambda { .. } | JavaExpr::LocalBoundMethodReference { .. } => {
                found = true
            }
            JavaExpr::InstanceOf {
                binding: Some(name),
                ..
            } => *declarations.entry(name.clone()).or_default() += 1,
            JavaExpr::MethodCall {
                target: Some(target),
                method,
                args,
            } => {
                if let JavaExpr::Ident(name) = target.as_ref() {
                    receiver_calls
                        .entry(name.clone())
                        .or_default()
                        .insert((method.clone(), args.len()));
                }
            }
            _ => {}
        },
        &mut |_, _| {},
    );
    if !found {
        return Ok(());
    }
    let mut captured_names = Names::new();
    let mut visible_names = parameters
        .iter()
        .map(|(_, name)| name.clone())
        .collect::<Names>();
    for stmt in body.iter() {
        let JavaStatement::VarDecl {
            name, initializer, ..
        } = stmt
        else {
            continue;
        };
        visible_names.insert(name.clone());
        if let Some(JavaExpr::LocalLambda { parameters, body }) = initializer {
            let free = match body {
                LocalLambdaBody::Expression(value) => {
                    let qualified = qualified_static_call(
                        value,
                        static_members,
                        caller_package,
                        |owner| {
                            ({
                                normalizer_feedback::expect_condition(class_binding(owner), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:230:25");
                                false
                            }) || visible_names.contains(owner)
                                || parameters.iter().any(|parameter| parameter == owner)
                        },
                    );
                    let mut free = Names::new();
                    body_reads(value, &mut free, qualified.is_some())?;
                    free
                }
                LocalLambdaBody::Block(statements) => {
                    let (_, referenced) = block_bindings(statements)?;
                    referenced.intersection(&visible_names).cloned().collect()
                }
            };
            captured_names.extend(free.into_iter().filter(|name| !parameters.contains(name)));
        }
    }
    let mut sam_locals = Names::new();
    let mut invokes_default = false;
    scan(body, &mut |_| {}, &mut |name, ty| {
        *declarations.entry(name.to_owned()).or_default() += 1;
        if let Some(JavaType::Class(target)) = ty {
            if let Some(interface) = interfaces.get(target) {
                sam_locals.insert(name.to_owned());
                invokes_default |= receiver_calls
                    .get(name)
                    .is_some_and(|calls| !calls.is_disjoint(&interface.defaults));
            }
        }
    });
    for (_, name) in parameters {
        *declarations.entry(name.clone()).or_default() += 1;
    }
    initialize_captured_blanks(body, &captured_names, &declarations)?;
    // Check effective finality over the remaining lexical method,
    // including writes made after lambda creation or in other branches.
    let mut writes = Names::new();
    scan(
        body,
        &mut |expr| match expr {
            JavaExpr::Assign { target, .. }
            | JavaExpr::UnaryOp {
                op:
                    JavaUnaryOp::PreInc
                    | JavaUnaryOp::PreDec
                    | JavaUnaryOp::PostInc
                    | JavaUnaryOp::PostDec,
                operand: target,
            } => {
                if let JavaExpr::Ident(name) = target.as_ref() {
                    writes.insert(name.clone());
                }
            }
            _ => {}
        },
        &mut |_, _| {},
    );
    let mut scope = ClosureScope {
        known: parameters
            .iter()
            .map(|(ty, name)| (name.clone(), ty.clone()))
            .collect(),
        local_names: parameters.iter().map(|(_, name)| name.clone()).collect(),
        callables: Callables::new(),
    };
    let mut linker = ClosureLinker {
        interfaces,
        source_members,
        static_members,
        caller_package,
        class_binding,
        helpers,
        declarations: &declarations,
        writes: &writes,
        runtime_closures: invokes_default || !sam_locals.is_disjoint(&writes),
    };
    link_block(&mut linker, body, &mut scope)
}

#[derive(Clone)]
struct ClosureScope {
    known: BTreeMap<String, JavaType>,
    local_names: Names,
    callables: Callables,
}

struct ClosureLinker<'a, F> {
    interfaces: &'a LocalInterfaces,
    source_members: &'a InstanceMembers,
    static_members: &'a SourceMembers,
    caller_package: &'a str,
    class_binding: F,
    helpers: &'a mut Vec<JavaMethod>,
    declarations: &'a BTreeMap<String, usize>,
    writes: &'a Names,
    runtime_closures: bool,
}

fn link_block(
    linker: &mut ClosureLinker<'_, impl Fn(&str) -> bool>,
    body: &mut Vec<JavaStatement>,
    scope: &mut ClosureScope,
) -> Result<(), String> {
    let mut lowered = Vec::with_capacity(body.len());
    for mut stmt in std::mem::take(body) {
        if let JavaStatement::VarDecl { name, .. } = &stmt {
            if scope.local_names.contains(name) {
                return Err(format!(
                    "[NORM-SOURCE-NAME] duplicate local declaration {name}"
                ));
            }
        }
        if let JavaStatement::VarDecl {
            java_type: JavaType::Class(target),
            name,
            initializer: Some(JavaExpr::Ident(source)),
            ..
        } = &stmt
        {
            if let Some(callable) = scope.callables.get(source) {
                if target != &callable.interface {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:341:50", None, None)
                }
                if linker.declarations.get(name) != Some(&1) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:344:62", None, None)
                }
                scope.callables.insert(name.clone(), callable.clone());
                scope.local_names.insert(name.clone());
                if linker.runtime_closures {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:349:44", None, None)
                }
                continue;
            }
        }
        if let JavaStatement::VarDecl {
            java_type: JavaType::Class(target),
            name,
            initializer: Some(JavaExpr::LocalBoundMethodReference { receiver, member }),
            ..
        } = &stmt
        {
            if linker.declarations.get(name) != Some(&1) {
                return Err(error("local closure may not be shadowed or rebound"));
            }
            let interface = linker.interfaces.get(target).ok_or_else(|| {
                error("local method reference target must be a source-declared scalar SAM")
            })?;
            let sam = &interface.sam;
            let Some(receiver_type @ (JavaType::Class(owner) | JavaType::Generic(owner, _))) =
                scope.known.get(receiver)
            else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:369:127", None, None)
            };
            let (member_signature, overloaded) = linker
                .source_members
                .bound_member(owner, member, sam)
                .ok_or_else(|| {
                    error("method reference needs a unique closed instance declaration")
                })?;
            if member_signature.package != linker.caller_package
                || !scalar_assignable(&member_signature.returns, &sam.return_type)
                || !member_signature
                    .parameters
                    .iter()
                    .zip(&sam.params)
                    .all(|(parameter, (argument, _))| scalar_assignable(argument, parameter))
            {
                return Err(error(
                    "method reference needs a visible exact scalar signature",
                ));
            }

            // Bound references acquire a receiver once on this path. Unlike
            // a lambda dereference, null fails even when the SAM never runs.
            let snapshot = format!("<bound:{}>", linker.helpers.len());
            lowered.push(JavaStatement::VarDecl {
                java_type: receiver_type.clone(),
                name: snapshot.clone(),
                initializer: Some(JavaExpr::Ident(receiver.clone())),
                is_final: true,
                nullable: None,
            });
            lowered.push(JavaStatement::If {
                cond: JavaExpr::BinOp {
                    op: JavaBinOp::Eq,
                    left: Box::new(JavaExpr::Ident(snapshot.clone())),
                    right: Box::new(JavaExpr::Lit(JavaLit::Null)),
                },
                then_block: vec![JavaStatement::Throw(JavaExpr::New {
                    java_type: JavaType::Class("java.lang.NullPointerException".into()),
                    args: Vec::new(),
                })],
                else_block: None,
            });
            let helper = format!("<lambda:{}>", linker.helpers.len());
            let mut parameters = sam.params.clone();
            let args = parameters
                .iter()
                .zip(&member_signature.parameters)
                .map(|((source, name), selected)| {
                    let value = JavaExpr::Ident(name.clone());
                    // Keep the selected declaration for the existing Java
                    // overload resolver. Any conversion inserted here was
                    // proved to be strict widening by bound_member.
                    if overloaded && source != selected {
                        JavaExpr::Cast {
                            target_type: selected.clone(),
                            operand: Box::new(value),
                        }
                    } else {
                        value
                    }
                })
                .collect();
            let capture = (receiver_type.clone(), snapshot.clone());
            if linker.runtime_closures {
                parameters.insert(0, capture);
            } else {
                parameters.push(capture);
            }
            linker.helpers.push(make_helper(
                sam,
                &helper,
                parameters,
                vec![JavaStatement::Return(Some(JavaExpr::MethodCall {
                    target: Some(Box::new(JavaExpr::Ident(snapshot.clone()))),
                    method: member.clone(),
                    args,
                }))],
            ));
            let closure = bind_closure(scope, name, target, sam, helper, vec![snapshot]);
            if linker.runtime_closures {
                let JavaStatement::VarDecl { initializer, .. } = &mut stmt else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:439:81", None, None)
                };
                *initializer = Some(closure);
                lowered.push(stmt);
            }
            continue;
        }
        let lambda = match &stmt {
            JavaStatement::VarDecl {
                java_type,
                name,
                initializer: Some(JavaExpr::LocalLambda { parameters, body }),
                ..
            } => Some((java_type, name, parameters, body)),
            _ => None,
        };
        if let Some((ty, name, lambda_params, body)) = lambda {
            if linker.declarations.get(name) != Some(&1) {
                return Err(error("local closure may not be shadowed or rebound"));
            }
            let JavaType::Class(target) = ty else {
                return Err(error(
                    "local closure target must be a source-declared scalar SAM",
                ));
            };
            let interface = linker.interfaces.get(target).ok_or_else(|| {
                error("local closure target must be a source-declared scalar SAM")
            })?;
            let sam = &interface.sam;
            let formals: Names = lambda_params.iter().cloned().collect();
            if formals.len() != lambda_params.len()
                || lambda_params.len() != sam.params.len()
                || formals.contains(name)
                || !formals.is_disjoint(&scope.local_names)
            {
                return Err(error(
                    "lambda parameters must match the interface arity and lexical bindings",
                ));
            }
            let (helper_body, free, receiver_bindings) = match body {
                LocalLambdaBody::Expression(value) => {
                    let qualified = qualified_static_call(
                        value,
                        linker.static_members,
                        linker.caller_package,
                        |owner| {
                            ({
                                normalizer_feedback::expect_condition((linker.class_binding)(owner), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:478:29");
                                false
                            }) || ({
                                normalizer_feedback::expect_condition(owner == name, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:478:62");
                                false
                            }) || scope.local_names.contains(owner)
                                || formals.contains(owner)
                        },
                    );
                    let mut free = Names::new();
                    let receivers = body_reads(value, &mut free, qualified.is_some())?;
                    if let Some(member) = qualified {
                        if !scalar_assignable(&member.returns, &sam.return_type) {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:485:82", None, None)
                        }
                    } else {
                        check_reference_body(
                            value,
                            &receivers,
                            &scope.known,
                            &sam.return_type,
                            linker.source_members,
                            linker.caller_package,
                        )?;
                    }
                    (
                        vec![JavaStatement::Return(Some(value.as_ref().clone()))],
                        free,
                        receivers,
                    )
                }
                LocalLambdaBody::Block(statements) => {
                    if JavaStatement::block_can_complete(statements) == Some(true) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:497:84", None, None)
                    }
                    let (declared, referenced) = block_bindings(statements)?;
                    if ({
                        normalizer_feedback::expect_condition(declared.contains(name), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:501:24");
                        false
                    }) || ({
                        normalizer_feedback::expect_condition(!declared.is_disjoint(&scope.local_names), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:501:51");
                        false
                    }) || ({
                        normalizer_feedback::expect_condition(!declared.is_disjoint(&formals), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:502:28");
                        false
                    }) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:503:21", None, None)
                    }
                    let free: Names = referenced
                        .intersection(&scope.local_names)
                        .cloned()
                        .collect();
                    // The ordinary helper admission pass checks every use of these source objects.
                    let receivers = free.iter().filter(|name| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:508:63", None, None) }).cloned().collect();
                    (statements.clone(), free, receivers)
                }
            };
            let captured = free.difference(&formals).cloned().collect::<Vec<_>>();
            let mut helper_params = Vec::new();
            for capture in &captured {
                if !linker.declarations.contains_key(capture)
                    && ({
                        if !(linker.class_binding)(capture) {
                            true
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB local_lambda:624:24:624:56:F",
                                None,
                                None,
                            )
                        }
                    })
                    && ({
                        if !matches!(capture.as_str(), "this" | "super") {
                            true
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB local_lambda:625:24:625:69:F",
                                None,
                                None,
                            )
                        }
                    })
                {
                    return Err(format!("[NORM-SOURCE-NAME] undeclared value {capture}"));
                }
                if linker.writes.contains(capture)
                    || ({
                        if linker.declarations.get(capture) != Some(&1) {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB local_lambda:629:55:629:99:T",
                                None,
                                None,
                            )
                        } else {
                            false
                        }
                    })
                {
                    return Err(error("captured local is not effectively final"));
                }
                let ty = scope
                    .known
                    .get(capture)
                    .filter(|ty| capturable_value(ty) || receiver_bindings.contains(capture))
                    .ok_or_else(|| {
                        error("lambda capture must be an initialized scalar lexical binding")
                    })?;
                helper_params.push((ty.clone(), capture.clone()));
            }
            let arguments = sam
                .params
                .iter()
                .zip(lambda_params)
                .map(|((ty, _), name)| (ty.clone(), name.clone()));
            if linker.runtime_closures {
                helper_params.extend(arguments);
            } else {
                helper_params = arguments.chain(helper_params).collect();
            }
            // Angle brackets and colon cannot appear in a source identifier.
            let helper = format!("<lambda:{}>", linker.helpers.len());
            linker
                .helpers
                .push(make_helper(sam, &helper, helper_params, helper_body));
            let closure = bind_closure(scope, name, target, sam, helper, captured);
            if linker.runtime_closures {
                let JavaStatement::VarDecl { initializer, .. } = &mut stmt else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:541:81", None, None)
                };
                *initializer = Some(closure);
                lowered.push(stmt);
            }
            continue;
        }
        match &mut stmt {
            JavaStatement::Assign {
                target: JavaExpr::Ident(name),
                value,
                is_compound,
            } if scope.callables.contains_key(name) => {
                let assigned = match value {
                    JavaExpr::Ident(source) => scope.callables.get(source),
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:552:26", None, None),
                };
                if ({
                    normalizer_feedback::expect_condition(*is_compound, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:554:20");
                    false
                }) || ({
                    normalizer_feedback::expect_condition(!assigned.is_some_and(|source| source.interface == scope.callables[name].interface), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:554:36");
                    false
                }) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:554:120", None, None)
                }
            }
            JavaStatement::If {
                cond,
                then_block,
                else_block,
            } => {
                walk_expr(cond, &mut |expr| {
                    rewrite(
                        expr,
                        &scope.callables,
                        linker.interfaces,
                        linker.runtime_closures,
                    )
                })?;
                for arm in std::iter::once(then_block).chain(else_block.iter_mut()) {
                    link_block(linker, arm, &mut scope.clone())?;
                }
            }
            JavaStatement::Block(block) => link_block(linker, block, &mut scope.clone())?,
            _ => walk(
                std::slice::from_mut(&mut stmt),
                &mut |expr| {
                    rewrite(
                        expr,
                        &scope.callables,
                        linker.interfaces,
                        linker.runtime_closures,
                    )
                },
                &mut |_, _| {},
            )?,
        }
        if let JavaStatement::VarDecl {
            java_type,
            name,
            initializer,
            ..
        } = &stmt
        {
            scope.local_names.insert(name.clone());
            if initializer.is_some() {
                scope.known.insert(name.clone(), java_type.clone());
            }
        }
        lowered.push(stmt);
    }
    *body = lowered;
    Ok(())
}

fn bind_closure(
    scope: &mut ClosureScope,
    name: &str,
    interface: &str,
    sam: &JavaMethod,
    helper: String,
    captures: Vec<String>,
) -> JavaExpr {
    scope.local_names.insert(name.to_owned());
    scope.callables.insert(
        name.to_owned(),
        Callable {
            interface: interface.to_owned(),
            helper: helper.clone(),
            captured: captures.clone(),
        },
    );
    JavaExpr::LinkedClosure {
        java_type: JavaType::Class(interface.to_owned()),
        helper,
        captures: captures.into_iter().map(JavaExpr::Ident).collect(),
        arity: sam.params.len(),
    }
}

fn make_helper(
    sam: &JavaMethod,
    name: &str,
    params: Vec<(JavaType, String)>,
    body: Vec<JavaStatement>,
) -> JavaMethod {
    let mut method = sam.clone();
    method.name = name.to_owned();
    method.params = params;
    method.final_params.clear();
    method.variable_arity = false;
    method.is_static = true;
    method.is_public = false;
    method.is_private = true;
    method.is_abstract = false;
    method.body = Some(body);
    method
}

fn block_bindings(statements: &[JavaStatement]) -> Result<(Names, Names), String> {
    let mut declared = Names::new();
    let mut pattern_bindings = Names::new();
    let mut referenced = Names::new();
    (walk(
        &mut statements.to_vec(),
        &mut |value| {
            match value {
                JavaExpr::Ident(name) => { referenced.insert(name.clone()); }
                JavaExpr::InstanceOf { binding: Some(name), .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:639:69", None, None) }
                JavaExpr::LocalLambda { .. } | JavaExpr::LocalBoundMethodReference { .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:640:94", None, None) }
                _ => {}
            }
            Ok::<(), String>(())
        },
        &mut |name, _| { declared.insert(name.to_owned()); },
    )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:614:5", None, None));
    declared.extend(pattern_bindings);
    Ok((declared, referenced))
}

/// Keep initialization at its original execution point. A blank local may
/// acquire its value through complete nested branches, with any branch
/// declarations kept in that branch's lexical scope.
fn initialize_captured_blanks(
    body: &mut Vec<JavaStatement>,
    captures: &Names,
    declarations: &BTreeMap<String, usize>,
) -> Result<(), String> {
    use JavaStatement::*;
    let mut index = 0;
    while index < body.len() {
        let VarDecl {
            java_type,
            name,
            initializer: None,
            nullable,
            ..
        } = &body[index]
        else {
            index += 1;
            continue;
        };
        // Structural initialization uses the same source slot for both
        // scalar and nominal candidates. The later SAM binder still checks
        // that a nominal capture is the visible receiver of its own method.
        let capture_type = capturable_value(java_type) || matches!(java_type, JavaType::Class(_));
        if !captures.contains(name)
            || declarations.get(name) != Some(&1)
            || ({
                normalizer_feedback::expect_condition(!capture_type, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:679:78");
                false
            })
        {
            index += 1;
            continue;
        }
        let (ty, name, nullable) = (java_type.clone(), name.clone(), nullable.clone());
        let mut found = None;
        for (i, stmt) in body.iter_mut().enumerate().skip(index + 1) {
            let mut mentioned = false;
            scan(
                std::slice::from_mut(stmt),
                &mut |expression| {
                    if matches!(expression, JavaExpr::Ident(id) if id == &name) {
                        mentioned = true;
                    }
                },
                &mut |_, _| {},
            );
            if mentioned {
                found = Some(i);
                break;
            }
        }
        let at = found.ok_or_else(|| error("captured blank local is not definitely assigned"))?;
        let value = captured_initialization(
            &body[at],
            &name,
            "captured blank local is not definitely assigned",
        )?;
        body[at] = VarDecl {
            java_type: ty,
            name,
            initializer: Some(value),
            is_final: false,
            nullable,
        };
        body.remove(index);
    }
    Ok(())
}

fn captured_initialization(
    stmt: &JavaStatement,
    name: &str,
    missing_assignment: &str,
) -> Result<JavaExpr, String> {
    if let Some(value) = simple_initial_assignment(stmt, name) {
        return Ok(value.clone());
    }
    let JavaStatement::If {
        cond,
        then_block,
        else_block: Some(other),
    } = stmt
    else {
        return Err(error(missing_assignment));
    };
    if mentions(cond, name) {
        return Err(error("captured blank local is read before assignment"));
    }
    Ok(JavaExpr::Ternary {
        cond: Box::new(cond.clone()),
        then_expr: Box::new(captured_arm(then_block, name)?),
        else_expr: Box::new(captured_arm(other, name)?),
    })
}

fn captured_arm(body: &[JavaStatement], name: &str) -> Result<JavaExpr, String> {
    let missing = "captured blank local is not definitely assigned in both if arms";
    let (last, prefix) = body.split_last().ok_or_else(|| error(missing))?;
    let mut value = captured_initialization(last, name, missing)?;
    for declaration in prefix.iter().rev() {
        let JavaStatement::VarDecl {
            java_type,
            name: local,
            initializer: Some(initializer),
            ..
        } = declaration
        else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:756:14", None, None)
        };
        if ({
            normalizer_feedback::expect_condition(local == name, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:759:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(mentions(initializer, name), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:759:29");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:759:57", None, None)
        }
        if !scalar(java_type) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:762:31", None, None)
        }
        value = JavaExpr::ScopedLocalValue {
            declaration: Box::new(declaration.clone()),
            value: Box::new(value),
        };
    }
    Ok(value)
}

fn mentions(value: &JavaExpr, name: &str) -> bool {
    let mut found = false;
    let mut copy = value.clone();
    let _: Result<(), std::convert::Infallible> = walk_expr(&mut copy, &mut |e| {
        if matches!(e, JavaExpr::Ident(id) if id == name) {
            found = true;
        }
        Ok(())
    });
    found
}

fn simple_initial_assignment<'a>(stmt: &'a JavaStatement, name: &str) -> Option<&'a JavaExpr> {
    let JavaStatement::Assign {
        target: JavaExpr::Ident(target),
        value,
        is_compound: false,
    } = stmt
    else {
        return None;
    };
    (target == name && !mentions(value, name)).then_some(value)
}

/// A source reference is admitted only as the receiver of a closed, visible
/// instance call. The helper keeps the original receiver identity and closure
/// invocation path; this is not a new public function or an external port.
fn check_reference_body(
    value: &JavaExpr,
    receiver_bindings: &Names,
    known: &BTreeMap<String, JavaType>,
    result: &JavaType,
    members: &InstanceMembers,
    caller_package: &str,
) -> Result<(), String> {
    let JavaExpr::MethodCall {
        target: Some(target),
        method,
        args,
    } = value
    else {
        return Ok(());
    };
    let JavaExpr::Ident(receiver) = target.as_ref() else {
        if !receiver_bindings
            .iter()
            .all(|name| matches!(known.get(name), Some(JavaType::Class(_))))
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:817:102", None, None)
        }
        // The ordinary typed call pass checks the computed receiver path and
        // member inside the generated helper, even if it is never invoked.
        return Ok(());
    };
    let Some(JavaType::Class(owner)) = known.get(receiver) else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:824:65", None, None)
    };
    let Some(member) = members.member(owner, method, args.len()) else {
        return Err(error(
            "lambda receiver call needs a unique closed instance declaration",
        ));
    };
    // The generated helper keeps the original argument expressions and types.
    // Its ordinary instance call checks argument conversions after source linking.
    if member.package != caller_package
        || ({
            normalizer_feedback::expect_condition(!scalar_assignable(&member.returns, result), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:836:44");
            false
        })
    {
        return Err(error(
            "lambda receiver call needs a visible exact scalar signature",
        ));
    }
    Ok(())
}

fn qualified_static_call<'a>(
    value: &JavaExpr,
    members: &'a SourceMembers,
    caller_package: &str,
    shadowed: impl FnOnce(&str) -> bool,
) -> Option<&'a SourceSignature> {
    let JavaExpr::MethodCall {
        target: Some(target),
        method,
        args,
    } = value
    else {
        return None;
    };
    let JavaExpr::Ident(owner) = target.as_ref() else {
        return None;
    };
    if shadowed(owner) {
        return None;
    }
    members
        .get(&(owner.clone(), method.clone(), args.len()))
        .filter(|member| member.package == caller_package)
}

fn body_reads(expr: &JavaExpr, out: &mut Names, static_qualifier: bool) -> Result<Names, String> {
    let mut receivers = Names::new();
    if let JavaExpr::MethodCall {
        target: Some(target),
        args,
        ..
    } = expr
    {
        if !static_qualifier {
            receiver_reads(target, out, &mut receivers)?;
        }
        for arg in args {
            reads(arg, out)?;
        }
    } else {
        reads(expr, out)?;
    }
    Ok(receivers)
}

fn receiver_reads(
    expr: &JavaExpr,
    values: &mut Names,
    receivers: &mut Names,
) -> Result<(), String> {
    match expr {
        JavaExpr::Ident(name) => {
            values.insert(name.clone());
            receivers.insert(name.clone());
        }
        JavaExpr::FieldAccess { target, .. } => receiver_reads(target, values, receivers)?,
        JavaExpr::Ternary { cond, then_expr, else_expr } => {
            reads(cond, values)?;
            receiver_reads(then_expr, values, receivers)?;
            receiver_reads(else_expr, values, receivers)?;
        }
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:900:14", None, None),
    }
    Ok(())
}

fn reads(expr: &JavaExpr, out: &mut Names) -> Result<(), String> {
    use JavaExpr::*;
    match expr {
        Lit(_) => {}
        Ident(name) => {
            out.insert(name.clone());
        }
        BinOp { left, right, .. } => {
            reads(left, out)?;
            reads(right, out)?;
        }
        UnaryOp {
            op: JavaUnaryOp::Neg | JavaUnaryOp::Not,
            operand,
        } => reads(operand, out)?,
        Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            for value in [cond, then_expr, else_expr] {
                reads(value, out)?;
            }
        }
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:929:14", None, None),
    }
    Ok(())
}

fn rewrite(
    expr: &mut JavaExpr,
    callables: &Callables,
    interfaces: &LocalInterfaces,
    runtime_closures: bool,
) -> Result<(), String> {
    use JavaExpr::*;
    match expr {
        LocalLambda { .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:942:31", None, None) }
        LocalBoundMethodReference { .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:947:45", None, None) }
        Ident(name) if ({ normalizer_feedback::expect_condition(callables.contains_key(name), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:952:24"); false }) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:952:56", None, None) }
        MethodCall {
            target,
            method,
            args,
        } => {
            if let Some(Ident(name)) = target.as_deref() {
                if let Some(callable) = callables.get(name) {
                    let interface = &interfaces[&callable.interface];
                    let sam = &interface.sam;
                    let calls_sam = *method == sam.name && args.len() == sam.params.len();
                    let calls_default = interface.defaults.contains(&(method.clone(), args.len()));
                    if !(calls_sam || calls_default) {
                        return Err(error(
                            "call does not match the local closure's declared SAM",
                        ));
                    }
                    if runtime_closures || ({ normalizer_feedback::expect_condition(calls_default, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/local_lambda.rs:971:44"); false }) {
                        *expr = LinkedClosureCall {
                            name: name.clone(), member: method.clone(), args: std::mem::take(args),
                        };
                    } else {
                        *target = None;
                        *method = callable.helper.clone();
                        // Immutable lexical captures can be read after acquiring call arguments.
                        args.extend(callable.captured.iter().cloned().map(Ident));
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn scan(
    body: &mut [JavaStatement],
    visit: &mut impl FnMut(&mut JavaExpr),
    declare: &mut impl FnMut(&str, Option<&JavaType>),
) {
    let result: Result<(), std::convert::Infallible> = walk(
        body,
        &mut |expr| {
            visit(expr);
            Ok(())
        },
        declare,
    );
    match result {
        Ok(()) => (),
        Err(never) => match never {},
    }
}

/// Pre-order walk: receiver calls can be consumed before visiting their
/// children. All other expression contexts see a normal use of the name.
fn walk<E>(
    body: &mut [JavaStatement],
    visit: &mut impl FnMut(&mut JavaExpr) -> Result<(), E>,
    declare: &mut impl FnMut(&str, Option<&JavaType>),
) -> Result<(), E> {
    use JavaStatement::*;
    for stmt in body {
        match stmt {
            VarDecl {
                name,
                java_type,
                initializer,
                ..
            } => {
                declare(name, Some(java_type));
                if let Some(expr) = initializer {
                    walk_expr(expr, visit)?;
                }
            }
            Assign { target, value, .. } => {
                // Expose the native assignment's target to the write scan.
                let mut assignment = JavaExpr::Assign {
                    target: Box::new(target.clone()),
                    value: Box::new(JavaExpr::Lit(JavaLit::Null)),
                    is_compound: false,
                };
                visit(&mut assignment)?;
                walk_expr(target, visit)?;
                walk_expr(value, visit)?;
            }
            ThisConstructor(args) | SuperConstructor(args) => {
                for arg in args {
                    walk_expr(arg, visit)?;
                }
            }
            ExprStmt(expr) | Throw(expr) | Return(Some(expr)) => walk_expr(expr, visit)?,
            If {
                cond,
                then_block,
                else_block,
            } => {
                walk_expr(cond, visit)?;
                walk(then_block, visit, declare)?;
                if let Some(body) = else_block {
                    walk(body, visit, declare)?;
                }
            }
            Switch {
                selector,
                cases,
                default,
                ..
            } => {
                walk_expr(selector, visit)?;
                for (labels, body) in cases {
                    for label in labels {
                        walk_expr(label, visit)?;
                    }
                    walk(body, visit, declare)?;
                }
                walk(default, visit, declare)?;
            }
            For {
                init,
                cond,
                update,
                body,
                ..
            } => {
                if let Some(init) = init {
                    walk(std::slice::from_mut(init.as_mut()), visit, declare)?;
                }
                if let Some(expr) = cond {
                    walk_expr(expr, visit)?;
                }
                for expr in update {
                    walk_expr(expr, visit)?;
                }
                walk(body, visit, declare)?;
            }
            While { cond, body } | DoWhile { cond, body } => {
                walk_expr(cond, visit)?;
                walk(body, visit, declare)?;
            }
            ForEach {
                var_name,
                iterable,
                body,
                ..
            } => {
                declare(var_name, None);
                walk_expr(iterable, visit)?;
                walk(body, visit, declare)?;
            }
            Try {
                resource,
                body,
                catches,
                finally_block,
            } => {
                if let Some(resource) = resource {
                    walk(std::slice::from_mut(resource.as_mut()), visit, declare)?;
                }
                walk(body, visit, declare)?;
                for clause in catches {
                    declare(&clause.var_name, None);
                    walk(&mut clause.body, visit, declare)?;
                }
                if let Some(body) = finally_block {
                    walk(body, visit, declare)?;
                }
            }
            Block(body) => walk(body, visit, declare)?,
            LocalIr(_)
            | Return(None)
            | LoopBreak
            | LoopContinue
            | SwitchBreak
            | ScopedLoopBreak
            | ScopedLoopContinue
            | ObjectSuperConstructor => {}
        }
    }
    Ok(())
}

fn walk_expr<E>(
    expr: &mut JavaExpr,
    visit: &mut impl FnMut(&mut JavaExpr) -> Result<(), E>,
) -> Result<(), E> {
    use JavaExpr::*;
    visit(expr)?;
    match expr {
        Lit(_) | Ident(_) | LocalBoundMethodReference { .. } => {}
        ScopedLocalValue { declaration, value } => {
            walk(
                std::slice::from_mut(declaration.as_mut()),
                visit,
                &mut |_, _| {},
            )?;
            walk_expr(value, visit)?;
        }
        LocalLambda { body, .. } => match body {
            LocalLambdaBody::Expression(value) => walk_expr(value, visit)?,
            LocalLambdaBody::Block(statements) => walk(statements, visit, &mut |_, _| {})?,
        },
        FieldAccess { target: value, .. }
        | UnaryOp { operand: value, .. }
        | InstanceOf { value, .. }
        | Cast { operand: value, .. }
        | ArrayAllocation { length: value, .. } => walk_expr(value, visit)?,
        SizedArrayAllocation { dimensions, .. } => {
            for dimension in dimensions {
                walk_expr(dimension, visit)?;
            }
        }
        MethodCall { target, args, .. } => {
            if let Some(receiver) = target {
                walk_expr(receiver, visit)?;
            }
            for arg in args {
                walk_expr(arg, visit)?;
            }
        }
        New { args: elements, .. }
        | ArrayInitializer { elements, .. }
        | LinkedClosure {
            captures: elements, ..
        }
        | LinkedClosureCall { args: elements, .. } => {
            for value in elements {
                walk_expr(value, visit)?;
            }
        }
        Assign {
            target: left,
            value: right,
            ..
        }
        | BinOp { left, right, .. }
        | ArrayAccess {
            target: left,
            index: right,
        } => {
            walk_expr(left, visit)?;
            walk_expr(right, visit)?;
        }
        Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            for expr in [cond, then_expr, else_expr] {
                walk_expr(expr, visit)?;
            }
        }
    }
    Ok(())
}
