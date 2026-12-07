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
}

#[derive(Debug)]
pub(crate) struct Product<'a> {
    class: &'a JavaClass,
    fields: Vec<(&'a str, FieldInitializer)>,
    argument_types: Vec<ArgumentType<'a>>,
    needs_static_receiver: bool,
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
        && matches!(field.java_type(), JavaType::Class(name) if *name == class.full_name())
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
        || !class.annotations().is_empty()
        || ({
            normalizer_feedback::expect_condition(!class.instance_initializers().is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:100:12");
            false
        })
    {
        return None;
    }
    let mut constructors = class
        .methods()
        .iter()
        .filter(|method| method.is_constructor());
    let Some(constructor) = constructors.next() else {
        // An implicit constructor with no instance fields has no payload
        // to specialize. Admission still checks the method bodies and startup.
        return (class.fields().iter().all(|field| field.is_static()) && !class.is_abstract())
            .then_some(Product {
                class,
                fields: Vec::new(),
                argument_types: Vec::new(),
                needs_static_receiver: false,
            });
    };
    if ({
        normalizer_feedback::expect_condition(constructors.next().is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:116:8");
        false
    }) || ({
        normalizer_feedback::expect_condition(!constructor.throws().iter().all(|ty| builtin_unchecked_exception(ty)), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:117:12");
        false
    }) || !constructor.annotations().is_empty()
    {
        return None;
    }
    // The Java parser has already bound distinct, non-reserved parameters.
    if !constructor
        .params()
        .iter()
        .all(|(_, name)| constructor.param_annotations(name).is_empty())
    {
        return None;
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
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:141:18", None, None),
        })
        .collect::<Option<Vec<_>>>()?;
    let statements = match constructor.body()? {
        [S::SuperConstructor(_), ..] => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:145:70", None, None),
        statements => statements,
    };
    let mut fields = Vec::new();
    let mut needs_static_receiver = false;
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
        if field.is_static() || field.has_initializer() || !field.annotations().is_empty() {
            return None;
        }
        if receiver != "this" {
            if ({
                normalizer_feedback::expect_condition(field.is_final(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:167:16");
                false
            }) || ({
                normalizer_feedback::expect_condition(constructor.params().iter().any(|(_, parameter)| parameter == receiver), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:168:20");
                false
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:169:13", None, None)
            }
            let peer = class
                .fields()
                .iter()
                .find(|field| field.name() == receiver)?;
            if !blank_static_peer(class, peer) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:173:48", None, None)
            }
            // A foreign write needs the actual static receiver. Keep it out of
            // the constructor-to-field mapping used to allocate this object.
            needs_static_receiver = true;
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
    Some(Product {
        class,
        fields,
        argument_types,
        needs_static_receiver,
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
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:213:5", None, None)
    }
    let (key, constructor) = super::constructor_for_arity(parent, 0)?;
    (({ normalizer_feedback::expect_condition(super::instance_member_visible(child, parent, constructor), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:217:6"); true })
        && constructor
            .throws()
            .iter()
            .all(|name| builtin_unchecked_exception(name)))
    .then_some(Some(key))
}

impl Product<'_> {
    pub(super) fn constructor_arity(&self) -> usize {
        self.argument_types.len()
    }

    pub(super) fn needs_static_receiver(&self) -> bool {
        self.needs_static_receiver
    }

    pub(super) fn argument_type<'a>(
        &'a self,
        index: usize,
        arguments: &'a [JavaType],
    ) -> Option<&'a JavaType> {
        match self.argument_types.get(index)? {
            ArgumentType::Parameter(slot) => arguments.get(*slot),
            ArgumentType::Integral(ty) => Some(ty),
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
    ({ normalizer_feedback::expect_condition(actual == formal, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:265:5"); true })
        || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:266:12", None, None)
        || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:267:12", None, None)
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
    if proof.argument_types.len() != actuals.len() {
        return None;
    }
    if let Some(target @ JavaType::Generic(..)) = target {
        let target = instantiated(program, target)?;
        return (target.name() == class.full_name()).then(|| target.source_type());
    }
    let mut slots = vec![None::<JavaType>; class.type_parameters().len()];
    for (formal, actual) in proof.argument_types.iter().zip(actuals) {
        if let (ArgumentType::Parameter(slot), Some(actual)) = (formal, actual) {
            let slot = &mut slots[*slot];
            if let Some(prior) = slot {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/generic_product.rs:327:39", None, None)
            }
            *slot = Some(actual.clone());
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

    pub(crate) fn needs_static_receiver(&self) -> bool {
        self.proof.needs_static_receiver()
    }

    pub(crate) fn fields(&self) -> &[(&'program str, FieldInitializer)] {
        &self.proof.fields
    }

    pub(crate) fn arity(&self) -> usize {
        self.proof.argument_types.len()
    }

    pub(crate) fn argument_type(&self, index: usize) -> Option<&JavaType> {
        self.proof.argument_type(index, &self.arguments)
    }

    pub(super) fn component_type(&self, member: &str, arity: usize) -> Option<JavaType> {
        if !super::implicit_record_accessor(self.proof.class, member, arity) {
            return None;
        }
        self.field_type(member)
    }

    pub(crate) fn field_type(&self, field: &str) -> Option<JavaType> {
        let (_, initializer) = self.proof.fields.iter().find(|(name, _)| *name == field)?;
        let index = match initializer {
            FieldInitializer::Argument(index)
            | FieldInitializer::IfNull {
                when_null: index, ..
            } => *index,
        };
        self.argument_type(index).cloned()
    }
}
