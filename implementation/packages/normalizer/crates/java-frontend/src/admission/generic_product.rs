//! A closed family of source-owned, immutable, generic products. The constructor
//! proof maps real source parameters to declared fields; actual type arguments
//! supply their types. Nothing is inferred from a class or field name.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_ir::exception_catalog::builtin_unchecked_exception;
use simulator_parser::{JavaClass, JavaExpr as E, JavaProgram, JavaStatement as S, JavaType};

#[derive(Debug)]
enum ArgumentType<'a> {
    Parameter(usize),
    Integral(&'a JavaType),
}

#[derive(Debug)]
pub(crate) struct Product<'a> {
    class: &'a JavaClass,
    field_from_argument: Vec<(&'a str, usize)>,
    argument_types: Vec<ArgumentType<'a>>,
}

pub(crate) fn prove(class: &JavaClass) -> Option<Product<'_>> {
    let parameters = class.type_parameters();
    if ({ let condition = ({ let condition = parameters.is_empty()
        || class.is_interface(); if !condition { normalizer_feedback::expect_condition((class.supertype().is_some()), false, "unobserved condition R45"); } condition })
        || !class.interfaces().is_empty(); if !condition { normalizer_feedback::expect_condition((!class.static_initializers().is_empty()), false, "unobserved condition R47"); } condition })
        || !class.annotations().is_empty()
        || !class.instance_initializers().is_empty()
    {
        return None;
    }
    let mut constructors = class.methods().iter().filter(|method| method.is_constructor());
    let Some(constructor) = constructors.next() else {
        // A fieldless class with an implicit constructor has no payload to
        // specialize. Its method bodies are still checked by admission.
        return (class.fields().is_empty()
            && class.record_static_fields().is_empty()
            && class.static_initializers().is_empty()
            && !class.is_abstract())
        .then_some(Product {
            class,
            field_from_argument: Vec::new(),
            argument_types: Vec::new(),
        });
    };
    if constructors.next().is_some()
        || !constructor.throws().iter().all(|ty| builtin_unchecked_exception(ty))
        || !constructor.annotations().is_empty()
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
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let mut field_from_argument = Vec::new();
    for statement in constructor.body()? {
        let S::Assign {
            target: E::FieldAccess { target, field },
            value: E::Ident(argument),
            is_compound: false,
        } = statement
        else {
            return None;
        };
        let E::Ident(receiver) = target.as_ref() else {
            raise(Unexpected, "unobserved condition R49", None, None);
        };
        normalizer_feedback::expect_condition(receiver == "this", true, "unobserved condition R51");
        if field_from_argument.iter().any(|(prior, _)| *prior == field.as_str()) {
            return None;
        }
        let (index, _) = constructor
            .params()
            .iter()
            .enumerate()
            .find(|(_, (_, name))| name == argument)?;
        let field = class
            .fields()
            .iter()
            .find(|declaration| declaration.name() == field)?;
        if field.is_static()
            || !field.is_final()
            || field.has_initializer()
            || !field.annotations().is_empty()
            || field.java_type() != &constructor.params()[index].0
        {
            return None;
        }
        field_from_argument.push((field.name(), index));
    }
    if field_from_argument.len() != class.fields().len() {
        return None;
    }
    Some(Product {
        class,
        field_from_argument,
        argument_types,
    })
}

impl Product<'_> {
    pub(super) fn argument_type<'a>(
        &'a self, index: usize, arguments: &'a [JavaType],
    ) -> Option<&'a JavaType> {
        match self.argument_types.get(index)? {
            ArgumentType::Parameter(slot) => arguments.get(*slot),
            ArgumentType::Integral(ty) => Some(ty),
        }
    }
}

#[derive(Debug)]
pub(crate) struct InstantiatedProduct<'program, 'arguments> {
    proof: Product<'program>,
    arguments: &'arguments [JavaType],
}

pub(crate) fn instantiated<'program, 'arguments>(
    program: &'program JavaProgram,
    ty: &'arguments JavaType,
) -> Option<InstantiatedProduct<'program, 'arguments>> {
    let JavaType::Generic(name, args) = ty else {
        return None;
    };
    let class = program.find_class(name)?;
    if args.len() != class.type_parameters().len()
        || !args.iter().all(|arg| {
            matches!(arg, JavaType::Class(name)
            if name == "java.lang.String" || name == "String" && program.find_class(name).is_none())
        })
    {
        return None;
    }
    Some(InstantiatedProduct {
        proof: prove(class)?,
        arguments: args,
    })
}

/// Infer only the exact source product already modeled by this module.
/// A target can constrain all slots; otherwise every slot needs an exact
/// platform String actual, not merely a null or an unknown value.
pub(super) fn infer_text_diamond(
    program: &JavaProgram,
    owner: &str,
    target: Option<&JavaType>,
    exact_text_actuals: &[bool],
) -> Option<JavaType> {
    let class = program.find_class(owner)?;
    let proof = prove(class)?;
    if proof.argument_types.len() != exact_text_actuals.len() {
        return None;
    }
    if let Some(target) = target {
        if instantiated(program, target).is_some_and(|target| target.name() == class.full_name()) {
            return Some(target.clone());
        } else { raise(Unexpected, "coverage blind spot: java-frontend/src/admission/generic_product.rs:143:12", None, None) }
    }
    let mut constrained = vec![false; class.type_parameters().len()];
    for (formal, &exact) in proof.argument_types.iter().zip(exact_text_actuals) {
        if let ArgumentType::Parameter(slot) = formal {
            constrained[*slot] |= exact;
        }
    }
    constrained.iter().all(|exact| *exact).then(|| {
        JavaType::Generic(
            class.full_name(),
            vec![JavaType::Class("java.lang.String".into()); constrained.len()],
        )
    })
}

pub(crate) fn same_instantiation(program: &JavaProgram, a: &JavaType, b: &JavaType) -> bool {
    let (Some(a), Some(b)) = (instantiated(program, a), instantiated(program, b)) else {
        return false;
    };
    // All presently admitted arguments resolve to the one java.lang.String
    // value type, including an unshadowed short spelling.
    a.name() == b.name()
}

impl<'program> InstantiatedProduct<'program, '_> {
    pub(crate) fn name(&self) -> String {
        self.proof.class.full_name()
    }

    pub(crate) fn bindings(&self) -> &[(&'program str, usize)] {
        &self.proof.field_from_argument
    }

    pub(crate) fn arity(&self) -> usize {
        self.proof.argument_types.len()
    }

    pub(crate) fn argument_type(&self, index: usize) -> Option<&JavaType> {
        self.proof.argument_type(index, self.arguments)
    }

    pub(super) fn component_type(&self, member: &str, arity: usize) -> Option<JavaType> {
        if !super::implicit_record_accessor(self.proof.class, member, arity) {
            return None;
        }
        self.field_type(member)
    }

    pub(crate) fn field_type(&self, field: &str) -> Option<JavaType> {
        let (_, index) = self
            .proof
            .field_from_argument
            .iter()
            .find(|(name, _)| *name == field)?;
        self.argument_type(*index).cloned()
    }
}
