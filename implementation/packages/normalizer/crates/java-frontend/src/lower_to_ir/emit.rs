//! Transitional Java front end for closed scalar functions and simple bound receivers.
//! This pass only reads declarations and emits the common execution nodes.
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
mod expression_to_ir;
mod statement_to_ir;
use super::*;
use crate::admission::BoxedScalar;
use normalizer_ir::carrier::{AdmittedConstant, CallPart, PrimitiveArrayComponent};
use normalizer_ir::executable::{Parameter as IrParameter, Signature};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Domain {
    Unit,
    Integer,
    Bool,
    Boxed(BoxedScalar),
    Text,
    NullableText,
    NullableDecimal,
    Decimal,
    NativeDecimal,
    Date,
    Array,
    NonIntArray(PrimitiveArrayComponent),
    NestedArray(crate::admission::IntegralSource),
    NestedTextArray,
    RecordArray(usize),
    ReferenceArrayView,
    TextArray,
    Object(usize),
    Interface(usize),
    OpenInterface(usize),
    SpecializedInterface(usize, usize),
    NullReference,
    WideValue,
    KnownWideReference,
    Rows(usize),
    OrderedRow(usize),
    ProjectedRecord(usize),
    GenericProduct(GenericLayout),
    LocalTextMap,
}

impl Domain {
    fn integral_array_nominal(self) -> Option<&'static str> {
        Some(match self.integral_array_component()? {
            PrimitiveArrayComponent::Byte => "byte[]",
            PrimitiveArrayComponent::Short => "short[]",
            PrimitiveArrayComponent::Char => "char[]",
            PrimitiveArrayComponent::Int => "int[]",
            PrimitiveArrayComponent::Long => "long[]",
        })
    }

    fn integral_array_component(self) -> Option<PrimitiveArrayComponent> {
        match self {
            Self::Array => Some(PrimitiveArrayComponent::Int),
            Self::NonIntArray(component) => Some(component),
            _ => None,
        }
    }

    fn declared(ty: &JavaType, program: &JavaProgram) -> Option<Self> {
        if crate::admission::text_array(program, ty) {
            return Some(Self::TextArray);
        }
        if let JavaType::Array(item) = ty {
            use crate::admission::IntegralSource as I;
            use PrimitiveArrayComponent as C;
            let (scalar, nested) = match item.as_ref() {
                JavaType::Array(element) => (element.as_ref(), true),
                scalar => (scalar, false),
            };
            if let Some(component) = crate::admission::integral_source(scalar) {
                if nested {
                    return Some(Self::NestedArray(component));
                }
                return Some(match component {
                    I::Int => Self::Array,
                    I::Byte => Self::NonIntArray(C::Byte),
                    I::Short => Self::NonIntArray(C::Short),
                    I::Char => Self::NonIntArray(C::Char),
                    I::Long => Self::NonIntArray(C::Long),
                });
            }
        }
        match ty {
            JavaType::Void => Some(Self::Unit),
            t if crate::admission::integral(t) => Some(Self::Integer),
            JavaType::Primitive(name) if name == "boolean" => Some(Self::Bool),
            t if crate::admission::text_matrix(program, t) => Some(Self::NestedTextArray),
            t if crate::admission::root_object_type(program, t) => Some(Self::WideValue),
            t if crate::admission::platform_string_type(program, t) => Some(Self::Text),
            t if crate::admission::exact_decimal_type(t) => Some(Self::Decimal),
            t if crate::admission::calendar_date_type(t) => Some(Self::Date),
            t if crate::admission::native_decimal_type(t) => Some(Self::NativeDecimal),
            t => crate::admission::boxed_scalar(t).map(Self::Boxed),
        }
    }

    fn primitive_operand(self) -> Self {
        match self {
            Self::Boxed(BoxedScalar::Boolean) => Self::Bool,
            Self::Boxed(BoxedScalar::Integer) => Self::Integer,
            other => other,
        }
    }

    fn unbox(self, value: Node) -> (Self, Node) {
        match self {
            Self::Boxed(scalar) => (
                self.primitive_operand(),
                Node::UnboxScalar {
                    value: Box::new(value),
                    scalar,
                },
            ),
            other => (other, value),
        }
    }

    fn wire(self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::Integer => "number",
            Self::Bool => "bool",
            Self::Text | Self::NullableText => "text?",
            Self::Decimal | Self::NativeDecimal => "decimal",
            Self::Date => "date",
            Self::Array | Self::NonIntArray(_) => "seq<number>",
            Self::NestedArray(_) => "seq<seq<number>>",
            Self::NestedTextArray => "seq<seq<text?>>",
            Self::RecordArray(_) | Self::ReferenceArrayView => "seq<ref?>",
            Self::TextArray => "seq<text?>",
            Self::Object(_)
            | Self::Interface(_)
            | Self::SpecializedInterface(_, _)
            | Self::NullReference
            | Self::OrderedRow(_)
            | Self::GenericProduct(_) => "ref?",
            Self::ProjectedRecord(_) => {
                normalizer_feedback::unreachable!("external record is a typed local projection")
            }
            // Rows and local text maps stay inside local relation lowering and
            // never reach a serialized signature or field type.
            Self::Rows(_)
            | Self::LocalTextMap
            | Self::WideValue
            | Self::NullableDecimal
            | Self::Boxed(_)
            | Self::KnownWideReference
            | Self::OpenInterface(_) => "unknown",
        }
    }

    fn public(self) -> &'static str {
        match self {
            Self::Unit => "void",
            Self::Text => "text",
            Self::NullableText => "text?",
            Self::Decimal | Self::NativeDecimal => "number",
            Self::Array | Self::NonIntArray(_) => "number[]",
            Self::NestedArray(_) => "number[][]",
            Self::NestedTextArray => "text[][]",
            _ => self.wire(),
        }
    }

    fn ty(self) -> Ty {
        match self {
            Self::Unit => Ty::Unit,
            Self::Integer => Ty::Integer,
            Self::Bool => Ty::Bool,
            Self::Text | Self::NullableText => Ty::Text,
            Self::Decimal | Self::NativeDecimal => Ty::Decimal,
            Self::Date => Ty::CalendarDate,
            Self::Array | Self::NonIntArray(_) => Ty::Seq(Box::new(Ty::Integer)),
            Self::TextArray => Ty::Seq(Box::new(Ty::Text)),
            Self::Object(_)
            | Self::Interface(_)
            | Self::SpecializedInterface(_, _)
            | Self::NullReference
            | Self::OrderedRow(_)
            | Self::GenericProduct(_) => Ty::Ref,
            Self::ProjectedRecord(_) => {
                normalizer_feedback::unreachable!("external record retains its contract layout")
            }
            // Array, relation and map domains are local lowering artefacts; a
            // serialized value never carries them at these call sites.
            Self::NestedArray(_)
            | Self::NestedTextArray
            | Self::RecordArray(_)
            | Self::ReferenceArrayView
            | Self::Rows(_)
            | Self::LocalTextMap
            | Self::WideValue
            | Self::NullableDecimal
            | Self::Boxed(_)
            | Self::KnownWideReference
            | Self::OpenInterface(_) => Ty::UnknownInput,
        }
    }
}

fn enum_member_reference(owner: &str, name: &str) -> Node {
    Node::AssemblyReference {
        identity: format!("{owner}#{name}"),
        nominal: owner.into(),
        fields: BTreeMap::new(),
    }
}

fn unit_return() -> Action {
    Action::Return {
        value: Node::Const(b::lit_null().admit(Ty::Unit)),
    }
}

struct BoundAssembly {
    domain: Domain,
    identity: String,
    nominal: String,
    fields: BTreeMap<String, Node>,
}

type Scope = BTreeMap<String, Domain>;

#[derive(Clone, Copy, PartialEq, Eq)]
struct GenericLayout {
    class: usize,
    specialization: usize,
}

#[derive(Clone, Copy)]
enum ReceiverLayout {
    Object(usize),
    Receipt(usize),
    GenericProduct(GenericLayout),
    LocalSam(usize),
}

impl ReceiverLayout {
    fn layout(self) -> usize {
        match self {
            Self::Object(layout) | Self::Receipt(layout) | Self::LocalSam(layout) => layout,
            Self::GenericProduct(layout) => layout.class,
        }
    }

    fn domain(self) -> Domain {
        match self {
            Self::Object(layout) => Domain::Object(layout),
            Self::Receipt(layout) => Domain::ProjectedRecord(layout),
            Self::GenericProduct(layout) => Domain::GenericProduct(layout),
            Self::LocalSam(layout) => Domain::Interface(layout),
        }
    }

    fn invoke(self, function: String, args: Vec<Node>) -> Node {
        match self {
            Self::Object(_) | Self::GenericProduct(_) => Node::InvokeObject { function, args },
            // The closure linker permits rebinding only from another proved
            // closure. Its receiver is an acquired non-null reference.
            Self::Receipt(_) | Self::LocalSam(_) => Node::Invoke { function, args },
        }
    }
}

struct Lowering<'a> {
    program: &'a JavaProgram,
    evidence: &'a Evidence<'a>,
    rejection: &'a std::cell::RefCell<Option<String>>,
    owner: &'a simulator_parser::JavaClass,
    entry_target: &'a str,
    entry_locator: &'a str,
    entry_owner: String,
    assembly: BTreeMap<String, BoundAssembly>,
    assembled_scalars: BTreeMap<String, (Domain, Node)>,
    generic_products:
        std::cell::RefCell<Vec<crate::admission::generic_product::InstantiatedProduct<'a>>>,
    instance: bool,
    receiver_layout: Option<ReceiverLayout>,
    state_domains: Scope,
    public_receiver: Option<String>,
    initializing_static: Option<&'a simulator_parser::JavaClass>,
    port_arguments: BTreeMap<String, usize>,
    used_ports: BTreeMap<String, PortUse>,
    wrapper_receiver: Option<String>,
    next_scoped_slot: usize,
    source: &'a str,
    root: &'a Path,
    visiting: BTreeMap<String, Domain>,
    functions: BTreeMap<String, Function>,
}

pub(super) struct Evidence<'a> {
    pub(super) static_constants: crate::admission::static_constants::StaticConstants,
    pub(super) call_site_bindings: crate::admission::CallSiteBindings,
    pub(super) product_constructor_bindings: crate::admission::ProductConstructorBindings,
    pub(super) ports: BTreeMap<String, crate::admission::source_ports::SourcePort>,
    pub(super) exception_bindings: crate::admission::ExceptionBindings,
    pub(super) nullable_parameters: BTreeSet<String>,
    pub(super) exception_parents: &'a BTreeMap<String, String>,
}

fn eager_boolean(op: B, left: Box<Node>, right: Box<Node>) -> Option<Node> {
    use normalizer_ir::carrier::EagerBooleanOperator as Op;
    let operator = match op {
        B::EagerAnd => Op::And,
        B::EagerOr => Op::Or,
        B::EagerXor => Op::Xor,
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:308:14", None, None),
    };
    Some(Node::EagerBoolean {
        operator,
        left,
        right,
    })
}

fn exact_integer_arithmetic(op: B, left: Box<Node>, right: Box<Node>) -> Option<Node> {
    Some(match op {
        B::Add => Node::Add { left, right },
        B::Sub => Node::Sub { left, right },
        B::Mul => Node::Mul { left, right },
        B::Div | B::Mod => Node::IntegerQuotient {
            left,
            right,
            remainder: op == B::Mod,
            zero_exception: "java.lang.ArithmeticException".into(),
        },
        _ => normalizer_feedback::unreachable!(
            "only arithmetic operators reach exact_integer_arithmetic"
        ),
    })
}

fn exact_decimal_operation(op: B, left: Box<Node>, right: Box<Node>) -> (Domain, Node) {
    use ExactDecimalOperator as O;
    let operator = match op {
        B::Add => O::Add,
        B::Sub => O::Sub,
        B::Mul => O::Mul,
        B::Div => {
            return (
                Domain::NativeDecimal,
                Node::ExactDecimalQuotient { left, right },
            )
        }
        B::Eq => O::Eq,
        B::Ne => O::Ne,
        B::Lt => O::Lt,
        B::Le => O::Le,
        B::Gt => O::Gt,
        B::Ge => O::Ge,
        _ => normalizer_feedback::unreachable!("admitted decimal operator has an IR lowering"),
    };
    let domain = if operator.result() == Ty::Bool {
        Domain::Bool
    } else {
        Domain::NativeDecimal
    };
    (
        domain,
        Node::ExactDecimalBinary {
            operator,
            left,
            right,
        },
    )
}

struct PortUse {
    domain: Domain,
    location: String,
    contract: Port,
    record_arguments: BTreeMap<usize, RecordSnapshot>,
}

pub(super) struct LoweredGraph {
    pub(super) functions: BTreeMap<String, Function>,
    pub(super) context: normalizer_ir::carrier::EntryContext,
    pub(super) ports: BTreeMap<String, Port>,
}

fn graph_error(code: &str, locator: &str, detail: &str) -> String {
    crate::preprocess::required(code, locator, detail,
        "按诊断定位缺失的类型或边界证明；如果原代码符合纯净工程规范，请报告适配器缺口，不要替换业务语义。")
}

