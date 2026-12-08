//! A closed family of source-owned generic products. The constructor
//! proof maps real source parameters to declared fields; actual type arguments
//! supply their types. Nothing is inferred from a class or field name.
use normalizer_ir::exception_catalog::builtin_unchecked_exception;
use simulator_parser::ast::JavaField;
use simulator_parser::{
    JavaBinOp, JavaClass, JavaExpr as E, JavaLit, JavaMethod, JavaProgram, JavaStatement as S,
    JavaType,
};

#[derive(Debug)]
enum ArgumentType<'a> {
    Parameter(usize),
    Integral(&'a JavaType),
    Peer,
}

#[derive(Debug)]
pub(crate) struct Product<'a> {
    class: &'a JavaClass,
    constructors: Vec<ProductConstructor<'a>>,
}

#[derive(Debug)]
struct ProductConstructor<'a> {
    fields: Vec<(&'a str, FieldInitializer)>,
    argument_types: Vec<ArgumentType<'a>>,
    needs_receiver_execution: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FieldInitializer {
    Argument(usize),
    IfNull {
        tested: usize,
        when_null: usize,
        otherwise: usize,
    },
}

fn field_initializer(
    value: &E,
    parameters: &[(JavaType, String)],
    field_type: &JavaType,
) -> Option<FieldInitializer> {
    let argument = |value: &E| {
        let E::Ident(name) = value else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:40:41", None, None)
        };
        parameters
            .iter()
            .position(|(ty, parameter)| name == parameter && ty == field_type)
    };
    let E::Ternary {
        cond,
        then_expr,
        else_expr,
    } = value
    else {
        return argument(value).map(FieldInitializer::Argument);
    };
    let E::BinOp {
        op: op @ (JavaBinOp::Eq | JavaBinOp::Ne),
        left,
        right,
    } = cond.as_ref()
    else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:58:10", None, None)
    };
    let name = match (left.as_ref(), right.as_ref()) {
        (E::Ident(name), E::Lit(JavaLit::Null)) | (E::Lit(JavaLit::Null), E::Ident(name)) => name,
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:63:14", None, None),
    };
    let tested = parameters
        .iter()
        .position(|(ty, parameter)| ({ normalizer_feedback::expect_condition(name == parameter, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:67:37"); true }) && matches!(ty, JavaType::Class(_)))?;
    let yes = argument(then_expr)?;
    let no = argument(else_expr)?;
    let (when_null, otherwise) = if *op == JavaBinOp::Eq {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:70:58", None, None)
    } else {
        (no, yes)
    };
    Some(FieldInitializer::IfNull {
        tested,
        when_null,
        otherwise,
    })
}

pub(crate) fn blank_static_peer(class: &JavaClass, field: &JavaField) -> bool {
    !class.type_parameters().is_empty()
        && field.is_static()
        && ({
            normalizer_feedback::expect_condition(!field.is_final(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:85:12");
            true
        })
        && ({
            normalizer_feedback::expect_condition(!field.has_initializer(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:86:12");
            true
        })
        && ({
            normalizer_feedback::expect_condition(field.annotations().is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:87:12");
            true
        })
        && matches!(field.java_type(), JavaType::Class(name) if ({ if *name == class.full_name() { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN generic_product:106:65:106:91:T", None, None) } else { false } }))
}

pub(crate) fn prove(class: &JavaClass) -> Option<Product<'_>> {
    let parameters = class.type_parameters();
    if parameters.is_empty()
        || class.is_interface()
        || ({
            normalizer_feedback::expect_condition(class
            .interfaces()
            .iter()
            .any(|name| !class.interface_arguments(name).is_empty()), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:95:12");
            false
        })
        || ({
            if !class.annotations().is_empty() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB generic_product:120:12:120:43:T",
                    None,
                    None,
                )
            } else {
                false
            }
        })
        || ({
            normalizer_feedback::expect_condition(!class.instance_initializers().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:100:12");
            false
        })
    {
        return None;
    }
    let mut constructors = Vec::new();
    for method in class
        .methods()
        .iter()
        .filter(|method| method.is_constructor())
    {
        let next = prove_constructor(class, method)?;
        if constructors.iter().any(|known: &ProductConstructor<'_>| {
            known.argument_types.len() == next.argument_types.len()
        }) {
            // This product family has a single source constructor for each
            // supported arity. Do not guess at same-arity overload resolution.
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "generic product has multiple source constructors for one arity",
                None,
                None,
            );
        }
        constructors.push(next);
    }
    if constructors.is_empty() {
        if !class.fields().iter().all(|field| field.is_static()) || class.is_abstract() {
            return None;
        }
        constructors.push(ProductConstructor {
            fields: Vec::new(),
            argument_types: Vec::new(),
            needs_receiver_execution: false,
        });
    }
    Some(Product {
        class,
        constructors,
    })
}

fn prove_constructor<'a>(
    class: &'a JavaClass,
    constructor: &'a JavaMethod,
) -> Option<ProductConstructor<'a>> {
    let parameters = class.type_parameters();
    if ({
        normalizer_feedback::expect_condition(
        !constructor.throws().iter().all(|ty| builtin_unchecked_exception(ty)), false,
        "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:117:12");
        false
    }) || ({
        if !constructor.annotations().is_empty() {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFB generic_product:170:11:170:48:T",
                None,
                None,
            )
        } else {
            false
        }
    }) {
        normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "generic product constructor uses unsupported annotations or modifiers",
            None,
            None,
        );
    }
    // The Java parser has already bound distinct, non-reserved parameters.
    if !constructor
        .params()
        .iter()
        .all(|(_, name)| constructor.param_annotations(name).is_empty())
    {
        normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "generic product constructor has annotated parameters",
            None,
            None,
        );
    }
    let argument_types = constructor
        .params()
        .iter()
        .map(|(ty, _)| match ty {
            JavaType::Class(parameter) => parameters
                .iter()
                .position(|name| name == parameter)
                .map(ArgumentType::Parameter),
            JavaType::Primitive(name) if matches!(name.as_str(), "int" | "long") => {
                Some(ArgumentType::Integral(ty))
            }
            JavaType::Generic(owner, args) if ({ if *owner == class.full_name() { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB generic_product:193:47:193:74:F", None, None) } })
                && ({ if args.iter().map(|ty| match ty { JavaType::Class(name) => Some(name), _ => None })
                    .eq(parameters.iter().map(Some)) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN generic_product:230:20:231:53:F", None, None) } }) => Some(ArgumentType::Peer),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:141:18", None, None),
        })
        .collect::<Option<Vec<_>>>()?;
    let statements = match constructor.body()? {
        [S::SuperConstructor(_), ..] => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:145:70", None, None),
        statements => statements,
    };
    let mut fields = Vec::new();
    let mut needs_receiver_execution = false;
    for statement in statements {
        let S::Assign {
            target: E::FieldAccess { target, field },
            value,
            is_compound: false,
        } = statement
        else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:156:14", None, None)
        };
        let E::Ident(receiver) = target.as_ref() else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:159:55", None, None)
        };
        let field = class
            .fields()
            .iter()
            .find(|declaration| declaration.name() == field)?;
        if field.is_static()
            || field.has_initializer()
            || ({
                if !field.annotations().is_empty() {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB generic_product:221:60:221:91:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
        {
            return None;
        }
        if receiver != "this" {
            if ({
                if field.is_final() {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB generic_product:225:16:225:32:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            }) {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "generic product assignment writes a final field through a peer",
                    None,
                    None,
                );
            }
            let is_parameter_peer =
                constructor
                    .params()
                    .iter()
                    .enumerate()
                    .any(|(index, (_, name))| {
                        name == receiver && matches!(argument_types[index], ArgumentType::Peer)
                    });
            let is_static_peer = class.fields().iter().any(|decl| {
                ({
                    if decl.name() == receiver {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB generic_product:239:29:239:52:T",
                            None,
                            None,
                        )
                    } else {
                        false
                    }
                }) && normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFE java-blank-static-peer",
                    None,
                    None,
                )
            });
            if !(({
                if is_parameter_peer {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN generic_product:316:18:316:35:F",
                        None,
                        None,
                    )
                }
            }) || ({
                if ({
                    if is_static_peer {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFN generic_product:329:24:329:38:T",
                            None,
                            None,
                        )
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFN generic_product:318:24:318:38:F",
                            None,
                            None,
                        )
                    }
                }) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB generic_product:240:39:240:53:T",
                        None,
                        None,
                    )
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN generic_product:325:28:327:22:L",
                        None,
                        None,
                    )
                }
            })) {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "generic product assignment receiver is not a known peer",
                    None,
                    None,
                );
            }
            field_initializer(value, constructor.params(), field.java_type())?;
            // Foreign writes must execute with their actual receiver and
            // remain separate from the new object's initial storage.
            needs_receiver_execution = true;
            continue;
        }
        if fields.iter().any(|(prior, _)| *prior == field.name()) {
            return None;
        }
        fields.push((
            field.name(),
            field_initializer(value, constructor.params(), field.java_type())?,
        ));
    }
    if fields.len()
        != class
            .fields()
            .iter()
            .filter(|field| !field.is_static())
            .count()
    {
        return None;
    }
    Some(ProductConstructor {
        fields,
        argument_types,
        needs_receiver_execution,
    })
}

/// A source-owned superclass with no declared constructor has an implicit
/// empty constructor in an otherwise admitted superclass chain.
pub(crate) fn zero_argument_super(child: &JavaClass, parent: &JavaClass) -> Option<Option<String>> {
    if !parent
        .methods()
        .iter()
        .any(|method| method.is_constructor())
    {
        // With no source ancestor or initializer there is no constructor
        // body to invoke. The receiver still has all inherited default fields.
        return (({
            if parent.supertype().is_none() {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB generic_product:283:17:283:45:F",
                    None,
                    None,
                )
            }
        }) && ({
            if parent.instance_initializers().is_empty() {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB generic_product:284:16:284:57:F",
                    None,
                    None,
                )
            }
        }) && parent
            .fields()
            .iter()
            .all(|field| field.is_static() || !field.has_initializer()))
        .then_some(None);
    }
    let (key, constructor) = super::constructor_for_arity(parent, 0)?;
    (({ normalizer_feedback::expect_condition(super::instance_member_visible(child, parent, constructor), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:217:6"); true })
        && constructor
            .throws()
            .iter()
            .all(|name| builtin_unchecked_exception(name)))
    .then_some(Some(key))
}

impl<'program> Product<'program> {
    fn constructor(&self, arity: usize) -> Option<&ProductConstructor<'program>> {
        self.constructors
            .iter()
            .find(|ctor| ctor.argument_types.len() == arity)
    }

    pub(super) fn has_constructor(&self, arity: usize) -> bool {
        self.constructor(arity).is_some()
    }

    pub(super) fn only_arity(&self) -> Option<usize> {
        let [only] = self.constructors.as_slice() else {
            return None;
        };
        Some(only.argument_types.len())
    }

    pub(super) fn needs_receiver_execution(&self) -> bool {
        self.constructors
            .iter()
            .any(|ctor| ctor.needs_receiver_execution)
    }

    pub(super) fn argument_type(
        &self,
        arity: usize,
        index: usize,
        arguments: &[JavaType],
    ) -> Option<JavaType> {
        match self.constructor(arity)?.argument_types.get(index)? {
            ArgumentType::Parameter(slot) => arguments.get(*slot).cloned(),
            ArgumentType::Integral(ty) => Some((*ty).clone()),
            ArgumentType::Peer => (!arguments.is_empty())
                .then(|| JavaType::Generic(self.class.full_name(), arguments.to_vec())),
        }
    }
}

#[derive(Debug)]
pub(crate) struct InstantiatedProduct<'program> {
    proof: Product<'program>,
    arguments: Vec<JavaType>,
}