pub(super) fn closed_scalar_graph(
    program: &JavaProgram,
    entry: &entry_binding::SourceEntry,
    evidence: &Evidence<'_>,
) -> Result<LoweredGraph> {
    let rejection = std::cell::RefCell::new(None);
    lower_graph(program, entry, evidence, &rejection).ok_or_else(|| {
        rejection.take().unwrap_or_else(|| {
            graph_error(
                "NORM-PROJECT",
                &entry.locator,
                "the adapter could not build a checked executable for the admitted source",
            )
        })
    })
}

fn lower_graph<'a>(
    program: &'a JavaProgram,
    entry: &'a entry_binding::SourceEntry,
    evidence: &'a Evidence<'a>,
    rejection: &'a std::cell::RefCell<Option<String>>,
) -> Option<LoweredGraph> {
    let (owner, _) = entry.target.rsplit_once('.')?;
    let owner = program.find_class(owner)?;
    let entry_method = crate::admission::method_for_key(owner, &entry.target)?;
    let source = entry.canonical_function.split_once('#')?.0;
    let body_source = Path::new(owner.source_file())
        .strip_prefix(&entry.project_root)
        .ok()?
        .to_str()?;
    let receiver_class = match &entry.receiver {
        Some(receiver) => program.find_class(&receiver.allocated)?,
        None => owner,
    };
    let public_receiver = entry.receiver.as_ref().map(|receiver| {
        format!(
            "{source}#{}.{field}",
            receiver.owner,
            field = receiver.field
        )
    });
    let mut lowering = Lowering {
        program,
        evidence,
        rejection,
        owner,
        entry_target: &entry.target,
        entry_locator: &entry.locator,
        entry_owner: receiver_class.full_name(),
        assembly: BTreeMap::new(),
        assembled_scalars: BTreeMap::new(),
        generic_products: std::cell::RefCell::new(Vec::new()),
        instance: entry.receiver.is_some(),
        receiver_layout: None,
        state_domains: Scope::new(),
        initializing_static: None,
        public_receiver,
        port_arguments: entry
            .receiver
            .as_ref()
            .map(|receiver| receiver.port_arguments.clone())
            .unwrap_or_default(),
        used_ports: BTreeMap::new(),
        wrapper_receiver: None,
        next_scoped_slot: 0,
        source: body_source,
        root: &entry.project_root,
        visiting: BTreeMap::new(),
        functions: BTreeMap::new(),
    };
    if let Some(receiver) = &entry.receiver {
        let owner = receiver_class;
        for field in owner
            .fields()
            .iter()
            .filter(|f| !f.is_static() && !crate::admission::source_ports::marked(owner, f))
        {
            if crate::admission::entry_state(owner, field) {
                // A final field and a nullable marker outside text are both
                // refused by the admission pass before lowering; only the
                // identifier shape still needs a local check.
                if !source_identifier(field.name()) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:444:53", None, None)
                }
                let domain = lowering.local_domain(field.java_type())?;
                let domain = if crate::admission::nullable_text_field(owner, field) {
                    Domain::NullableText
                } else {
                    domain
                };
                if !matches!(
                    domain,
                    Domain::Integer
                        | Domain::NativeDecimal
                        | Domain::Bool
                        | Domain::Text
                        | Domain::NullableText
                        | Domain::Array
                        | Domain::NonIntArray(_)
                        | Domain::Object(_)
                ) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:463:19", None, None)
                }
                lowering.state_domains.insert(field.name().into(), domain);
            } else if let Some(initializer) = receiver.assembled_scalar(field.name()) {
                let domain = lowering.field_domain(owner, field)?;
                let value = lowering.destination_expression(initializer, &Scope::new(), domain)?;
                lowering
                    .assembled_scalars
                    .insert(field.name().into(), (domain, value));
            } else if let Some(link) = receiver.dependency(&owner.full_name(), field.name()) {
                let target = program.find_class(&link.target_class)?;
                // A dependency link is only built between object carriers, so
                // the declared field domain is always an object or interface.
                let domain = lowering.local_domain(field.java_type())?;
                let identity = match &link.object {
                    entry_binding::AssemblyObject::StaticField(field) => {
                        format!("{}.{field}", receiver.owner)
                    }
                    entry_binding::AssemblyObject::ConstructorArgument(index) => {
                        format!("{}.{}:argument:{index}", receiver.owner, receiver.field)
                    }
                };
                lowering.assembly.insert(
                    field.name().into(),
                    BoundAssembly {
                        domain,
                        identity,
                        nominal: target.full_name(),
                        fields: lowering.assembled_dependency_fields(target)?,
                    },
                );
            }
        }
    }
    let domain = lowering.function(entry_method, &entry.target)?;

    let signature = Signature {
        parameters: entry_method
            .params()
            .iter()
            .map(|(ty, name)| {
                let domain = match lowering.formal_domain(owner, entry_method, ty, name)? {
                    shape @ Domain::OpenInterface(_) => shape,
                    _ => lowering.local_domain(ty)?,
                };
                let mut public = if matches!(domain, Domain::OpenInterface(_))
                    && matches!(ty, JavaType::Generic(_, _))
                {
                    lowering.public_specialization(ty)?
                } else {
                    lowering.public_entry_type(domain)?
                };
                // Java Object already includes null in the open value domain.
                if evidence.nullable_parameters.contains(name) && domain != Domain::WideValue {
                    public.push('?');
                }
                Some(IrParameter {
                    name: name.clone(),
                    ty: public,
                })
            })
            .collect::<Option<Vec<_>>>()?,
        returns: lowering.public_entry_type(domain)?,
    };
    let mut context = normalizer_ir::carrier::EntryContext::from_scalar_signature(
        entry.canonical_function.clone(),
        signature,
    );
    for (ty, name) in entry_method.params() {
        let domain = lowering.formal_domain(owner, entry_method, ty, name)?;
        if matches!(domain, Domain::WideValue | Domain::OpenInterface(_)) {
            context.declare_open_reference(name.clone());
        }
        if matches!(domain, Domain::OpenInterface(_)) && matches!(ty, JavaType::Generic(_, _)) {
            lowering.register_public_interface_specialization(ty, &mut context)?;
        }
        if let Some(component) = domain.integral_array_component() {
            context
                .integral_array_components
                .parameters
                .insert(name.clone(), component);
        }
    }
    let public_shapes = entry_method
        .params()
        .iter()
        .map(|(ty, name)| lowering.formal_domain(owner, entry_method, ty, name))
        .chain(std::iter::once(
            lowering.local_domain(entry_method.return_type()),
        ));
    let mut visited_products = BTreeSet::new();
    for shape in public_shapes {
        match shape? {
            Domain::GenericProduct(layout) => {
                lowering.register_public_product(layout, &mut context, &mut visited_products)?;
            }
            Domain::Object(layout) => lowering.register_public_layout(layout, &mut context)?,
            Domain::RecordArray(layout) => {
                lowering.register_record_tree(layout, &mut context, &mut BTreeSet::new())?;
            }
            _ => {}
        }
    }
    if let Some(receiver) = &entry.receiver {
        let (file, _) = entry.locator.split_once('#')?;
        for (index, check) in receiver.startup_checks.iter().enumerate() {
            let function = format!("{}:<startup:{index}>", check.owner);
            let declaration = program.find_class(&check.owner)?;
            let source = Path::new(declaration.source_file())
                .strip_prefix(lowering.root)
                .ok()?;
            let mut steps = lowering.startup_actions(check, &function)?;
            steps.push(unit_return());
            lowering.functions.insert(
                function.clone(),
                Function {
                    params: Vec::new(),
                    returns: Domain::Unit.wire().into(),
                    origin: Origin {
                        path: source.to_str()?.into(),
                        excerpt: "static receiver startup".into(),
                    },
                    body: Node::Action {
                        returns: Ty::Unit,
                        steps,
                    },
                },
            );
            context.startup_checks.push(function);
        }
        for (name, domain) in &lowering.state_domains {
            if let Domain::Object(layout) = domain {
                lowering.register_public_layout(*layout, &mut context)?;
            }
            context.declare_state(
                name.clone(),
                format!(
                    "{file}#{}.{receiver_field}.{name}",
                    receiver.owner,
                    receiver_field = receiver.field
                ),
                lowering.public_domain(*domain)?,
                *domain == Domain::NativeDecimal,
            );
            if let Some(component) = domain.integral_array_component() {
                context
                    .integral_array_components
                    .states
                    .insert(name.clone(), component);
            }
        }
    }
    for owner in program.classes() {
        for field in owner
            .fields()
            .iter()
            .chain(owner.record_static_fields())
            .filter(|field| crate::admission::static_integer_entry_state(owner, field))
        {
            let root = format!("{}.{}", owner.full_name(), field.name());
            let file = Path::new(owner.source_file())
                .strip_prefix(lowering.root)
                .ok()?
                .to_str()?;
            context.declare_static_state(root.clone(), format!("{file}#{root}"), "number".into());
        }
    }
    let mut ports = BTreeMap::new();
    for (id, used) in std::mem::take(&mut lowering.used_ports) {
        let PortUse {
            domain,
            location,
            contract,
            ..
        } = used;
        if let Domain::ProjectedRecord(layout) = domain {
            lowering.register_record_tree(layout, &mut context, &mut BTreeSet::new())?;
        }
        context.bind_external_location(id.clone(), location);
        context.declare_external_result(id.clone(), lowering.public_domain(domain)?);
        ports.insert(id, contract);
    }
    Some(LoweredGraph {
        functions: lowering.functions,
        context,
        ports,
    })
}

impl<'a> Lowering<'a> {
    fn static_state_root(&self, expression: &J, scope: &Scope) -> Option<String> {
        let (owner, field) = crate::admission::static_state_declaration(
            self.program,
            self.owner,
            expression,
            |name| scope.contains_key(name),
        )?;
        Some(format!("{}.{}", owner.full_name(), field.name()))
    }

    fn require_static_slot_contract(&self, source: &J, scope: &Scope) -> Option<()> {
        if let J::Ident(name) = source {
            if !scope.contains_key(name)
                && crate::admission::source_field(self.program, self.owner, name).is_some_and(
                    |(owner, field)| {
                        crate::admission::uninitialized_static_integer(field)
                            || crate::admission::uninitialized_static_slot(field)
                                && ({
                                    if crate::admission::exact_decimal_type(field.java_type()) {
                                        true
                                    } else {
                                        normalizer_feedback::raise(
                                            normalizer_feedback::PanicKind::Unexpected,
                                            "[盲点暴力改写] DFB emit:663:36:663:91:F",
                                            None,
                                            None,
                                        )
                                    }
                                })
                            || crate::admission::generic_product::blank_static_peer(owner, field)
                    },
                )
            {
                return self.refuse(
                    "NORM-FIELD-DECLARATION",
                    format!("mutable static field {name} needs an explicit source boundary"),
                );
            }
        }
        Some(())
    }