pub(super) fn reference_argument(program: &JavaProgram, ty: &JavaType) -> Option<JavaType> {
    if super::platform_string_type(program, ty) {
        return Some(JavaType::Class("java.lang.String".into()));
    }
    if super::root_object_type(program, ty) {
        return Some(JavaType::Class("java.lang.Object".into()));
    }
    if matches!(ty, JavaType::Generic(..)) {
        return instantiated(program, ty).map(|proof| proof.source_type());
    }
    let JavaType::Class(name) = ty else {
        return None;
    };
    let class = program.find_class(name)?;
    (!class.is_interface()).then(|| JavaType::Class(class.full_name()))
}

pub(super) fn argument_assignable(
    program: &JavaProgram,
    actual: &JavaType,
    formal: &JavaType,
) -> bool {
    actual == formal
        || matches!(formal, JavaType::Generic(..))
            && ({
                if assignable_to_specialization(program, actual, formal) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB generic_product:369:16:369:69:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
        || super::root_object_type(program, formal)
        || matches!((actual, formal), (JavaType::Class(actual), JavaType::Class(formal))
        if program.find_class(actual).is_some_and(|class| {
            super::source_class_chain(program, class).any(|owner| owner.full_name() == *formal)
        }))
}

pub(crate) fn instantiated<'program>(
    program: &'program JavaProgram,
    ty: &JavaType,
) -> Option<InstantiatedProduct<'program>> {
    let JavaType::Generic(name, args) = ty else {
        return None;
    };
    let class = program.find_class(name)?;
    if args.len() != class.type_parameters().len() {
        return None;
    }
    let arguments = args
        .iter()
        .map(|arg| reference_argument(program, arg))
        .collect::<Option<Vec<_>>>()?;
    Some(InstantiatedProduct {
        proof: prove(class)?,
        arguments,
    })
}

pub(crate) fn specialized_supertype<'program>(
    program: &'program JavaProgram,
    child: &JavaClass,
) -> Option<InstantiatedProduct<'program>> {
    let arguments = child.supertype_arguments();
    if arguments.is_empty() {
        return None;
    }
    let ty = JavaType::Generic(child.supertype()?.to_owned(), arguments.to_vec());
    instantiated(program, &ty)
}

/// Join unrelated source classes only when their hierarchies have no
/// interfaces or generic supertypes. The Java least upper bound is then
/// one closed source class (or Object); there is no intersection to erase.
fn closed_class_join(program: &JavaProgram, left: &JavaType, right: &JavaType) -> Option<JavaType> {
    let (JavaType::Class(left), JavaType::Class(right)) = (left, right) else {
        normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "generic product join lacks two class types",
            None,
            None,
        );
    };
    let (left, right) = (program.find_class(left)?, program.find_class(right)?);
    let closed = |class| {
        super::source_class_chain(program, class).all(|owner| {
            ({
                if !owner.is_interface() {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB generic_product:420:13:420:34:F",
                        None,
                        None,
                    )
                }
            }) && ({
                if owner.type_parameters().is_empty() {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB generic_product:421:20:421:54:F",
                        None,
                        None,
                    )
                }
            }) && ({
                if owner.interfaces().is_empty() {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB generic_product:422:20:422:49:F",
                        None,
                        None,
                    )
                }
            }) && ({
                if owner.supertype_arguments().is_empty() {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB generic_product:423:20:423:58:F",
                        None,
                        None,
                    )
                }
            }) && owner.supertype().is_none_or(|parent| {
                program.find_class(parent).is_some()
                    || super::root_object_type(program, &JavaType::Class(parent.into()))
            })
        })
    };
    if !(({
        if closed(left) {
            true
        } else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN generic_product:600:10:600:22:F",
                None,
                None,
            )
        }
    }) && ({
        if ({
            if closed(right) {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFN generic_product:637:12:637:25:F",
                    None,
                    None,
                )
            }
        }) {
            true
        } else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFB generic_product:430:26:430:39:F",
                None,
                None,
            )
        }
    })) {
        normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "generic product join lacks two closed classes",
            None,
            None,
        );
    }
    Some(JavaType::Class(
        super::common_source_class(program, left, right)
            .map_or_else(|| "java.lang.Object".into(), JavaClass::full_name),
    ))
}

/// A closed target constrains the parameters. Without one, compatible
/// reference operands constrain a slot and an unconstrained slot uses Object.
pub(super) fn infer_diamond(
    program: &JavaProgram,
    owner: &str,
    target: Option<&JavaType>,
    actuals: &[Option<JavaType>],
) -> Option<JavaType> {
    let class = program.find_class(owner)?;
    let proof = prove(class)?;
    let constructor = proof.constructor(actuals.len())?;
    if let Some(target @ JavaType::Generic(..)) = target {
        let target = instantiated(program, target)?;
        return (target.name() == class.full_name()).then(|| target.source_type());
    }
    let mut slots = vec![None::<JavaType>; class.type_parameters().len()];
    for (formal, actual) in constructor.argument_types.iter().zip(actuals) {
        let Some(actual) = actual else {
            continue;
        };
        let mut constrain = |index, candidate: &JavaType| {
            let slot: &mut Option<JavaType> = &mut slots[index];
            *slot = Some(match slot.as_ref() {
                None => candidate.clone(),
                Some(prior) if argument_assignable(program, candidate, prior) => prior.clone(),
                Some(prior) if argument_assignable(program, prior, candidate) => candidate.clone(),
                Some(prior) => closed_class_join(program, prior, candidate)?,
            });
            Some(())
        };
        match formal {
            ArgumentType::Parameter(slot) => constrain(*slot, actual)?,
            ArgumentType::Peer => {
                let peer = instantiated(program, actual)?;
                if !peer.declared_in(class) {
                    return None;
                }
                for (index, argument) in peer.arguments().iter().enumerate() {
                    constrain(index, argument)?;
                }
            }
            ArgumentType::Integral(_) => {}
        }
    }
    let arguments = slots
        .into_iter()
        .map(|slot| slot.unwrap_or_else(|| JavaType::Class("java.lang.Object".into())))
        .collect();
    Some(JavaType::Generic(class.full_name(), arguments))
}