    fn assembled_dependency_fields(
        &self,
        owner: &simulator_parser::JavaClass,
    ) -> Option<BTreeMap<String, Node>> {
        owner.fields().iter().filter(|field| !field.is_static()).map(|field| {
            let domain = self.field_domain(owner, field)?;
            let value = match field.initializer() {
                Some(J::Lit(JavaLit::Bool(value))) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:627:55", None, None),
                Some(J::Lit(JavaLit::Str(text))) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:628:53", None, None),
                Some(J::Lit(JavaLit::StrUnits(units))) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:629:59", None, None),
                Some(J::Lit(JavaLit::Null)) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:630:48", None, None),
                Some(value) => b::lit_int((crate::admission::admitted_integral_field_value(
                    field.java_type(), value,
                )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:627:43", None, None))),
                None => match domain {
                    Domain::Integer => b::lit_int(0),
                    Domain::Bool => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:636:37", None, None),
                    Domain::Text | Domain::NullableText => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:637:60", None, None),
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:638:26", None, None),
                },
            };
            Some((field.name().to_owned(), Self::constant(domain, value).1))
        }).collect()
    }

    fn refuse<T>(&self, code: &'static str, detail: impl Into<String>) -> Option<T> {
        // A caller may supply a broader diagnostic after a nested expression fails.
        self.rejection
            .borrow_mut()
            .get_or_insert_with(|| graph_error(code, self.entry_locator, &detail.into()));
        None
    }

    fn register_public_layout(
        &self,
        id: usize,
        context: &mut normalizer_ir::carrier::EntryContext,
    ) -> Option<()> {
        self.register_record_tree(id, context, &mut BTreeSet::new())
    }

    fn declared_row_owner(&self, ty: &JavaType) -> Option<usize> {
        let layout = self.declared_record_owner(ty)?;
        self.program.classes()[layout]
            .fields()
            .iter()
            .all(|field| !field.is_static())
            .then_some(layout)
    }

    fn declared_record_owner(&self, ty: &JavaType) -> Option<usize> {
        let JavaType::Class(name) = ty else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:669:45", None, None)
        };
        self.program
            .classes()
            .iter()
            .enumerate()
            .find(|(_, c)| !c.is_interface() && c.supertype().is_none() && c.full_name() == *name)
            .map(|(index, _)| index)
    }

    fn register_record_tree(
        &self,
        id: usize,
        context: &mut normalizer_ir::carrier::EntryContext,
        visited: &mut BTreeSet<usize>,
    ) -> Option<()> {
        if !visited.insert(id) {
            return Some(());
        }
        let declaration = self.program.classes().get(id)?;
        let fields = crate::admission::source_fields(self.program, declaration)
            .filter(|(_, field)| !field.is_static())
            .map(|(owner, field)| {
                let domain = self.instance_field_domain(owner, field)?;
                let ty = if let Domain::Object(child) = domain {
                    self.register_record_tree(child, context, visited)?;
                    let mut ty = self.program.classes()[child].full_name();
                    if crate::admission::source_nullable_field(owner, field) {
                        ty.push('?');
                    }
                    ty
                } else {
                    if !matches!(
                        domain,
                        Domain::Integer | Domain::Bool | Domain::Text | Domain::NullableText
                            | Domain::WideValue
                    ) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:710:23", None, None) }
                    domain.public().to_owned()
                };
                Some((field.name().into(), ty))
            })
            .collect::<Option<Vec<_>>>()?;
        context.declare_nominal_type(declaration.full_name(), fields);
        Some(())
    }

    fn public_specialization_argument(&self, ty: &JavaType) -> Option<String> {
        if let Some(domain) = Domain::declared(ty, self.program) {
            return Some(
                match domain {
                    Domain::Boxed(BoxedScalar::Integer) => "number",
                    Domain::Boxed(BoxedScalar::Boolean) => "bool",
                    _ => domain.public(),
                }
                .into(),
            );
        }
        if let JavaType::Generic(_, _) = ty {
            return match self.local_domain(ty)? {
                Domain::GenericProduct(layout) => self.public_product_name(layout),
                _ => self.public_specialization(ty),
            };
        }
        let JavaType::Class(name) = ty else {
            return None;
        };
        if let Some(class) = self.program.find_class(name) {
            return Some(class.full_name());
        }
        // Long is an admitted generic argument even though the general Java
        // expression evaluator does not admit it as a boxed scalar operand.
        matches!(name.as_str(), "Long" | "java.lang.Long").then(|| "number".into())
    }

    fn public_specialization(&self, ty: &JavaType) -> Option<String> {
        let JavaType::Generic(_, arguments) = ty else {
            return None;
        };
        let interface = crate::admission::specialized_interface(self.program, ty)?;
        let arguments = arguments
            .iter()
            .map(|argument| self.public_specialization_argument(argument))
            .collect::<Option<Vec<_>>>()?;
        Some(format!(
            "{}<{}>",
            interface.full_name(),
            arguments.join(", ")
        ))
    }

    fn register_public_interface_specialization(
        &self,
        ty: &JavaType,
        context: &mut normalizer_ir::carrier::EntryContext,
    ) -> Option<()> {
        let JavaType::Generic(_, arguments) = ty else {
            return None;
        };
        let name = self.public_specialization(ty)?;
        // This is the declaration of a caller-supplied interface, not the
        // layout of one implementation selected from this project.
        context.declare_nominal_type(name, Vec::new());
        for argument in arguments {
            if Domain::declared(argument, self.program).is_some() {
                continue;
            }
            if let JavaType::Class(name) = argument {
                if let Some(index) = self
                    .program
                    .classes()
                    .iter()
                    .position(|declaration| declaration.full_name() == *name)
                {
                    self.register_public_layout(index, context)?;
                }
            }
        }
        Some(())
    }

    fn public_product_name(&self, layout: GenericLayout) -> Option<String> {
        let JavaType::Generic(owner, arguments) = self
            .generic_products
            .borrow()
            .get(layout.specialization)?
            .source_type()
        else {
            return None;
        };
        let arguments = arguments
            .iter()
            .map(|argument| self.public_specialization_argument(argument))
            .collect::<Option<Vec<_>>>()?;
        Some(format!("{owner}<{}>", arguments.join(", ")))
    }

    fn register_public_product(
        &self,
        layout: GenericLayout,
        context: &mut normalizer_ir::carrier::EntryContext,
        visited: &mut BTreeSet<String>,
    ) -> Option<()> {
        let name = self.public_product_name(layout)?;
        if !visited.insert(name.clone()) {
            return Some(());
        }
        let owner = self.program.classes().get(layout.class)?;
        let arguments = self
            .generic_products
            .borrow()
            .get(layout.specialization)?
            .arguments()
            .to_vec();
        for argument in &arguments {
            self.register_public_product_dependency(argument, context, visited)?;
        }
        let fields = crate::admission::source_fields(self.program, owner)
            .filter(|(_, field)| !field.is_static())
            .map(|(declaration, field)| {
                let receiver = ReceiverLayout::GenericProduct(layout);
                let bound = self
                    .receiver_type_argument(receiver, declaration, field.java_type())
                    .unwrap_or_else(|| field.java_type().clone());
                let mut ty = self.public_specialization_argument(&bound)?;
                if crate::admission::source_nullable_field(declaration, field) && !ty.ends_with('?')
                {
                    ty.push('?');
                }
                self.register_public_product_dependency(&bound, context, visited)?;
                Some((field.name().into(), ty))
            })
            .collect::<Option<Vec<_>>>()?;
        context.declare_nominal_type(name, fields);
        Some(())
    }

    fn register_public_product_dependency(
        &self,
        ty: &JavaType,
        context: &mut normalizer_ir::carrier::EntryContext,
        visited: &mut BTreeSet<String>,
    ) -> Option<()> {
        if Domain::declared(ty, self.program).is_some() {
            return Some(());
        }
        if crate::admission::specialized_interface(self.program, ty).is_some()
            && matches!(ty, JavaType::Generic(_, _))
        {
            return self.register_public_interface_specialization(ty, context);
        }
        match self.local_domain(ty) {
            Some(Domain::GenericProduct(layout)) => {
                self.register_public_product(layout, context, visited)
            }
            Some(Domain::Object(layout)) => self.register_public_layout(layout, context),
            _ if matches!(ty, JavaType::Class(name) if name == "Long" || name == "java.lang.Long") => {
                Some(())
            }
            _ => None,
        }
    }

    fn public_entry_type(&self, domain: Domain) -> Option<String> {
        match domain {
            Domain::GenericProduct(layout) => self.public_product_name(layout),
            _ => self.public_domain(domain),
        }
    }

    fn public_domain(&self, domain: Domain) -> Option<String> {
        if let Domain::Object(layout) | Domain::ProjectedRecord(layout) = domain {
            return Some(self.program.classes().get(layout)?.full_name());
        }
        if let Domain::RecordArray(layout) = domain {
            return Some(format!(
                "{}[]",
                self.program.classes().get(layout)?.full_name()
            ));
        }
        if matches!(
            domain,
            Domain::Interface(_)
                | Domain::SpecializedInterface(_, _)
                | Domain::GenericProduct(_)
                | Domain::Boxed(_)
                | Domain::ReferenceArrayView
                | Domain::TextArray
        ) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:740:11", None, None)
        }
        Some(domain.public().to_owned())
    }

    fn ir_function_key(&self, source_key: &str) -> String {
        self.receiver_layout.map_or_else(
            || source_key.to_owned(),
            |receiver| self.receiver_function_key(receiver, source_key),
        )
    }

    fn receiver_function_key(&self, receiver: ReceiverLayout, source_key: &str) -> String {
        let owner = self.program.classes()[receiver.layout()].full_name();
        let key = match receiver {
            ReceiverLayout::Object(_) => format!("owned:{owner}:{source_key}"),
            ReceiverLayout::GenericProduct(layout) => {
                // Lowered bodies use the domains of this specialization.
                format!("generic:{owner}:{}:{source_key}", layout.specialization)
            }
            ReceiverLayout::Receipt(_) => format!("receipt:{owner}:{source_key}"),
            ReceiverLayout::LocalSam(_) => format!("closure:{owner}:{source_key}"),
        };
        // A static assembly may bind ports to a particular source field.
        // Keep equally typed methods on different assemblies distinct.
        if let Some(identity) = &self.wrapper_receiver {
            return format!("assembly:{identity}:{key}");
        }
        key
    }

    fn formal_domain(
        &self,
        owner: &simulator_parser::JavaClass,
        method: &JavaMethod,
        ty: &JavaType,
        name: &str,
    ) -> Option<Domain> {
        if let Some(ty) = self
            .receiver_layout
            .and_then(|receiver| self.receiver_type_argument(receiver, owner, ty))
        {
            return self.product_value_domain(&ty);
        }
        if method.is_constructor()
            && matches!(
                self.receiver_layout,
                Some(ReceiverLayout::GenericProduct(_))
            )
        {
            return self.product_value_domain(ty);
        }
        let open_interface = crate::admission::method_for_key(owner, self.entry_target)
            .filter(|entry| {
                std::ptr::eq(*entry, method) && (!self.instance || self.receiver_layout.is_none())
            })
            .and_then(|_| crate::admission::specialized_interface(self.program, ty));
        let domain = if let Some(interface) = open_interface {
            // An entry parameter is caller-supplied even when matching
            // implementations are visible in this project.
            let layout = self
                .program
                .classes()
                .iter()
                .position(|class| std::ptr::eq(class, interface))?;
            Domain::OpenInterface(layout)
        } else {
            self.local_domain(ty)?
        };
        let nullable = match crate::admission::source_nullable_parameter(owner, method, name, ty) {
            Ok(nullable) => nullable,
            Err(detail) => raise(
                Unexpected,
                format_args!("admitted parameter annotation became invalid: {}", detail),
                None,
                None,
            ),
        };
        if nullable {
            match domain {
                Domain::Text => Some(Domain::NullableText),
                Domain::Decimal => Some(Domain::NullableDecimal),
                Domain::Object(_) | Domain::Array | Domain::WideValue | Domain::Boxed(_)
                | Domain::RecordArray(_) | Domain::ReferenceArrayView => Some(domain),
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:821:22", None, None),
            }
        } else {
            Some(domain)
        }
    }

    fn receiver_return_domain(
        &self,
        receiver: Option<ReceiverLayout>,
        owner: &simulator_parser::JavaClass,
        method: &JavaMethod,
    ) -> Option<Domain> {
        if crate::admission::nullable_text_return(owner, method) {
            return Some(Domain::NullableText);
        }
        if let Some(ty) = receiver
            .and_then(|receiver| self.receiver_type_argument(receiver, owner, method.return_type()))
        {
            return self.product_value_domain(&ty);
        }
        self.local_domain(method.return_type())
    }