pub(crate) fn assignable_to_specialization(
    program: &JavaProgram,
    source: &JavaType,
    target: &JavaType,
) -> bool {
    if same_instantiation(program, source, target) {
        return true;
    }
    let JavaType::Class(source) = source else {
        return false;
    };
    let Some(class) = program.find_class(source) else {
        return false;
    };
    super::source_class_chain(program, class).any(|child| {
        specialized_supertype(program, child)
            .is_some_and(|parent| same_instantiation(program, &parent.source_type(), target))
    })
}

pub(crate) fn same_instantiation(program: &JavaProgram, a: &JavaType, b: &JavaType) -> bool {
    let (Some(a), Some(b)) = (instantiated(program, a), instantiated(program, b)) else {
        return false;
    };
    a.same_specialization(&b)
}

impl<'program> InstantiatedProduct<'program> {
    pub(crate) fn name(&self) -> String {
        self.proof.class.full_name()
    }

    pub(crate) fn declared_in(&self, class: &JavaClass) -> bool {
        std::ptr::eq(self.proof.class, class)
    }

    pub(crate) fn same_specialization(&self, other: &Self) -> bool {
        self.declared_in(other.proof.class) && self.arguments == other.arguments
    }

    pub(crate) fn arguments(&self) -> &[JavaType] {
        &self.arguments
    }

    pub(crate) fn source_type(&self) -> JavaType {
        JavaType::Generic(self.name(), self.arguments.clone())
    }

    pub(super) fn declares(&self, method: &JavaMethod) -> bool {
        self.proof
            .class
            .methods()
            .iter()
            .any(|declared| std::ptr::eq(declared, method))
    }

    pub(crate) fn type_argument(&self, ty: &JavaType) -> Option<&JavaType> {
        let JavaType::Class(name) = ty else {
            return None;
        };
        let slot = self
            .proof
            .class
            .type_parameters()
            .iter()
            .position(|param| param == name)?;
        self.arguments.get(slot)
    }

    pub(crate) fn needs_receiver_execution(&self, arity: usize) -> bool {
        self.proof
            .constructor(arity)
            .is_some_and(|ctor| ctor.needs_receiver_execution)
    }

    pub(crate) fn fields(&self, arity: usize) -> Option<&[(&'program str, FieldInitializer)]> {
        Some(&self.proof.constructor(arity)?.fields)
    }

    pub(crate) fn has_constructor(&self, arity: usize) -> bool {
        self.proof.has_constructor(arity)
    }

    pub(crate) fn argument_type(&self, arity: usize, index: usize) -> Option<JavaType> {
        self.proof.argument_type(arity, index, &self.arguments)
    }

    pub(crate) fn substitute(&self, ty: &JavaType) -> Option<JavaType> {
        if let Some(bound) = self.type_argument(ty) {
            return Some(bound.clone());
        }
        let JavaType::Generic(owner, types) = ty else {
            return None;
        };
        let mut changed = false;
        let arguments = types
            .iter()
            .map(|arg| {
                if let Some(bound) = self.substitute(arg) {
                    changed = true;
                    bound
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB generic_product:588:24:588:35:F",
                        None,
                        None,
                    )
                }
            })
            .collect();
        changed.then(|| JavaType::Generic(owner.clone(), arguments))
    }

    pub(super) fn component_type(&self, member: &str, arity: usize) -> Option<JavaType> {
        if !super::implicit_record_accessor(self.proof.class, member, arity) {
            return None;
        }
        self.field_type(member)
    }

    pub(crate) fn field_type_in(&self, program: &JavaProgram, field: &str) -> Option<JavaType> {
        let (owner, member) = super::source_field(program, self.proof.class, field)?;
        if ({
            if member.is_static() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB generic_product:608:12:608:30:T",
                    None,
                    None,
                )
            } else {
                false
            }
        }) {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "generic product field lookup selected static storage",
                None,
                None,
            );
        }
        if owner.full_name() == self.proof.class.full_name() {
            self.field_type(field)
        } else if ({
            if owner.type_parameters().is_empty() {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB generic_product:613:19:613:53:F",
                    None,
                    None,
                )
            }
        }) {
            // A non-generic ancestor's type belongs to that declaration.
            // Never apply the receiver's type-argument names to its fields.
            Some(member.java_type().clone())
        } else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN generic_product:837:16:839:10:L",
                None,
                None,
            )
        }
    }

    pub(crate) fn field_type(&self, field: &str) -> Option<JavaType> {
        let ty = self
            .proof
            .class
            .fields()
            .iter()
            .find(|decl| decl.name() == field && !decl.is_static())?
            .java_type();
        Some(self.substitute(ty).unwrap_or_else(|| ty.clone()))
    }
}