    fn static_forward_target(&self, method: &JavaMethod) -> Option<(String, &'a JavaMethod)> {
        let [S::Return(Some(
            site @ J::MethodCall {
                target: None,
                method: member,
                args,
            },
        ))] = method.body()?
        else {
            return None;
        };
        if !args.iter().all(|arg| matches!(
            arg, J::Ident(name) if ({ normalizer_feedback::expect_condition(method.params().iter().any(|(_, formal)| formal == name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:837:36"); true })
        )) {
            return None;
        }
        crate::admission::method_for_call(
            self.owner,
            member,
            args.len(),
            self.evidence.call_site_bindings.selected(site),
        )
    }

    /// Lower a chain of checked, receiver-free forwarding calls from the
    /// terminal declaration back to the caller. Each body still uses the
    /// normal lowering path and keeps its own signature and diagnostics.
    fn prepare_static_forwarders(&mut self, method: &JavaMethod) -> Option<()> {
        let mut pending = Vec::new();
        let mut discovered = BTreeSet::new();
        let mut next = self.static_forward_target(method);
        while let Some((key, callee)) = next {
            if ({
                normalizer_feedback::expect_condition(!callee.is_static(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:872:16");
                false
            }) || callee.is_native()
                || self.functions.contains_key(&key)
                || ({
                    normalizer_feedback::expect_condition(self.visiting.contains_key(&key), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:875:20");
                    false
                })
                || ({
                    normalizer_feedback::expect_condition(!discovered.insert(key.clone()), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:876:20");
                    false
                })
            {
                break;
            }
            pending.push((key, callee));
            next = self.static_forward_target(callee);
        }
        for (key, method) in pending.into_iter().rev() {
            self.function(method, &key)?;
        }
        Some(())
    }

    fn function(&mut self, method: &JavaMethod, key: &str) -> Option<Domain> {
        let mut returns = self.receiver_return_domain(self.receiver_layout, self.owner, method)?;
        let returns_integer_array = matches!(returns, Domain::Array | Domain::NonIntArray(_));
        if matches!(
            returns,
            Domain::NestedArray(_)
                | Domain::NestedTextArray
                | Domain::RecordArray(_)
                | Domain::ReferenceArrayView
        ) || (returns_integer_array
            && ({
                normalizer_feedback::expect_condition(key == self.entry_target, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:894:42");
                false
            }))
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:895:9", None, None)
        }
        let runtime_key = self.ir_function_key(key);
        if self.functions.contains_key(&runtime_key) {
            return Some(returns);
        }
        if ({
            normalizer_feedback::expect_condition(method.is_static() == self.instance, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:902:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(method
                .params()
                .iter()
                .any(|(ty, name)| self.formal_domain(self.owner, method, ty, name).is_none()), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:903:16");
            false
        }) || ({
            normalizer_feedback::expect_condition(self.visiting.len() >= 128, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:907:16");
            false
        }) || ({
            normalizer_feedback::expect_condition(self.visiting.contains_key(&runtime_key), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:908:16");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:909:9", None, None)
        }
        if method.is_static()
            && ({
                normalizer_feedback::expect_condition(self.receiver_layout.is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:912:34");
                true
            })
        {
            self.prepare_static_forwarders(method)?;
        }
        self.visiting.insert(runtime_key.clone(), returns);
        let mut scope = method
            .params()
            .iter()
            .map(|(ty, name)| {
                Some((
                    name.clone(),
                    self.formal_domain(self.owner, method, ty, name)?,
                ))
            })
            .collect::<Option<Scope>>()
            .expect_invariant("the function guard proved every parameter");
        if let Some(receiver) = self.receiver_layout {
            scope.insert("this".into(), receiver.domain());
        }
        use crate::admission::affine_recursion::{self, Recurrence};

        let recurrence = affine_recursion::prove(method);
        let body = if method.is_native() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:933:42", None, None)
        } else if let Some(Recurrence::Affine(proof)) = recurrence {
            use crate::admission::affine_recursion::BasePrice;
            use normalizer_ir::carrier::RecurrenceBase;

            let (_, name) = method.params().first()?;
            let positive_bases = match proof.positive_bases {
                Some(points) => {
                    let mut bases = Vec::with_capacity(points.len());
                    for (offset, price) in points {
                        let base = match price {
                            BasePrice::Literal(value) => RecurrenceBase::Literal(value),
                            BasePrice::Body(body) => {
                                let mut lexical = scope.clone();
                                let (body, _) =
                                    self.statements(body, &mut lexical, returns, key)?;
                                let mut body = body.into_iter().rev();
                                let Action::Return { value: mut result } = body.next()? else {
                                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:958:94", None, None)
                                };
                                for action in body {
                                    let Action::Let { name, value } = action else {
                                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:962:83", None, None)
                                    };
                                    result = Node::LetValue {
                                        name,
                                        initializer: Box::new(value),
                                        body: Box::new(result),
                                        returns: Ty::Integer,
                                    };
                                }
                                let point = (proof.boundary + offset).to_string();
                                let point = b::integral_from_radix_digits(&point, 10, 0)?;
                                RecurrenceBase::Computed(Box::new(Node::LetValue {
                                    name: name.clone(),
                                    initializer: Box::new(Self::constant(Domain::Integer, point).1),
                                    body: Box::new(result),
                                    returns: Ty::Integer,
                                }))
                            }
                        };
                        bases.push((offset, base));
                    }
                    Some(bases)
                }
                None => None,
            };
            Node::AffineRecurrence {
                value: Box::new(Node::Var { name: name.clone() }),
                boundary: proof.boundary,
                base: proof.base,
                step: proof.step,
                increment: proof.increment,
                positive_bases,
            }
        } else if let Some(Recurrence::OneStep {
            stop,
            base,
            argument,
            increment,
        }) = recurrence
        {
            let mut lexical = scope.clone();
            let (mut steps, _) = (self.statements(
                std::slice::from_ref(stop), &mut lexical, returns, key,
            )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:965:34", None, None));
            let (_, argument) = self.expression(argument, &scope)?;
            let (_, base) = self.expression(base, &scope)?;
            let (_, increment) = self.expression(increment, &scope)?;
            // The proof places the actual recursive argument in the lower
            // base. It still executes before the callee's base and the addend.
            steps.push(Action::Discard { value: argument });
            steps.push(Action::Return {
                value: Node::Add {
                    left: Box::new(base),
                    right: Box::new(increment),
                },
            });
            Node::Action {
                returns: Ty::Integer,
                steps,
            }
        } else {
            match method.body()? {
                [S::Return(Some(expression))] if !returns_integer_array => {
                    let (actual, value) = self.expression(expression, &scope)?;
                    if key == self.entry_target
                        && matches!((actual,returns),(Domain::ProjectedRecord(a),Domain::Object(b)) if ({ normalizer_feedback::expect_condition(a==b, true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:983:104"); true }))
                    {
                        returns = actual;
                        value
                    } else {
                        if actual == Domain::NullableText && returns == Domain::Text {
                            Node::AssertPresentText {
                                value: Box::new(value),
                            }
                        } else {
                            Self::assignment(self.program, (actual, value), returns)?
                        }
                    }
                }
                statements => {
                    let mut lexical = scope.clone();
                    let mut steps = Vec::new();
                    let mut remaining = statements;
                    if method.initializes_instance() {
                        // Call the superclass constructor before this class's
                        // initializers. Keep explicit prologue locals in scope.
                        if let Some(layout) = self.generic_constructor_receiver(self.owner) {
                            if let Some(parent) = self.owner.supertype() {
                                let parent = self.program.find_class(parent)?;
                                if let Some((function, _)) =
                                    self.lower_generic_super(layout, parent)?
                                {
                                    steps.push(Action::Discard {
                                        value: Node::InvokeObject {
                                            function,
                                            args: vec![Node::Var {
                                                name: "this".into(),
                                            }],
                                        },
                                    });
                                }
                                if matches!(statements.first(), Some(S::SuperConstructor(_))) {
                                    normalizer_feedback::raise(
                                        normalizer_feedback::PanicKind::Unexpected,
                                        "[盲点暴力改写] DFE java-explicit-super-constructor-skip",
                                        None,
                                        None,
                                    );
                                }
                            }
                        } else if let Some(index) = statements.iter().position(|step| {
                            matches!(step, S::SuperConstructor(_) | S::ObjectSuperConstructor)
                        }) {
                            let (prologue, rest) = statements.split_at(index + 1);
                            // The emitted call preserves exceptional completion,
                            // so subsequent field initialization only runs on live paths.
                            let (actions, _) =
                                self.statements(prologue, &mut lexical, returns, key)?;
                            steps.extend(actions);
                            remaining = rest;
                        }
                        self.lower_instance_initialization(&scope, key, &mut steps)?;
                    }
                    let (body, exits) = self.statements(remaining, &mut lexical, returns, key)?;
                    steps.extend(body);
                    if !exits {
                        if ({
                            if returns != Domain::Unit {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFB emit:1168:28:1168:51:T",
                                    None,
                                    None,
                                )
                            } else {
                                false
                            }
                        }) {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] non-void Java body reaches the end without a return", None, None);
                        }
                        steps.push(unit_return());
                    }
                    Node::Action {
                        returns: if returns_integer_array {
                            Ty::Seq(Box::new(Ty::Integer))
                        } else {
                            returns.ty()
                        },
                        steps,
                    }
                }
            }
        };
        let body = if method.is_static() {
            let return_type = if returns_integer_array {
                Ty::Seq(Box::new(Ty::Integer))
            } else {
                returns.ty()
            };
            self.with_class_startup(self.owner, body, return_type)?
        } else {
            body
        };
        let mut params = Vec::new();
        if let Some(receiver) = self.receiver_layout {
            params.push(Parameter {
                name: "this".into(),
                typ: self.signature_type(receiver.domain())?,
            });
        }
        params.extend(method.params().iter().map(|(_, name)| Parameter {
            name: name.clone(),
            typ: scope[name].wire().into(),
        }));
        self.visiting.remove(&runtime_key);
        self.functions.insert(
            runtime_key,
            Function {
                params,
                returns: self.signature_type(returns)?,
                origin: Origin {
                    path: self.source.into(),
                    excerpt: method.name().into(),
                },
                body,
            },
        );
        Some(returns)
    }

    fn signature_type(&self, domain: Domain) -> Option<String> {
        fn record_signature(fields: &BTreeMap<String, Ty>) -> Option<String> {
            let fields = fields
                .iter()
                .map(|(name, ty)| {
                    let wire = match ty {
                        Ty::Integer => Domain::Integer.wire().to_owned(),
                        Ty::Bool => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1131:37", None, None),
                        Ty::Text => Domain::Text.wire().to_owned(),
                        Ty::Record(fields) => record_signature(fields)?,
                        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1134:30", None, None),
                    };
                    Some(format!("{name}:{wire}"))
                })
                .collect::<Option<Vec<_>>>()?;
            Some(format!("record<{}>", fields.join(",")))
        }

        match domain {
            Domain::ProjectedRecord(layout) => {
                record_signature(&self.record_field_types(layout, &mut BTreeSet::new())?)
            }
            _ => Some(domain.wire().into()),
        }
    }

    // Statement lowering retains lexical bindings and exits in the IR. It
    // never evaluates a source initializer or follows a branch itself.
    fn static_call(
        &mut self,
        owner: &'a simulator_parser::JavaClass,
        method: &str,
        args: &[J],
        site: &J,
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let selected = self.evidence.call_site_bindings.selected(site);
        let (key, method) = crate::admission::method_for_call(owner, method, args.len(), selected)?;
        if ({
            if !method.is_static() {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB emit:1259:12:1259:31:T",
                    None,
                    None,
                )
            } else {
                false
            }
        }) || owner.is_interface()
            && ({
                normalizer_feedback::expect_condition(!crate::admission::instance_member_visible(self.owner, owner, method), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1164:20");
                false
            })
        {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] Java member write has no supported target binding",
                None,
                None,
            );
        }
        let primary = match site {
            J::MethodCall {
                target: Some(primary),
                ..
            } if self
                .evidence
                .call_site_bindings
                .static_primary(site)
                .is_some() =>
            {
                if self.bound_assembly(primary, scope).is_some()
                    || !matches!(primary.as_ref(), J::FieldAccess { .. })
                {
                    Some(self.expression(primary, scope)?.1)
                } else if let Some((holder, _)) = self
                    .qualified_static_receiver(primary, scope)
                    .filter(|(holder, _)| self.has_class_startup(holder))
                {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1178:17", None, None)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(parameter) = crate::admission::generic_identity_parameter(method) {
            crate::admission::instance_member_visible(self.owner, owner, method).then_some(())?;
            let (domain, value) = self.expression(&args[0], scope)?;
            let typ = self.signature_type(domain)?;
            let function = format!("generic:{key}:{typ}");
            let path = Path::new(owner.source_file())
                .strip_prefix(self.root)
                .ok()?
                .to_str()?;
            self.functions
                .entry(function.clone())
                .or_insert_with(|| Function {
                    params: vec![Parameter {
                        name: parameter.into(),
                        typ: typ.clone(),
                    }],
                    returns: typ,
                    origin: Origin {
                        path: path.into(),
                        excerpt: method.name().into(),
                    },
                    body: Node::Var {
                        name: parameter.into(),
                    },
                });
            let arguments = primary
                .into_iter()
                .map(|value| CallPart::Discard { value })
                .chain(std::iter::once(CallPart::Value { value }))
                .collect();
            return Some((
                domain,
                Node::InvokeArguments {
                    function,
                    arguments,
                    defaults: Vec::new(),
                },
            ));
        }
        // Acquire actuals in the caller's lexical scope. Only lowering the
        // callee's declarations changes the compile-time owner.
        let expand = self.evidence.call_site_bindings.expands_varargs(site);
        let (fixed, tail) = args.split_at_checked(method.arity() - usize::from(expand))?;
        let mut args = fixed
            .iter()
            .zip(method.params())
            .map(|(arg, (ty, name))| {
                self.destination_expression(
                    arg,
                    scope,
                    self.formal_domain(owner, method, ty, name)?,
                )
            })
            .collect::<Option<Vec<_>>>()?;
        if expand {
            let values = tail
                .iter()
                .map(|argument| self.destination_expression(argument, scope, Domain::Integer))
                .collect::<Option<Vec<_>>>()?;
            args.push(Node::NewIntegerArray { values });
        }
        if method.is_native()
            && ({
                normalizer_feedback::expect_condition(primary.is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1250:34");
                true
            })
            && ({
                normalizer_feedback::expect_condition(!self.has_class_startup(owner), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1250:55");
                true
            })
        {
            let returns = self.local_domain(method.return_type())?;
            return Some((
                returns,
                Node::UnavailableCall {
                    location: self.entry_locator.into(),
                    target: key,
                    returns: returns.ty(),
                    operands: args,
                    check_object_receiver: false,
                },
            ));
        }
        let returns = self.lower_static_callable(owner, method, &key)?;
        let invocation = if let Some(value) = primary {
            let arguments = std::iter::once(CallPart::Discard { value })
                .chain(args.into_iter().map(|value| CallPart::Value { value }))
                .collect();
            Node::InvokeArguments {
                function: key,
                arguments,
                defaults: vec![],
            }
        } else {
            Node::Invoke {
                function: key,
                args,
            }
        };
        Some((returns, invocation))
    }

    fn lower_static_callable(
        &mut self,
        owner: &'a simulator_parser::JavaClass,
        method: &JavaMethod,
        key: &str,
    ) -> Option<Domain> {
        let file = Path::new(owner.source_file())
            .strip_prefix(self.root)
            .expect_invariant("a source file lives under the project root")
            .to_str()
            .expect_invariant("a source path under the project root is UTF-8");
        let prior_owner = std::mem::replace(&mut self.owner, owner);
        let prior_source = std::mem::replace(&mut self.source, file);
        let prior_instance = std::mem::replace(&mut self.instance, false);
        let prior_receiver_layout = self.receiver_layout.take();
        let prior_state = std::mem::take(&mut self.state_domains);
        let result = self.function(method, key);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.receiver_layout = prior_receiver_layout;
        self.state_domains = prior_state;
        result
    }

    fn has_class_startup(&self, owner: &simulator_parser::JavaClass) -> bool {
        !owner.static_initializers().is_empty()
            && entry_binding::closed_class_startup(self.program, owner)
    }

    fn with_class_startup(
        &mut self,
        owner: &'a simulator_parser::JavaClass,
        body: Node,
        returns: Ty,
    ) -> Option<Node> {
        if !self.has_class_startup(owner) {
            return Some(body);
        }
        let blocks = owner.static_initializers();
        let key = format!("{}:<class-initializer>", owner.full_name());
        if !self.functions.contains_key(&key) {
            let source = Path::new(owner.source_file())
                .strip_prefix(self.root)
                .ok()?
                .to_str()?;
            let (prior_owner, prior_source) = (self.owner, self.source);
            self.owner = owner;
            self.source = source;
            let previous_initializer = self.initializing_static.replace(owner);
            let steps = blocks
                .iter()
                .map(|(_, block)| self.class_startup_block(owner, block, &key))
                .collect::<Option<Vec<_>>>();
            self.initializing_static = previous_initializer;
            self.owner = prior_owner;
            self.source = prior_source;
            use normalizer_ir::exception_catalog::{
                builtin_exception_names, subtype, RUNTIME_EXCEPTION,
            };
            let parents = self.evidence.exception_parents;
            let classes = builtin_exception_names()
                .map(str::to_owned)
                .chain(parents.keys().cloned())
                .filter(|class| subtype(class, RUNTIME_EXCEPTION, parents))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let steps = vec![
                Action::Catch {
                    classes,
                    body: steps?,
                    handler: vec![Action::Throw {
                        class: "java.lang.ExceptionInInitializerError".into(),
                        payload: None,
                        cause: None,
                    }],
                },
                unit_return(),
            ];
            self.functions.insert(
                key.clone(),
                Function {
                    params: Vec::new(),
                    returns: Domain::Unit.wire().into(),
                    origin: Origin {
                        path: source.into(),
                        excerpt: "static initializer".into(),
                    },
                    body: Node::Action {
                        returns: Ty::Unit,
                        steps,
                    },
                },
            );
        }
        Some(Node::InitializeOnce {
            key: key.clone(),
            initializer: Box::new(Node::Invoke {
                function: key,
                args: Vec::new(),
            }),
            retry_exception: "java.lang.NoClassDefFoundError".into(),
            body: Box::new(body),
            returns,
        })
    }

    fn class_startup_block(
        &mut self,
        owner: &'a simulator_parser::JavaClass,
        statements: &[S],
        key: &str,
    ) -> Option<Action> {
        let mut steps = Vec::new();
        let mut scope = Scope::new();
        for statement in statements {
            if let Some((field, value)) =
                entry_binding::closed_static_write(owner, statement, |name| {
                    scope.contains_key(name)
                })
            {
                let value = self.destination_expression(value, &scope, Domain::Integer)?;
                steps.push(Action::InitializeStaticField {
                    owner: owner.full_name(),
                    field: field.to_owned(),
                    value,
                });
            } else {
                let (actions, _) = (self.statements(
                    std::slice::from_ref(statement),
                    &mut scope,
                    Domain::Unit,
                    key,
                )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1332:36", None, None));
                steps.extend(actions);
            }
        }
        Some(Action::Scope { body: steps })
    }

    fn startup_actions(
        &mut self,
        check: &entry_binding::StartupCheck,
        key: &str,
    ) -> Option<Vec<Action>> {
        use entry_binding::{StartupCheckBody, StartupReference, StartupScalarValue};
        match &check.body {
            StartupCheckBody::Block(body) => {
                let (steps, _) = self.statements(body, &mut Scope::new(), Domain::Unit, key)?;
                Some(steps)
            }
            StartupCheckBody::StaticCall {
                target,
                primary,
                arguments,
            } => {
                let (owner, _) = target.rsplit_once('.')?;
                let owner = self.program.find_class(owner)?;
                let method = crate::admission::method_for_key(owner, target)?;
                self.lower_static_callable(owner, method, target)?;
                let reference = |reference: &StartupReference| Node::AssemblyReference {
                    identity: format!("{}.{}", check.owner, reference.field),
                    nominal: reference.nominal.clone(),
                    fields: BTreeMap::new(),
                };
                let arguments = std::iter::once(CallPart::Discard {
                    value: reference(primary),
                })
                .chain(arguments.iter().map(|argument| CallPart::Value {
                    value: reference(argument),
                }))
                .collect();
                Some(vec![Action::Discard {
                    value: Node::InvokeArguments {
                        function: target.clone(),
                        arguments,
                        defaults: Vec::new(),
                    },
                }])
            }
            StartupCheckBody::ScalarFieldWrite {
                receiver,
                field,
                value,
            } => {
                let owner = self.program.find_class(&receiver.nominal)?;
                let member = owner
                    .fields()
                    .iter()
                    .find(|member| member.name() == field)?;
                let domain = self.instance_field_domain(owner, member)?;
                let object = Node::AssemblyReference {
                    identity: format!("{}.{}", check.owner, receiver.field),
                    nominal: receiver.nominal.clone(),
                    fields: self
                        .object_field_defaults(owner, None)?
                        .into_iter()
                        .map(|(name, value)| (name, Node::Const(value)))
                        .collect(),
                };
                let scope = Scope::new();
                let value = match value {
                    StartupScalarValue::Literal(value) => {
                        self.destination_expression(value, &scope, domain)?
                    }
                    StartupScalarValue::Call { target, arguments } => {
                        let (owner, _) = target.rsplit_once('.')?;
                        let owner = self.program.find_class(owner)?;
                        let method = crate::admission::method_for_key(owner, target)?;
                        let args = arguments
                            .iter()
                            .zip(method.params())
                            .map(|(value, (ty, name))| {
                                let expected = self.formal_domain(owner, method, ty, name)?;
                                self.destination_expression(value, &scope, expected)
                            })
                            .collect::<Option<Vec<_>>>()?;
                        self.lower_static_callable(owner, method, target)?;
                        Node::Invoke {
                            function: target.clone(),
                            args,
                        }
                    }
                };
                Some(vec![Action::StoreObjectField {
                    object,
                    field: field.clone(),
                    value,
                }])
            }
            StartupCheckBody::ConfiguredDependency { receiver, fields } => {
                let class = self.program.find_class(&receiver.nominal)?;
                let scope = Scope::new();
                let fields = fields
                    .iter()
                    .map(|(name, value)| {
                        let (_, field) = crate::admission::source_field(self.program, class, name)?;
                        let domain = self.instance_field_domain(class, field)?;
                        Some((
                            name.clone(),
                            self.destination_expression(value, &scope, domain)?,
                        ))
                    })
                    .collect::<Option<BTreeMap<_, _>>>()?;
                Some(vec![Action::Discard {
                    value: Node::AssemblyReference {
                        identity: format!("{}.{}", check.owner, receiver.field),
                        nominal: receiver.nominal.clone(),
                        fields,
                    },
                }])
            }
        }
    }

    fn local_call(
        &mut self,
        method_receiver: ReceiverLayout,
        receiver: Node,
        method: &str,
        args: &[J],
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        self.local_call_bound(method_receiver, receiver, method, args, scope, None)
    }

    fn local_call_bound(
        &mut self,
        method_receiver: ReceiverLayout,
        receiver: Node,
        name: &str,
        args: &[J],
        scope: &Scope,
        selected: Option<String>,
    ) -> Option<(Domain, Node)> {
        let actual = self.program.classes().get(method_receiver.layout())?;
        let lexical = if matches!(&receiver, Node::Var { name } if name == "this")
            && crate::admission::source_class_chain(self.program, actual)
                .skip(1)
                .any(|owner| std::ptr::eq(owner, self.owner))
        {
            self.owner
        } else {
            actual
        };
        let (declared, source_key, signature) = if let Some(key) = selected {
            // The key is derived from this very name and arity, so the
            // selected method always matches the call site.
            let (owner, _) = key.rsplit_once('.')?;
            let owner = self.program.find_class(owner)?;
            let method = crate::admission::method_for_key(owner, &key)?;
            (owner, key, method)
        } else {
            crate::admission::named_method_for_arity(lexical, name, args.len())
                .map(|(key, method)| (lexical, key, method))
                .or_else(|| {
                    crate::admission::inherited_instance_method(
                        self.program,
                        self.owner,
                        lexical,
                        name,
                        args.len(),
                    )
                })?
        };
        let (owner, key, method) = if std::ptr::eq(declared, actual) {
            (actual, source_key, signature)
        } else {
            let key =
                crate::admission::selected_class_method(self.program, actual, declared, signature)?;
            let (owner, _) = key.rsplit_once('.')?;
            let owner = self.program.find_class(owner)?;
            let method = crate::admission::method_for_key(owner, &key)?;
            (owner, key, method)
        };
        // Admission already proved this call binds an instance method; a
        // static method invoked through a receiver is refused before lowering.
        let actuals = args
            .iter()
            .zip(method.params())
            .map(|(arg, (ty, name))| {
                self.destination_expression(
                    arg,
                    scope,
                    self.formal_domain(owner, method, ty, name)?,
                )
            })
            .collect::<Option<Vec<_>>>()
            .or_else(|| self.refuse("NORM-PROJECT", "Java argument type mismatch"))?;
        if method.is_native() {
            let returns = self.local_domain(method.return_type())?;
            return Some((
                returns,
                Node::UnavailableCall {
                    location: self.entry_locator.into(),
                    target: key,
                    returns: returns.ty(),
                    operands: std::iter::once(receiver).chain(actuals).collect(),
                    check_object_receiver: true,
                },
            ));
        }
        let file = Path::new(owner.source_file())
            .strip_prefix(self.root)
            .expect_invariant("a source file lives under the project root")
            .to_str()
            .expect_invariant("a source path under the project root is UTF-8");
        let prior_owner = std::mem::replace(&mut self.owner, owner);
        let prior_source = std::mem::replace(&mut self.source, file);
        let prior_instance = std::mem::replace(&mut self.instance, true);
        let prior_receiver = self.receiver_layout.replace(method_receiver);
        let prior_state = std::mem::take(&mut self.state_domains);
        let runtime_key = self.ir_function_key(&key);
        let result = self.function(method, &key);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.receiver_layout = prior_receiver;
        self.state_domains = prior_state;
        let args = std::iter::once(receiver).chain(actuals).collect();
        Some((result?, method_receiver.invoke(runtime_key, args)))
    }

    fn generic_constructor_receiver(
        &self,
        owner: &simulator_parser::JavaClass,
    ) -> Option<GenericLayout> {
        let ReceiverLayout::GenericProduct(layout) = self.receiver_layout? else {
            return None;
        };
        self.generic_products.borrow()[layout.specialization]
            .declared_in(owner)
            .then_some(layout)
    }

    fn lower_generic_super(
        &mut self,
        layout: GenericLayout,
        parent: &'a simulator_parser::JavaClass,
    ) -> Option<Option<(String, Domain)>> {
        let child = self.program.classes().get(layout.class)?;
        match crate::admission::generic_product::zero_argument_super(child, parent)? {
            Some(target) => self
                .lower_receiver_callable(ReceiverLayout::GenericProduct(layout), &target)
                .map(Some),
            None => Some(None),
        }
    }

    fn lower_receiver_callable(
        &mut self,
        method_receiver: ReceiverLayout,
        target: &str,
    ) -> Option<(String, Domain)> {
        let (owner, _) = target.rsplit_once('.')?;
        let owner = self.program.find_class(owner)?;
        let method = crate::admission::method_for_key(owner, target)?;
        let file = Path::new(owner.source_file())
            .strip_prefix(self.root)
            .expect_invariant("a source file lives under the project root")
            .to_str()
            .expect_invariant("a source path under the project root is UTF-8");
        let prior_owner = std::mem::replace(&mut self.owner, owner);
        let prior_source = std::mem::replace(&mut self.source, file);
        let prior_instance = std::mem::replace(&mut self.instance, true);
        let prior_receiver = self.receiver_layout.replace(method_receiver);
        let prior_state = std::mem::take(&mut self.state_domains);
        let key = self.ir_function_key(target);
        let returns = self.function(method, target);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.receiver_layout = prior_receiver;
        self.state_domains = prior_state;
        Some((key, returns?))
    }

    fn lower_virtual_target(
        &mut self,
        receiver: ReceiverLayout,
        target: &str,
    ) -> Option<(String, Domain)> {
        let key = self.receiver_function_key(receiver, target);
        if let Some(&returns) = self.visiting.get(&key) {
            // A candidate can point to a body still being lowered. The
            // acquired receiver selects the actual call at execution time.
            return Some((key, returns));
        }
        self.lower_receiver_callable(receiver, target)
    }

    fn virtual_call(
        &mut self,
        interface: Domain,
        receiver: Node,
        member: &str,
        args: &[J],
        scope: &Scope,
        site: &J,
    ) -> Option<(Domain, Node)> {
        let contract = Self::interface_contract(self.program, interface)?;
        let interface = crate::admission::specialized_interface(self.program, &contract)?;
        let signature = (crate::admission::interface_call_signature(
            self.program, interface, member, args.len(), self.evidence.call_site_bindings.selected(site),
        )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1631:25", None, None));
        let args = args
            .iter()
            .zip(signature.params())
            .map(|(arg, (ty, _))| self.destination_expression(arg, scope, self.local_domain(ty)?))
            .collect::<Option<Vec<_>>>()?;
        let mut returns = self.local_domain(signature.return_type())?;
        if !matches!(
            returns,
            Domain::Unit
                | Domain::Integer
                | Domain::Bool
                | Domain::Text
                | Domain::NativeDecimal
                | Domain::WideValue
                | Domain::Object(_)
        ) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1718:11", None, None)
        }
        let mut targets = BTreeMap::new();
        let mut final_targets = BTreeSet::new();
        for (idx, owner) in self.program.classes().iter().enumerate() {
            if owner.is_interface()
                || !crate::admission::implements_specialization(self.program, owner, &contract)
            {
                continue;
            }
            let target =
                crate::admission::selected_interface_method(self.program, owner, signature)?;
            let (entry, actual) =
                self.lower_virtual_target(ReceiverLayout::Object(idx), &target)?;
            match (returns, actual) {
                (Domain::Text, Domain::NullableText) | (Domain::NullableText, Domain::Text) => {
                    // Both use text in the kernel. Preserve the possibility of
                    // null until the selected result can be checked on its path.
                    returns = Domain::NullableText;
                }
                // Admission proved the concrete return is assignable to the
                // declared class. Its same acquired reference crosses the call.
                (Domain::Object(_), Domain::Object(_)) => {}
                (expected, actual) if ({ normalizer_feedback::expect_condition(expected == actual, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1738:39"); true }) => {}
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1739:22", None, None),
            }
            let nominal = owner.full_name();
            if owner.is_final() {
                final_targets.insert(nominal.clone());
            }
            targets.insert(nominal, entry);
        }
        Some((
            returns,
            Node::InvokeVirtual {
                targets,
                final_targets,
                receiver: Box::new(receiver),
                args,
                returns: returns.ty(),
            },
        ))
    }

    fn class_call(
        &mut self,
        declaring_receiver: ReceiverLayout,
        receiver: Node,
        member: &str,
        args: &[J],
        scope: &Scope,
        selected: Option<&str>,
    ) -> Option<(Domain, Node)> {
        let layout = declaring_receiver.layout();
        let declared = self.program.classes().get(layout)?;
        let generic = match declaring_receiver {
            ReceiverLayout::GenericProduct(product) => Some(product),
            _ => None,
        };
        let program = self.program;
        let specialization = generic
            .map(|product| self.generic_products.borrow()[product.specialization].source_type());
        let candidates = program.classes().iter().enumerate().filter(|(_, class)| {
            !class.is_abstract()
                && crate::admission::source_class_chain(program, class)
                    .any(|ancestor| std::ptr::eq(ancestor, declared))
                && (std::ptr::eq(*class, declared)
                    || specialization.as_ref().is_none_or(|ty| {
                        crate::admission::generic_product::assignable_to_specialization(
                            program,
                            &JavaType::Class(class.full_name()),
                            ty,
                        )
                    }))
        });
        if !declared.is_abstract() && candidates.clone().nth(1).is_none() {
            return self.local_call_bound(
                declaring_receiver,
                receiver,
                member,
                args,
                scope,
                selected.map(str::to_owned),
            );
        }
        let (declaring, signature) = if let Some(key) = selected {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1798:66", None, None)
        } else {
            crate::admission::named_method_for_arity(declared, member, args.len())
                .map(|(_, signature)| (declared, signature))
                .or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1805:29", None, None))?
        };
        let args = args
            .iter()
            .zip(signature.params())
            .map(|(arg, (ty, name))| {
                self.destination_expression(
                    arg,
                    scope,
                    if let Some(concrete) = self.receiver_type_argument(declaring_receiver, declaring, ty) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1816:108", None, None) } else {
                        self.formal_domain(declaring, signature, ty, name)?
                    },
                )
            })
            .collect::<Option<Vec<_>>>()?;
        let mut targets = BTreeMap::new();
        let mut final_targets = BTreeSet::new();
        let mut returns =
            self.receiver_return_domain(Some(declaring_receiver), declaring, signature)?;
        for (index, actual) in candidates {
            let target = crate::admission::selected_class_method(
                self.program,
                actual,
                declaring,
                signature,
            )?;
            let actual_receiver = generic.map_or(ReceiverLayout::Object(index), |mut product| {
                product.class = index;
                ReceiverLayout::GenericProduct(product)
            });
            let (function, actual_return) = self.lower_virtual_target(actual_receiver, &target)?;
            match (returns, actual_return) {
                (Domain::Text, Domain::NullableText) | (Domain::NullableText, Domain::Text) => {
                    returns = Domain::NullableText;
                }
                (declared, actual) if ({ normalizer_feedback::expect_condition(declared == actual, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1839:39"); true }) => {}
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1840:22", None, None),
            }
            let nominal = actual.full_name();
            if actual.is_final() {
                final_targets.insert(nominal.clone());
            }
            targets.insert(nominal, function);
        }
        Some((
            returns,
            Node::InvokeVirtual {
                targets,
                final_targets,
                receiver: Box::new(receiver),
                args,
                returns: returns.ty(),
            },
        ))
    }

    fn interface_contract(program: &JavaProgram, domain: Domain) -> Option<JavaType> {
        match domain {
            Domain::Interface(layout) => {
                Some(JavaType::Class(program.classes().get(layout)?.full_name()))
            }
            Domain::SpecializedInterface(interface, witness) => {
                let name = program.classes().get(interface)?.full_name();
                let args = program
                    .classes()
                    .get(witness)?
                    .interface_arguments(&name)
                    .to_vec();
                Some(JavaType::Generic(name, args))
            }
            _ => None,
        }
    }

    fn static_receiver_call(
        &mut self,
        holder: &'a simulator_parser::JavaClass,
        field: &str,
        name: &str,
        args: &[J],
        site: &J,
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let receiver = entry_binding::inert_call_receiver(self.program, holder, field)
            .expect_invariant("source admission proved the inert static receiver");
        let (owner, method, key) = receiver
            .method(
                self.program,
                self.owner,
                name,
                args.len(),
                self.evidence.call_site_bindings.selected(site),
            )
            .unwrap_or_else(|| {
                raise(
                    Unexpected,
                    "coverage blind spot: java-frontend/src/lower_to_ir/emit.rs:1032:1",
                    None,
                    None,
                )
            });
        let identity = format!(
            "{}#{}.{field}",
            Path::new(holder.source_file())
                .strip_prefix(self.root)
                .expect_invariant("a source file lives under the project root")
                .to_str()
                .expect_invariant("a source path under the project root is UTF-8"),
            holder.full_name()
        );
        let arguments = args
            .iter()
            .zip(method.params())
            .map(|(arg, (ty, name))| {
                self.destination_expression(
                    arg,
                    scope,
                    self.formal_domain(owner, method, ty, name)?,
                )
            })
            .collect::<Option<Vec<_>>>()?;
        let allocated = receiver.allocated;
        let nominal = allocated.full_name();
        let index = self
            .program
            .classes()
            .iter()
            .position(|class| std::ptr::eq(class, allocated))?;
        let layout = ReceiverLayout::Object(index);
        let mut fields = BTreeMap::new();
        for (name, initializer) in &receiver.fields.scalars {
            let member = allocated
                .fields()
                .iter()
                .find(|field| field.name() == name)?;
            let domain = self.field_domain(allocated, member)?;
            let value = self.destination_expression(initializer, &Scope::new(), domain)?;
            fields.insert(name.clone(), value);
        }
        for (name, link) in &receiver.fields.dependencies {
            let entry_binding::AssemblyObject::ConstructorArgument(index) = &link.object else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1942:95", None, None)
            };
            fields.insert(
                name.clone(),
                Node::AssemblyReference {
                    identity: format!("{identity}:argument:{index}"),
                    nominal: link.target_class.clone(),
                    fields: BTreeMap::new(),
                },
            );
        }
        let assembled = Node::AssemblyReference {
            identity: identity.clone(),
            nominal,
            fields,
        };
        let assembled = self.with_class_startup(holder, assembled, Ty::Ref)?;
        let arguments = std::iter::once(assembled).chain(arguments).collect();
        if method.is_native() {
            let returns = self.local_domain(method.return_type())?;
            return Some((
                returns,
                Node::UnavailableCall {
                    location: self.entry_locator.into(),
                    target: key,
                    returns: returns.ty(),
                    operands: arguments,
                    check_object_receiver: true,
                },
            ));
        }
        let old_public = self.public_receiver.replace(identity.clone());
        let old_wrapper = self.wrapper_receiver.replace(identity);
        let old_port_arguments =
            std::mem::replace(&mut self.port_arguments, receiver.fields.port_arguments);
        let lowered = self.lower_receiver_callable(layout, &key);
        self.public_receiver = old_public;
        self.wrapper_receiver = old_wrapper;
        self.port_arguments = old_port_arguments;
        let (function, returns) = lowered?;
        Some((returns, layout.invoke(function, arguments)))
    }

    fn assembled_port_source_call(
        &mut self,
        field: &str,
        target: &str,
        args: &[J],
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let argument = self.port_arguments.get(field)?;
        let (_, receiver) = self.public_receiver.as_deref()?.split_once('#')?;
        let port = self
            .owner
            .fields()
            .iter()
            .find(|declared| declared.name() == field)?;
        // Assembly certification requires an exact allocation for a concrete
        // port type. A constructor argument shared by two fields is one object.
        let JavaType::Class(nominal) = port.java_type() else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:1976:62", None, None)
        };
        let index = self
            .program
            .classes()
            .iter()
            .position(|class| class.full_name() == *nominal)?;
        let layout = ReceiverLayout::Object(index);
        let receiver = Node::AssemblyReference {
            identity: format!("{receiver}:argument:{argument}"),
            nominal: nominal.clone(),
            fields: self.assembled_dependency_fields(&self.program.classes()[index])?,
        };
        let (owner, _) = target.rsplit_once('.')?;
        let owner = self.program.find_class(owner)?;
        let method = crate::admission::method_for_key(owner, target)?;
        let args = args
            .iter()
            .zip(method.params())
            .map(|(arg, (ty, name))| {
                self.destination_expression(
                    arg,
                    scope,
                    self.formal_domain(owner, method, ty, name)?,
                )
            })
            .collect::<Option<Vec<_>>>()?;
        let (function, returns) = self.lower_receiver_callable(layout, target)?;
        Some((
            returns,
            layout.invoke(function, std::iter::once(receiver).chain(args).collect()),
        ))
    }

    fn lower_instance_initialization(
        &mut self,
        scope: &Scope,
        key: &str,
        steps: &mut Vec<Action>,
    ) -> Option<()> {
        let owner = self.owner;
        let fields = owner.fields();
        let boundaries = owner
            .instance_initializers()
            .iter()
            .map(|(before, block)| (*before, Some(block.as_slice())))
            .chain(std::iter::once((fields.len(), None)));
        let mut next_field = 0;
        for (index, (fields_before, block)) in boundaries.enumerate() {
            steps.extend(
                self.instance_field_initializers(owner, &fields[next_field..fields_before])?
                    .into_iter()
                    .map(|(field, value)| Action::StoreObjectField {
                        object: Node::Var {
                            name: "this".into(),
                        },
                        field,
                        value,
                    }),
            );
            if let Some(block) = block {
                let receiver = *scope.get("this")?;
                let function =
                    self.lower_instance_initializer_block(block, receiver, key, index)?;
                steps.push(Action::Discard {
                    value: Node::InvokeObject {
                        function,
                        args: vec![Node::Var {
                            name: "this".into(),
                        }],
                    },
                });
            }
            next_field = fields_before;
        }
        Some(())
    }

    fn lower_instance_initializer_block(
        &mut self,
        block: &[S],
        receiver: Domain,
        constructor: &str,
        index: usize,
    ) -> Option<String> {
        // A fresh frame prevents block locals from colliding with constructor
        // parameters or pre-super locals. The same receiver crosses the call.
        let mut scope = Scope::from([("this".into(), receiver)]);
        let (mut steps, exits) = self.statements(block, &mut scope, Domain::Unit, constructor)?;
        if {
            normalizer_feedback::expect_condition(!exits, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2049:12");
            true
        } {
            steps.push(unit_return());
        }
        let function = format!(
            "{}:<initializer:{index}>",
            self.ir_function_key(constructor)
        );
        self.functions.insert(
            function.clone(),
            Function {
                params: vec![Parameter {
                    name: "this".into(),
                    typ: self.signature_type(receiver)?,
                }],
                returns: Domain::Unit.wire().into(),
                origin: Origin {
                    path: self.source.into(),
                    excerpt: "instance initializer".into(),
                },
                body: Node::Action {
                    returns: Ty::Unit,
                    steps,
                },
            },
        );
        Some(function)
    }

    // Static validation has already proved the initializer's legal type and
    // range. Emit its operation, not the value used in that proof.
    fn instance_field_initializers(
        &mut self,
        owner: &'a simulator_parser::JavaClass,
        fields: &'a [simulator_parser::JavaField],
    ) -> Option<Vec<(String, Node)>> {
        fields
            .iter()
            .filter(|field| !field.is_static())
            .filter_map(|field| field.initializer().map(|init| (field, init)))
            .map(|(field, init)| {
                let domain = self.field_domain(owner, field)?;
                let value = self.expression(init, &Scope::new())?;
                Some((
                    field.name().into(),
                    Self::assignment(self.program, value, domain)?,
                ))
            })
            .collect()
    }

    fn constructor_for_site<T>(
        &self,
        owner: &'a simulator_parser::JavaClass,
        site: &T,
        arity: usize,
    ) -> Option<(String, &'a simulator_parser::JavaMethod)> {
        if let Some(key) = self.evidence.call_site_bindings.selected(site) {
            return Some((
                key.to_owned(),
                crate::admission::method_for_key(owner, key)?,
            ));
        }
        crate::admission::constructor_for_arity(owner, arity)
    }

    fn object_field_defaults(
        &self,
        owner: &simulator_parser::JavaClass,
        product: Option<GenericLayout>,
    ) -> Option<BTreeMap<String, AdmittedConstant>> {
        crate::admission::source_fields(self.program, owner)
            .filter(|(_, field)| !field.is_static())
            .map(|(declaration, field)| {
                let domain = match product {
                    Some(layout) => self.generic_product_field_domain(layout, field.name())?,
                    None => self.instance_field_domain(declaration, field)?,
                };
                let default = match domain {
                    Domain::Integer | Domain::NativeDecimal => b::lit_int(0),
                    Domain::Bool => b::lit_bool(false),
                    // Text, references and the remaining admitted domains all
                    // start as an unset value.
                    _ => b::lit_null(),
                };
                Some((field.name().to_owned(), default.admit(domain.ty())))
            })
            .collect()
    }

    fn construct_product_object(&mut self, layout: GenericLayout, args: Vec<Node>) -> Option<Node> {
        let owner = self.program.classes().get(layout.class)?;
        let receiver = ReceiverLayout::GenericProduct(layout);
        let fields = self.object_field_defaults(owner, Some(layout))?;
        let constructor =
            if let Some((key, _)) = crate::admission::constructor_for_arity(owner, args.len()) {
                Some(self.lower_receiver_callable(receiver, &key)?)
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB emit:2340:20:2340:34:F",
                    None,
                    None,
                )
            };
        match constructor {
            Some((initializer, Domain::Unit)) => Some(Node::Construct {
                nominal: owner.full_name(),
                fields,
                initializer,
                args,
            }),
            None => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN emit:2388:21:2392:15:L",
                None,
                None,
            ),
            _ => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN emit:2393:18:2393:22:L",
                None,
                None,
            ),
        }
    }

    fn construct(
        &mut self,
        layout: usize,
        site: &J,
        source_args: &[J],
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let owner = self.program.classes().get(layout)?;
        if owner.is_record() && !owner.methods().iter().any(|m| m.is_constructor()) {
            // Record canonical arity and component types are already proved by
            // the admission pass before lowering; only the arguments remain.
            let arguments = source_args
                .iter()
                .zip(owner.fields())
                .map(|(argument, field)| {
                    let expected = self.field_domain(owner, field)?;
                    self.destination_expression(argument, scope, expected)
                })
                .collect::<Option<Vec<_>>>()?;
            return Some((
                Domain::Object(layout),
                Node::ConstructRecord {
                    nominal: owner.full_name(),
                    arguments,
                    field_arguments: owner
                        .fields()
                        .iter()
                        .enumerate()
                        .map(|(index, field)| (field.name().into(), index))
                        .collect(),
                },
            ));
        }
        let product = self.inherited_product_layout(layout);
        let fields = self.object_field_defaults(owner, product)?;
        let domain = Domain::Object(layout);
        if !owner.methods().iter().any(|method| method.is_constructor()) {
            return source_args.is_empty().then_some((
                domain,
                Node::NewObject {
                    nominal: owner.full_name(),
                    fields,
                    initializers: self.instance_field_initializers(owner, owner.fields())?,
                },
            ));
        }
        let (key, constructor) = self.constructor_for_site(owner, site, source_args.len())?;
        let args = source_args
            .iter()
            .zip(constructor.params())
            .map(|(source, (ty, _))| {
                if product.is_some() {
                    return self.destination_expression(
                        source,
                        scope,
                        self.product_value_domain(ty)?,
                    );
                }
                Self::assignment(
                    self.program,
                    self.expression(source, scope)?,
                    self.local_domain(ty)?,
                )
            })
            .collect::<Option<Vec<_>>>()?;
        let file = Path::new(owner.source_file())
            .strip_prefix(self.root)
            .expect_invariant("a source file lives under the project root")
            .to_str()
            .expect_invariant("a source path under the project root is UTF-8");
        let prior_owner = std::mem::replace(&mut self.owner, owner);
        let prior_source = std::mem::replace(&mut self.source, file);
        let prior_instance = std::mem::replace(&mut self.instance, true);
        let receiver = product.map_or(
            ReceiverLayout::Object(layout),
            ReceiverLayout::GenericProduct,
        );
        let prior_receiver = self.receiver_layout.replace(receiver);
        let prior_state = std::mem::take(&mut self.state_domains);
        let initializer = self.ir_function_key(&key);
        let result = self.function(constructor, &key);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.receiver_layout = prior_receiver;
        self.state_domains = prior_state;
        (result? == Domain::Unit).then_some((
            domain,
            Node::Construct {
                nominal: owner.full_name(),
                fields,
                initializer,
                args,
            },
        ))
    }

    fn projected_row_domain(&self, ty: &JavaType) -> Option<Domain> {
        let element = match ty {
            JavaType::Array(item) => item.as_ref(),
            // List declarations never reach lowering: admission refuses the
            // java.util.List binding before this point.
            _ => return None,
        };
        let JavaType::Class(owner) = element else {
            return None;
        };
        let index = self
            .program
            .classes()
            .iter()
            .position(|row| row.full_name() == *owner)?;
        self.row_layout(index)?;
        Some(Domain::Rows(index))
    }

    fn row_layout(&self, row: usize) -> Option<normalizer_ir::local::relation::RowLayout> {
        use normalizer_ir::local::relation::RowLayout;
        let row = self.program.classes().get(row)?;
        // The row shape (no superclass, no static field) is already refused by
        // the source admission pass before lowering.
        let mut fields = BTreeMap::new();
        let mut nullable_text = BTreeSet::new();
        for field in row.fields() {
            let domain = Domain::declared(field.java_type(), self.program)?;
            if domain == Domain::Text && crate::admission::nullable_text_field(row, field) {
                nullable_text.insert(field.name().into());
            }
            fields.insert(field.name().into(), domain.ty());
        }
        Some(RowLayout {
            fields,
            nullable_text,
        })
    }

    fn record_query_layout(&self, row: usize) -> Option<normalizer_ir::local::relation::RowLayout> {
        use normalizer_ir::local::relation::RowLayout;
        let record = self.program.classes().get(row)?;
        let mut fields = BTreeMap::new();
        let mut nullable_text = BTreeSet::new();
        for field in record.fields() {
            let domain = self.field_domain(record, field)?;
            // Nested and wide fields remain in the public type. Row
            // expressions bind scalar columns, and eager paths bind separately.
            if matches!(domain, Domain::Object(_) | Domain::WideValue) {
                continue;
            }
            if domain == Domain::NullableText {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2307:47", None, None)
            }
            fields.insert(field.name().into(), domain.ty());
        }
        Some(RowLayout {
            fields,
            nullable_text,
        })
    }

    fn record_field_types(
        &self,
        layout: usize,
        active: &mut BTreeSet<usize>,
    ) -> Option<BTreeMap<String, Ty>> {
        if !active.insert(layout) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2320:35", None, None)
        }
        let declaration = self.program.classes().get(layout)?;
        let fields = declaration
            .fields()
            .iter()
            .filter(|field| !field.is_static())
            .map(|field| {
                let ty = match self.field_domain(declaration, field)? {
                    Domain::Object(child) => {
                        Ty::Record(normalizer_ir::executable::RecordFields::required(
                            self.record_field_types(child, active)?,
                        ))
                    }
                    domain => domain.ty(),
                };
                Some((field.name().to_owned(), ty))
            })
            .collect();
        active.remove(&layout);
        fields
    }

    fn forward_counter_writes(
        statements: &[S],
        name: &str,
        step: i128,
        at: Option<i128>,
        farthest: i128,
    ) -> Option<i128> {
        let later = |left: i128, right: i128| {
            if step.is_positive() {
                left.max(right)
            } else {
                left.min(right)
            }
        };
        statements.iter().try_fold(farthest, |farthest, statement| match statement {
            S::Assign {
                target: J::Ident(slot),
                value,
                ..
            } if slot == name => {
                if let Some(delta) = crate::admission::fixed_for::counter_assignment_stride(value, name) {
                    (({ normalizer_feedback::expect_condition(delta.signum() == step.signum(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2348:22"); true }) || delta == 0).then_some(farthest + delta)
                } else {
                    at.zip(crate::admission::integer_token(value).map(i128::from))
                        .filter(|(old, new)| (new - old) * step >= 0)
                        .map(|(_, new)| later(farthest, new))
                }
            }
            S::Block(body) => Self::forward_counter_writes(body, name, step, at, farthest),
            S::Switch { selector, cases, default, default_accepts_null, fall_through, .. } => {
                // Every possible entry sees one evaluated selector. Visiting
                // all groups bounds any suffix that falls through.
                let (slot, op) = crate::admission::source_local_update(selector)?;
                if slot != name || ({ normalizer_feedback::expect_condition(matches!(op, U::PreInc | U::PostInc) != step.is_positive(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2360:36"); false }) {
                    return None;
                }
                simulator_parser::ast::SwitchFallThrough::ordered_groups(
                    fall_through.as_ref(), cases, default, *default_accepts_null,
                ).into_iter().try_fold(farthest + step.signum(), |bound, (_, body)| {
                    Self::forward_counter_writes(body, name, step, None, bound)
                })
            }
            S::Try { resource: None, body, catches, finally_block } => {
                let protected = Self::forward_counter_writes(body, name, step, at, farthest)?;
                let after_handler = catches.iter().try_fold(protected, |bound, handler| {
                    let caught = (Self::forward_counter_writes(
                        handler.body(), name, step, None, protected,
                    )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2256:34", None, None));
                    Some(later(bound, caught))
                })?;
                Self::forward_counter_writes(
                    finally_block.as_deref().unwrap_or_default(), name, step, None, after_handler,
                )
            }
            S::For { init, cond, update, .. } => {
                let header = (crate::admission::fixed_for::FixedFor::from_updates(
                    init.as_deref(), cond.as_ref(), update,
                )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2266:30", None, None));
                // A zero-trip loop still executes its initialization.
                (header.count == 0 && header.assigns_outer && ({ normalizer_feedback::expect_condition(header.counter == name, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2386:63"); true })
                    && (header.start - farthest).signum() * step.signum() >= 0)
                    .then_some(header.start)
            }
            S::If {
                cond,
                then_block,
                else_block,
            } => {
                let equality = match cond {
                    J::BinOp {
                        op: B::Eq,
                        left,
                        right,
                    } if matches!(left.as_ref(),J::Ident(slot) if slot==name) => {
                        crate::admission::integer_token(right).map(i128::from)
                    }
                    J::BinOp {
                        op: B::Eq,
                        left,
                        right,
                    } if matches!(right.as_ref(),J::Ident(slot) if slot==name) => {
                        crate::admission::integer_token(left).map(i128::from)
                    }
                    _ => None,
                };
                let yes = Self::forward_counter_writes(
                    then_block, name, step, equality.or(at), farthest,
                )?;
                let no = Self::forward_counter_writes(
                    else_block.as_deref().unwrap_or_default(), name, step, at, farthest,
                )?;
                Some(later(yes, no))
            }
            S::Assign {
                target: J::Ident(_),
                ..
            }
            | S::VarDecl { .. }
            | S::Throw(_) => Some(farthest),
            _ => None,
        })
    }

    fn assigns_source_local(seq: &[S], name: &str) -> bool {
        seq.iter().any(|node| match node {
            S::Assign {
                target: J::Ident(other),
                ..
            } => other == name,
            S::If {
                then_block,
                else_block,
                ..
            } => {
                Self::assigns_source_local(then_block, name)
                    || else_block
                        .as_ref()
                        .is_some_and(|block| Self::assigns_source_local(block, name))
            }
            S::Block(block) => Self::assigns_source_local(block, name),
            _ => false,
        })
    }

    fn nominal_test_targets(&self, target: &JavaType) -> Option<BTreeSet<String>> {
        let JavaType::Class(name) = target else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2452:49", None, None)
        };
        self.program.find_class(name)?;
        Some(
            self.program
                .classes()
                .iter()
                .filter(|owner| {
                    crate::admission::source_class_chain(self.program, owner)
                        .any(|class| class.full_name() == *name)
                        || crate::admission::implements_specialization(self.program, owner, target)
                })
                .map(|owner| owner.full_name())
                .collect(),
        )
    }

    fn register_product(
        &self,
        class: usize,
        product: crate::admission::generic_product::InstantiatedProduct<'a>,
    ) -> GenericLayout {
        let mut products = self.generic_products.borrow_mut();
        let specialization = products
            .iter()
            .position(|prior| prior.same_specialization(&product))
            .unwrap_or_else(|| {
                let index = products.len();
                products.push(product);
                index
            });
        GenericLayout {
            class,
            specialization,
        }
    }

    fn inherited_product_layout(&self, class: usize) -> Option<GenericLayout> {
        let owner = self.program.classes().get(class)?;
        let parent =
            crate::admission::source_class_chain(self.program, owner).find_map(|child| {
                crate::admission::generic_product::specialized_supertype(self.program, child)
            })?;
        Some(self.register_product(class, parent))
    }

    fn receiver_type_argument(
        &self,
        receiver: ReceiverLayout,
        owner: &simulator_parser::JavaClass,
        ty: &JavaType,
    ) -> Option<JavaType> {
        let ReceiverLayout::GenericProduct(layout) = receiver else {
            return None;
        };
        let products = self.generic_products.borrow();
        let proof = &products[layout.specialization];
        proof
            .declared_in(owner)
            .then(|| proof.substitute(ty))
            .flatten()
    }

    fn local_domain(&self, ty: &JavaType) -> Option<Domain> {
        if crate::admission::native_text_map_type(self.program, ty) {
            return Some(Domain::LocalTextMap);
        }
        let name = match ty {
            JavaType::Void | JavaType::Primitive(_) | JavaType::Platform(_) => {
                return Domain::declared(ty, self.program);
            }
            JavaType::Array(element) => {
                return Domain::declared(ty, self.program)
                    .or_else(|| self.declared_row_owner(element).map(Domain::RecordArray))
                    .or_else(|| {
                        crate::admission::supported_reference_array_component(self.program, element)
                            .then_some(Domain::ReferenceArrayView)
                    });
            }
            JavaType::Generic(owner, _) => {
                if let Some(interface) = crate::admission::specialized_interface(self.program, ty) {
                    let declaration = self
                        .program
                        .classes()
                        .iter()
                        .position(|c| c.full_name() == interface.full_name())?;
                    let witness = self.program.classes().iter().position(|c| {
                        !c.is_interface()
                            && crate::admission::implements_specialization(self.program, c, ty)
                    })?;
                    return Some(Domain::SpecializedInterface(declaration, witness));
                }
                let proof = crate::admission::generic_product::instantiated(self.program, ty)?;
                let class = self
                    .program
                    .classes()
                    .iter()
                    .position(|class| class.full_name() == *owner)?;
                return Some(Domain::GenericProduct(self.register_product(class, proof)));
            }
            JavaType::Class(name) => name,
        };
        if let Some(domain) = Domain::declared(ty, self.program) {
            return Some(domain);
        }
        let (id, class) = self
            .program
            .classes()
            .iter()
            .enumerate()
            .find(|(_, class)| class.full_name() == *name)?;
        if class.full_name() == self.entry_owner && self.public_receiver.is_some() {
            return Some(Domain::Object(id));
        }
        if class.is_interface() {
            // A declaration-only interface supplies reference identity, not
            // a dispatch or type-specialization contract. In particular a
            // null reference needs no instantiation of unused generic methods.
            let dispatchable = crate::admission::specialized_interface(self.program, ty)
                .is_some_and(|declaration| declaration.type_parameters().is_empty());
            return (dispatchable
                || crate::admission::abstract_interface_declarations(self.program, class))
            .then_some(Domain::Interface(id));
        }
        // Class and field shapes are already validated by the source admission
        // pass before lowering, so a referenced class that reaches this point
        // is an admitted object carrier.
        Some(Domain::Object(id))
    }

    fn field_domain(
        &self,
        class: &simulator_parser::JavaClass,
        field: &simulator_parser::JavaField,
    ) -> Option<Domain> {
        if matches!(field.java_type(),JavaType::Class(name) if name==&self.entry_owner)
            && self.public_receiver.is_some()
        {
            let index = self
                .program
                .classes()
                .iter()
                .position(|class| class.full_name() == self.entry_owner)?;
            return Some(Domain::Object(index));
        }
        let domain = Domain::declared(field.java_type(), self.program).or_else(|| {
            self.declared_record_owner(field.java_type())
                .map(Domain::Object)
        })?;
        if domain == Domain::Text && crate::admission::nullable_text_field(class, field) {
            return Some(Domain::NullableText);
        }
        Some(domain)
    }

    fn instance_field_domain(
        &self,
        class: &simulator_parser::JavaClass,
        field: &simulator_parser::JavaField,
    ) -> Option<Domain> {
        self.field_domain(class, field).or_else(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2594:52", None, None) })
    }

    fn layout_field(&self, layout: usize, field: &str) -> Option<Domain> {
        let class = self.program.classes().get(layout)?;
        let (declaration, member) = crate::admission::source_field(self.program, class, field)
            .filter(|(_, member)| !member.is_static())?;
        self.instance_field_domain(declaration, member)
    }

    fn assembly_member<'j>(&self, expression: &'j J, scope: &Scope) -> Option<&'j str> {
        if self.receiver_layout.is_some() || self.owner.full_name() != self.entry_owner {
            return None;
        }
        Some(match expression {
            J::Ident(name) if !scope.contains_key(name) => name,
            J::FieldAccess { target, field } if matches!(target.as_ref(),J::Ident(name) if name=="this") => {
                field
            }
            _ => return None,
        })
    }

    fn bound_assembly(&self, expression: &J, scope: &Scope) -> Option<&BoundAssembly> {
        self.assembly.get(self.assembly_member(expression, scope)?)
    }

    fn bound_assembled_scalar(&self, expression: &J, scope: &Scope) -> Option<&(Domain, Node)> {
        self.assembled_scalars
            .get(self.assembly_member(expression, scope)?)
    }

    fn entry_field(&self, expression: &J, scope: &Scope) -> Option<String> {
        let name = match expression {
            J::Ident(name) => {
                if scope.contains_key(name) {
                    normalizer_feedback::unreachable!(
                        "local reads and writes resolve before entry state fields"
                    );
                }
                name
            }
            J::FieldAccess { target, field } if matches!(target.as_ref(), J::Ident(name) if name == "this") => {
                field
            }
            _ => return None,
        };
        self.state_domains.contains_key(name).then(|| name.clone())
    }

    fn constant(domain: Domain, value: LiteralOperand) -> (Domain, Node) {
        (domain, Node::Const(value.admit(domain.ty())))
    }

    fn object_implements_interface(
        program: &JavaProgram,
        layout: usize,
        interface: Domain,
    ) -> bool {
        let Some(contract) = Self::interface_contract(program, interface) else {
            return false;
        };
        program.classes().get(layout).is_some_and(|class| {
            crate::admission::implements_specialization(program, class, &contract)
        })
    }

    fn assignment(program: &JavaProgram, value: (Domain, Node), expected: Domain) -> Option<Node> {
        match value {
            (actual, node) if actual == expected => Some(node),
            (actual, node)
                if expected == Domain::WideValue && actual.integral_array_nominal().is_some() =>
            {
                Some(Node::AsWideArrayReference {
                    value: Box::new(node),
                    nominal: actual.integral_array_nominal()?.into(),
                })
            }
            (Domain::Boxed(_), node) if ({ normalizer_feedback::expect_condition(expected == Domain::WideValue, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2677:41"); false }) => Some(node),
            (actual @ Domain::Boxed(_), node) if ({ normalizer_feedback::expect_condition(expected == actual.primitive_operand(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2678:50"); true }) => {
                Some(actual.unbox(node).1)
            }
            (actual, node)
                if matches!(expected, Domain::Boxed(_))
                    && (actual == Domain::NullReference || ({ normalizer_feedback::expect_condition(actual == expected.primitive_operand(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2683:60"); true })) =>
            {
                Some(Node::AsWideValue { value: Box::new(node) })
            }
            (Domain::Object(actual), node)
                if matches!(expected, Domain::Object(target)
                    if ({ normalizer_feedback::expect_condition(crate::admission::source_class_chain(program, &program.classes()[actual])
                        .any(|class| class.full_name() == program.classes()[target].full_name()), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2566:24"); true }))
                    || Self::object_implements_interface(program, actual, expected) =>
            {
                Some(node)
            }
            (Domain::RecordArray(_), node) if ({ normalizer_feedback::expect_condition(expected == Domain::ReferenceArrayView, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2695:47"); true }) => Some(node),
            (Domain::KnownWideReference, node) => Some(node),
            (Domain::NullReference, node) if matches!(expected,
                Domain::Object(_) | Domain::GenericProduct(_) | Domain::Interface(_) | Domain::SpecializedInterface(_, _)
            ) => Some(node),
            (Domain::NullReference, _) if ({ normalizer_feedback::expect_condition(expected == Domain::TextArray, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2700:43"); false }) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2700:76", None, None) }
            (Domain::NullReference, _) if expected == Domain::LocalTextMap => Some(Node::TextMapNull),
            (Domain::NullReference, _) if expected == Domain::NullableText => {
                Some(Self::constant(expected, b::lit_null()).1)
            }
            (
                Domain::Text
                | Domain::NullableText
                | Domain::NullReference
                | Domain::Object(_)
                | Domain::GenericProduct(_)
                | Domain::Interface(_)
                | Domain::Integer
                | Domain::NativeDecimal
                | Domain::Bool,
                node,
            ) if expected == Domain::WideValue =>
            {
                Some(Node::AsWideValue {
                    value: Box::new(node),
                })
            }
            (Domain::Text, node) => Some(node),
            (Domain::Integer, node) if ({ normalizer_feedback::expect_condition(expected == Domain::NativeDecimal, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2724:40"); true }) => {
                Some(Node::WidenInteger {
                    value: Box::new(node),
                })
            }
            _ => None,
        }
    }

    fn checked_value(&mut self, expression: &J, scope: &Scope, expected: Domain) -> Option<Node> {
        let (actual, value) = self.expression(expression, scope)?;
        if actual == Domain::NullableText && expected == Domain::Text {
            return Some(Node::AssertPresentText {
                value: Box::new(value),
            });
        }
        Self::assignment(self.program, (actual, value), expected)
    }

    fn primitive_expression(&mut self, expression: &J, scope: &Scope) -> Option<(Domain, Node)> {
        let (domain, value) = self.expression(expression, scope)?;
        Some(domain.unbox(value))
    }

    fn destination_expression(
        &mut self,
        expression: &J,
        scope: &Scope,
        expected: Domain,
    ) -> Option<Node> {
        if let J::Ternary {
            cond,
            then_expr,
            else_expr,
        } = expression
        {
            if matches!(expected, Domain::Boxed(_))
                && matches!(
                    (then_expr.as_ref(), else_expr.as_ref()),
                    (J::Lit(JavaLit::Null), _) | (_, J::Lit(JavaLit::Null))
                )
                || matches!(
                    expected,
                    Domain::Interface(_)
                        | Domain::SpecializedInterface(_, _)
                        | Domain::WideValue
                        | Domain::GenericProduct(_)
                )
            {
                // The static type check already proved the condition boolean.
                let (Domain::Bool, cond) = self.primitive_expression(cond, scope)? else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2771:89", None, None)
                };
                let yes = self.destination_expression(then_expr, scope, expected)?;
                let no = self.destination_expression(else_expr, scope, expected)?;
                return Some(Node::If {
                    cond: Box::new(cond),
                    then: Box::new(yes),
                    otherwise: Box::new(no),
                });
            }
        }
        let acquired = self.expression(expression, scope)?;
        let value = if acquired.0 == Domain::NullableText && expected == Domain::Text {
            Node::AssertPresentText {
                value: Box::new(acquired.1),
            }
        } else {
            self.bound_assignment(acquired, expected)?
        };
        Some(
            if let Some(storage) = self
                .evidence
                .call_site_bindings
                .compound_local_storage(expression)
            {
                Node::NarrowInteger {
                    storage,
                    value: Box::new(value),
                }
            } else {
                value
            },
        )
    }

    fn bound_assignment(&self, acquired: (Domain, Node), expected: Domain) -> Option<Node> {
        if let (Domain::Object(actual), Domain::GenericProduct(expected)) = (acquired.0, expected) {
            let source = JavaType::Class(self.program.classes()[actual].full_name());
            let target = self.generic_products.borrow()[expected.specialization].source_type();
            if {
                normalizer_feedback::expect_condition(crate::admission::generic_product::assignable_to_specialization(
                self.program, &source, &target,
            ), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit.rs:2802:16");
                true
            } {
                return Some(acquired.1);
            }
        }
        let integral_array = |domain| matches!(domain, Domain::Array | Domain::NonIntArray(_));
        if acquired.0 != expected
            && integral_array(acquired.0)
            && ({
                if integral_array(expected) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB emit:3060:68:3060:92:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
        {
            {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFN emit:3110:13:3113:14:L",
                    None,
                    None,
                )
            };
        }
        Self::assignment(self.program, acquired, expected)
    }

    fn native_number_join(left: Domain, right: Domain) -> Option<Domain> {
        use Domain::{Integer, NativeDecimal};
        match (left, right) {
            (Integer | NativeDecimal, NativeDecimal) | (NativeDecimal, Integer) => {
                Some(NativeDecimal)
            }
            _ => None,
        }
    }
}
