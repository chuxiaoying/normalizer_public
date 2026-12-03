//! Transitional Java front end for closed scalar functions and simple bound receivers.
//! This pass only reads declarations and emits the common execution nodes.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_feedback::Invariant as _;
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
    GenericTextProduct(usize),
    LocalTextMap,
}

impl Domain {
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
                Node::UnboxScalar { value: Box::new(value), scalar },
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
            Self::RecordArray(_) | Self::ReferenceArrayView => "seq<ref?>",
            Self::TextArray => "seq<text?>",
            Self::Object(_)
            | Self::Interface(_)
            | Self::SpecializedInterface(_, _)
            | Self::NullReference
            | Self::OrderedRow(_)
            | Self::GenericTextProduct(_) => "ref?",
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
            | Self::GenericTextProduct(_) => Ty::Ref,
            Self::ProjectedRecord(_) => {
                normalizer_feedback::unreachable!("external record retains its contract layout")
            }
            // Array, relation and map domains are local lowering artefacts; a
            // serialized value never carries them at these call sites.
            Self::NestedArray(_)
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
    fields: BTreeMap<String, AdmittedConstant>,
}

type Scope = BTreeMap<String, Domain>;

#[derive(Clone, Copy)]
enum ReceiverLayout {
    Object(usize),
    Receipt(usize),
}

impl ReceiverLayout {
    fn layout(self) -> usize {
        match self {
            Self::Object(layout) | Self::Receipt(layout) => layout,
        }
    }

    fn domain(self) -> Domain {
        match self {
            Self::Object(layout) => Domain::Object(layout),
            Self::Receipt(layout) => Domain::ProjectedRecord(layout),
        }
    }

    fn invoke(self, function: String, args: Vec<Node>) -> Node {
        match self {
            Self::Object(_) => Node::InvokeObject { function, args },
            Self::Receipt(_) => Node::Invoke { function, args },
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
    instance: bool,
    receiver_layout: Option<ReceiverLayout>,
    state_domains: Scope,
    public_receiver: Option<String>,
    port_arguments: BTreeMap<String, usize>,
    used_ports: BTreeMap<String, PortUse>,
    wrapper_receiver: Option<String>,
    next_scoped_slot: usize,
    source: &'a str,
    root: &'a Path,
    visiting: BTreeSet<String>,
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
        _ => return None,
    };
    Some(Node::EagerBoolean { operator, left, right })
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
        B::Div => return (Domain::NativeDecimal, Node::ExactDecimalQuotient { left, right }),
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
    (domain, Node::ExactDecimalBinary { operator, left, right })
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
        rejection.take().unwrap_or_else(|| graph_error("NORM-PROJECT", &entry.locator,
            "the adapter could not build a checked executable for the admitted source"))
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
        entry_owner: owner.full_name(),
        assembly: BTreeMap::new(),
        assembled_scalars: BTreeMap::new(),
        instance: entry.receiver.is_some(),
        receiver_layout: None,
        state_domains: Scope::new(),
        public_receiver,
        port_arguments: entry.receiver.as_ref()
            .map(|receiver| receiver.port_arguments.clone()).unwrap_or_default(),
        used_ports: BTreeMap::new(),
        wrapper_receiver: None,
        next_scoped_slot: 0,
        source,
        root: &entry.project_root,
        visiting: BTreeSet::new(),
        functions: BTreeMap::new(),
    };
    if let Some(receiver) = &entry.receiver {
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
                    return None;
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
                    return None;
                }
                lowering.state_domains.insert(field.name().into(), domain);
            } else if let Some(initializer) = receiver.assembled_scalar(field.name()) {
                let domain = lowering.field_domain(owner, field)?;
                let value = lowering.destination_expression(initializer, &Scope::new(), domain)?;
                lowering.assembled_scalars.insert(field.name().into(), (domain, value));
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
                let mut public = lowering.public_domain(domain)?;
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
        returns: lowering.public_domain(domain)?,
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
        if let Some(component) = domain.integral_array_component() {
            context.integral_array_components.parameters.insert(name.clone(), component);
        }
    }
    for parameter in entry_method
        .params()
        .iter()
        .map(|(ty, _)| ty)
        .chain([entry_method.return_type()])
    {
        if let Domain::Object(layout) = lowering.local_domain(parameter)? {
            lowering.register_public_layout(layout, &mut context)?;
        } else if let Domain::RecordArray(layout) = lowering.local_domain(parameter)? {
            lowering.register_record_tree(layout, &mut context, &mut BTreeSet::new())?;
        }
    }
    if let Some(receiver) = &entry.receiver {
        let (file, _) = entry.locator.split_once('#')?;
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
                context.integral_array_components.states.insert(name.clone(), component);
            }
        }
    }
    let mut ports = BTreeMap::new();
    for (id, used) in std::mem::take(&mut lowering.used_ports) {
        let PortUse { domain, location, contract, .. } = used;
        if let Domain::ProjectedRecord(layout) = domain {
            lowering.register_record_tree(layout, &mut context, &mut BTreeSet::new())?;
        }
        context.bind_external_location(id.clone(), location);
        context.declare_external_result(id.clone(), lowering.public_domain(domain)?);
        ports.insert(id, contract);
    }
    Some(LoweredGraph { functions: lowering.functions, context, ports })
}

impl<'a> Lowering<'a> {
    fn assembled_dependency_fields(
        &self,
        owner: &simulator_parser::JavaClass,
    ) -> Option<BTreeMap<String, AdmittedConstant>> {
        owner.fields().iter().map(|field| {
            let domain = self.field_domain(owner, field)?;
            let value = match field.initializer() {
                Some(J::Lit(JavaLit::Bool(value))) => b::lit_bool(*value),
                Some(J::Lit(JavaLit::Str(text))) => b::lit_str(text),
                Some(J::Lit(JavaLit::StrUnits(units))) => b::text_units(units.to_vec()),
                Some(J::Lit(JavaLit::Null)) => b::lit_null(),
                Some(value) => b::lit_int(crate::admission::admitted_integral_field_value(
                    field.java_type(), value,
                )?),
                None => match domain {
                    Domain::Integer => b::lit_int(0),
                    Domain::Bool => b::lit_bool(false),
                    Domain::Text | Domain::NullableText => b::lit_null(),
                    _ => return None,
                },
            };
            Some((field.name().to_owned(), value.admit(domain.ty())))
        }).collect()
    }

    fn refuse<T>(&self, code: &'static str, detail: impl Into<String>) -> Option<T> {
        // A caller may supply a broader diagnostic after a nested expression fails.
        self.rejection.borrow_mut().get_or_insert_with(|| graph_error(code, self.entry_locator, &detail.into()));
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
            return None;
        };
        self.program
            .classes()
            .iter()
            .enumerate()
            .find(|(_, c)| {
                !c.is_interface()
                    && c.supertype().is_none()
                    && c.full_name() == *name
            })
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
                    ) {
                        return None;
                    }
                    domain.public().to_owned()
                };
                Some((field.name().into(), ty))
            })
            .collect::<Option<Vec<_>>>()?;
        context.declare_nominal_type(declaration.full_name(), fields);
        Some(())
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
                | Domain::GenericTextProduct(_)
                | Domain::Boxed(_)
                | Domain::ReferenceArrayView
                | Domain::TextArray
        ) {
            return None;
        }
        Some(domain.public().to_owned())
    }

    fn ir_function_key(&self, source_key: &str) -> String {
        if let Some(receiver) = self.receiver_layout {
            let owner = self.program.classes()[receiver.layout()].full_name();
            let key = match receiver {
                ReceiverLayout::Object(_) => format!("owned:{owner}:{source_key}"),
                ReceiverLayout::Receipt(_) => format!("receipt:{owner}:{source_key}"),
            };
            // A static assembly may bind ports to a particular source field.
            // Keep equally typed methods on different assemblies distinct.
            if let Some(identity) = &self.wrapper_receiver {
                return format!("assembly:{identity}:{key}");
            }
            key
        } else {
            source_key.to_owned()
        }
    }

    fn formal_domain(
        &self,
        owner: &simulator_parser::JavaClass,
        method: &JavaMethod,
        ty: &JavaType,
        name: &str,
    ) -> Option<Domain> {
        let domain = match self.local_domain(ty)? {
            Domain::Interface(layout) if !self.instance || self.receiver_layout.is_none() => {
                if crate::admission::method_for_key(owner, self.entry_target)
                    .is_some_and(|entry| std::ptr::eq(entry, method))
                {
                    Domain::OpenInterface(layout)
                } else {
                    Domain::Interface(layout)
                }
            }
            domain => domain,
        };
        let nullable = match crate::admission::source_nullable_parameter(owner, method, name, ty) {
            Ok(nullable) => nullable,
            Err(detail) => raise(Unexpected, format_args!(
                "admitted parameter annotation became invalid: {}",
                detail
            ), None, None),
        };
        if nullable {
            match domain {
                Domain::Text => Some(Domain::NullableText),
                Domain::Decimal => Some(Domain::NullableDecimal),
                Domain::Object(_) | Domain::Array | Domain::WideValue | Domain::Boxed(_)
                | Domain::RecordArray(_) | Domain::ReferenceArrayView => Some(domain),
                _ => None,
            }
        } else {
            Some(domain)
        }
    }

    fn static_forward_target(&self, method: &JavaMethod) -> Option<(String, &'a JavaMethod)> {
        let [S::Return(Some(site @ J::MethodCall {
            target: None,
            method: member,
            args,
        }))] = method.body()? else {
            return None;
        };
        if !args.iter().all(|arg| matches!(
            arg, J::Ident(name) if method.params().iter().any(|(_, formal)| formal == name)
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
            if !callee.is_static()
                || callee.is_native()
                || self.functions.contains_key(&key)
                || self.visiting.contains(&key)
                || !discovered.insert(key.clone())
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
        let nullable_return = crate::admission::nullable_text_return(self.owner, method);
        let mut returns = if nullable_return {
            Domain::NullableText
        } else {
            self.local_domain(method.return_type())?
        };
        let returns_integer_array = matches!(returns, Domain::Array | Domain::NonIntArray(_));
        if matches!(returns, Domain::NestedArray(_) | Domain::RecordArray(_) | Domain::ReferenceArrayView)
            || (returns_integer_array && key == self.entry_target)
        {
            return None;
        }
        let runtime_key = self.ir_function_key(key);
        if self.functions.contains_key(&runtime_key) {
            return Some(returns);
        }
        if method.is_static() == self.instance
            || method
                .params()
                .iter()
                .any(|(ty, name)| self.formal_domain(self.owner, method, ty, name).is_none())
            || self.visiting.len() >= 128
            || !self.visiting.insert(runtime_key.clone())
        {
            return None;
        }
        if method.is_static() && self.receiver_layout.is_none() {
            self.prepare_static_forwarders(method)?;
        }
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
        let body = if let Some(Recurrence::Affine(proof)) = recurrence {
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
                                let (body, _) = self.statements(body, &mut lexical, returns, key)?;
                                let mut body = body.into_iter().rev();
                                let Action::Return { value: mut result } = body.next()? else {
                                    return None;
                                };
                                for action in body {
                                    let Action::Let { name, value } = action else {
                                        return None;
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
        } else if let Some(Recurrence::OneStep { stop, base, argument, increment }) = recurrence {
            let mut lexical = scope.clone();
            let (mut steps, _) = self.statements(
                std::slice::from_ref(stop), &mut lexical, returns, key,
            )?;
            let (_, argument) = self.expression(argument, &scope)?;
            let (_, base) = self.expression(base, &scope)?;
            let (_, increment) = self.expression(increment, &scope)?;
            // The proof places the actual recursive argument in the lower
            // base. It still executes before the callee's base and the addend.
            steps.push(Action::Discard { value: argument });
            steps.push(Action::Return {
                value: Node::Add { left: Box::new(base), right: Box::new(increment) },
            });
            Node::Action { returns: Ty::Integer, steps }
        } else {
            match method.body()? {
                [S::Return(Some(expression))] if !returns_integer_array => {
                    let (actual, value) = self.expression(expression, &scope)?;
                    if key == self.entry_target
                        && matches!((actual,returns),(Domain::ProjectedRecord(a),Domain::Object(b)) if a==b)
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
                        // Evaluate the explicit superclass call before
                        // this class's initializers. Keep prologue locals in scope.
                        if let Some(index) = statements.iter().position(|step| {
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
                        if returns != Domain::Unit {
                            return None;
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
        let mut params = Vec::new();
        if let Some(receiver) = self.receiver_layout {
            params.push(Parameter {
                name: "this".into(),
                typ: self.signature_type(receiver.domain())?,
            });
        }
        params.extend(method.params().iter().map(|(_, name)| Parameter {
            name: name.clone(), typ: scope[name].wire().into(),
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
                        Ty::Bool => Domain::Bool.wire().to_owned(),
                        Ty::Text => Domain::Text.wire().to_owned(),
                        Ty::Record(fields) => record_signature(fields)?,
                        _ => return None,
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
        if !method.is_static()
            || owner.is_interface()
                && !crate::admission::instance_member_visible(self.owner, owner, method)
        {
            return None;
        }
        let primary = match site {
            J::MethodCall { target: Some(primary), .. }
                if self.evidence.call_site_bindings.static_primary(site).is_some()
                    && (self.bound_assembly(primary, scope).is_some()
                        || !matches!(primary.as_ref(), J::FieldAccess { .. })) =>
            {
                Some(self.expression(primary, scope)?.1)
            }
            // Class qualifiers and certified inert singleton fields need no runtime acquisition.
            _ => None,
        };
        // Acquire actuals in the caller's lexical scope. Only lowering the
        // callee's declarations changes the compile-time owner.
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
        if method.is_native() {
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
        let result = self.function(method, &key);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.receiver_layout = prior_receiver_layout;
        self.state_domains = prior_state;
        let invocation = if let Some(value) = primary {
            let arguments = std::iter::once(CallPart::Discard { value })
                .chain(args.into_iter().map(|value| CallPart::Value { value }))
                .collect();
            Node::InvokeArguments { function: key, arguments, defaults: vec![] }
        } else {
            Node::Invoke { function: key, args }
        };
        Some((result?, invocation))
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
        let owner = self.program.classes().get(method_receiver.layout())?;
        let (key, method) = if let Some(key) = selected {
            // The key is derived from this very name and arity, so the
            // selected method always matches the call site.
            let method = crate::admission::method_for_key(owner, &key)?;
            (key, method)
        } else {
            crate::admission::named_method_for_arity(owner, name, args.len())?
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

    fn lower_receiver_callable(&mut self, method_receiver: ReceiverLayout, target: &str) -> Option<(String, Domain)> {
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

    fn virtual_call(
        &mut self,
        interface: Domain,
        receiver: Node,
        member: &str,
        args: &[J],
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let contract = Self::interface_contract(self.program, interface)?;
        let interface = crate::admission::specialized_interface(self.program, &contract)?;
        let (_, _, signature) =
            crate::admission::interface_member(self.program, interface, member, args.len())?;
        let args = args
            .iter()
            .zip(signature.params())
            .map(|(arg, (ty, _))| self.destination_expression(arg, scope, self.local_domain(ty)?))
            .collect::<Option<Vec<_>>>()?;
        let mut returns = self.local_domain(signature.return_type())?;
        if !matches!(
            returns,
            Domain::Unit | Domain::Integer | Domain::Bool | Domain::Text | Domain::NativeDecimal
        ) {
            return None;
        }
        let mut targets = BTreeMap::new();
        for (idx, owner) in self.program.classes().iter().enumerate() {
            if owner.is_interface()
                || !crate::admission::implements_specialization(self.program, owner, &contract)
            {
                continue;
            }
            let target =
                crate::admission::selected_interface_method(self.program, owner, signature)?;
            let (entry, actual) = self.lower_receiver_callable(ReceiverLayout::Object(idx), &target)?;
            match (returns, actual) {
                (Domain::Text, Domain::NullableText) | (Domain::NullableText, Domain::Text) => {
                    // Both use text in the kernel. Preserve the possibility of
                    // null until the selected result can be checked on its path.
                    returns = Domain::NullableText;
                }
                (expected, actual) if expected == actual => {}
                _ => return None,
            }
            targets.insert(owner.full_name(), entry);
        }
        Some((
            returns,
            Node::InvokeVirtual {
                targets,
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
            .unwrap_or_else(|| raise(Unexpected, "coverage blind spot: java-frontend/src/lower_to_ir/emit.rs:1032:1", None, None));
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
        let old_public = self.public_receiver.replace(identity.clone());
        let old_wrapper = self.wrapper_receiver.replace(identity.clone());
        let old_port_arguments = std::mem::replace(&mut self.port_arguments, receiver.port_arguments);
        let lowered = self.lower_receiver_callable(layout, &key);
        self.public_receiver = old_public;
        self.wrapper_receiver = old_wrapper;
        self.port_arguments = old_port_arguments;
        let (function, returns) = lowered?;
        let receiver = Node::AssemblyReference { identity, nominal, fields: BTreeMap::new() };
        let arguments = std::iter::once(receiver).chain(arguments).collect();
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
        let port = self.owner.fields().iter().find(|declared| declared.name() == field)?;
        // Assembly certification requires an exact allocation for a concrete
        // port type. A constructor argument shared by two fields is one object.
        let JavaType::Class(nominal) = port.java_type() else { return None; };
        let index = self.program.classes().iter().position(|class| class.full_name() == *nominal)?;
        let layout = ReceiverLayout::Object(index);
        let receiver = Node::AssemblyReference {
            identity: format!("{receiver}:argument:{argument}"),
            nominal: nominal.clone(),
            fields: self.assembled_dependency_fields(&self.program.classes()[index])?,
        };
        let (owner, _) = target.rsplit_once('.')?;
        let owner = self.program.find_class(owner)?;
        let method = crate::admission::method_for_key(owner, target)?;
        let args = args.iter().zip(method.params()).map(|(arg, (ty, name))| {
            self.destination_expression(arg, scope, self.formal_domain(owner, method, ty, name)?)
        }).collect::<Option<Vec<_>>>()?;
        let (function, returns) = self.lower_receiver_callable(layout, target)?;
        Some((returns, layout.invoke(function, std::iter::once(receiver).chain(args).collect())))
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
        if !exits {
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
            return Some((key.to_owned(), crate::admission::method_for_key(owner, key)?));
        }
        crate::admission::constructor_for_arity(owner, arity)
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
        let fields = crate::admission::source_fields(self.program, owner)
            .filter(|(_, field)| !field.is_static())
            .map(|(declaration, field)| {
                let domain = self.field_domain(declaration, field)?;
                let default = match domain {
                    Domain::Integer => b::lit_int(0),
                    Domain::Bool => b::lit_bool(false),
                    // Text, references and the remaining admitted domains all
                    // start as an unset value.
                    _ => b::lit_null(),
                };
                Some((field.name().to_owned(), default.admit(domain.ty())))
            })
            .collect::<Option<BTreeMap<_, _>>>()?;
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
        let prior_receiver = self.receiver_layout.replace(ReceiverLayout::Object(layout));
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
                nullable_text.insert(field.name().into());
            }
            fields.insert(field.name().into(), domain.ty());
        }
        Some(RowLayout { fields, nullable_text })
    }

    fn record_field_types(
        &self,
        layout: usize,
        active: &mut BTreeSet<usize>,
    ) -> Option<BTreeMap<String, Ty>> {
        if !active.insert(layout) {
            return None;
        }
        let declaration = self.program.classes().get(layout)?;
        let fields = declaration.fields().iter().filter(|field| !field.is_static()).map(|field| {
            let ty = match self.field_domain(declaration, field)? {
                Domain::Object(child) => Ty::Record(self.record_field_types(child, active)?.into()),
                domain => domain.ty(),
            };
            Some((field.name().to_owned(), ty))
        }).collect();
        active.remove(&layout);
        fields
    }

    fn forward_counter_writes(
        statements: &[S], name: &str, step: i128, at: Option<i128>, farthest: i128,
    ) -> Option<i128> {
        let later = |left: i128, right: i128| {
            if step.is_positive() { left.max(right) } else { left.min(right) }
        };
        statements.iter().try_fold(farthest, |farthest, statement| match statement {
            S::Assign {
                target: J::Ident(slot),
                value,
                ..
            } if slot == name => {
                if let Some(delta) = crate::admission::fixed_for::counter_assignment_stride(value, name) {
                    (delta.signum() == step.signum() || delta == 0).then_some(farthest + delta)
                } else {
                    at.zip(crate::admission::integer_token(value).map(i128::from))
                        .filter(|(old, new)| (new - old) * step >= 0)
                        .map(|(_, new)| later(farthest, new))
                }
            }
            S::Block(body) => Self::forward_counter_writes(body, name, step, at, farthest),
            S::Switch { selector, cases, default, fall_through, .. } => {
                // Every possible entry sees one evaluated selector. Visiting
                // all groups bounds any suffix that falls through.
                let (slot, op) = crate::admission::source_local_update(selector)?;
                if slot != name || matches!(op, U::PreInc | U::PostInc) != step.is_positive() {
                    return None;
                }
                simulator_parser::ast::SwitchFallThrough::ordered_groups(
                    fall_through.as_ref(), cases, default,
                ).into_iter().try_fold(farthest + step.signum(), |bound, (_, body)| {
                    Self::forward_counter_writes(body, name, step, None, bound)
                })
            }
            S::Try { resource: None, body, catches, finally_block } => {
                let protected = Self::forward_counter_writes(body, name, step, at, farthest)?;
                let after_handler = catches.iter().try_fold(protected, |bound, handler| {
                    let caught = Self::forward_counter_writes(
                        handler.body(), name, step, None, protected,
                    )?;
                    Some(later(bound, caught))
                })?;
                Self::forward_counter_writes(
                    finally_block.as_deref().unwrap_or_default(), name, step, None, after_handler,
                )
            }
            S::For { init, cond, update, .. } => {
                let header = crate::admission::fixed_for::FixedFor::from_header(
                    init.as_deref(), cond.as_ref(), update.as_ref(),
                )?;
                // A zero-trip loop still executes its initialization.
                (header.count == 0 && header.assigns_outer && header.counter == name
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

    fn local_domain(&self, ty: &JavaType) -> Option<Domain> {
        let name = match ty {
            JavaType::Void | JavaType::Primitive(_) => return Domain::declared(ty, self.program),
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
                crate::admission::generic_product::instantiated(self.program, ty)?;
                let class = self
                    .program
                    .classes()
                    .iter()
                    .position(|class| class.full_name() == *owner)?;
                return Some(Domain::GenericTextProduct(class));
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
            let specialized = crate::admission::specialized_interface(self.program, ty)?;
            return (specialized.type_parameters().is_empty()).then_some(Domain::Interface(id));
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
            self.declared_record_owner(field.java_type()).map(Domain::Object)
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
        self.field_domain(class, field).or_else(|| {
            // Access crosses an already acquired object, not a static
            // initializer or a new allocation of the declared field type.
            self.local_domain(field.java_type()).filter(|domain| {
                matches!(domain, Domain::Object(index)
                    if self.program.classes()[*index].supertype().is_none())
            })
        })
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
        self.assembled_scalars.get(self.assembly_member(expression, scope)?)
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

    fn map_text(value: &normalizer_ir::local::MapText, scope: &Scope) -> bool {
        !matches!(value,normalizer_ir::local::MapText::Local(name)
            if !matches!(scope.get(name),Some(Domain::Text|Domain::NullableText)))
    }

    fn constant(domain: Domain, value: LiteralOperand) -> (Domain, Node) {
        (domain, Node::Const(value.admit(domain.ty())))
    }

    fn object_implements_interface(program: &JavaProgram, layout: usize, interface: Domain) -> bool {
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
            (Domain::Boxed(_), node) if expected == Domain::WideValue => Some(node),
            (actual @ Domain::Boxed(_), node) if expected == actual.primitive_operand() => {
                Some(actual.unbox(node).1)
            }
            (actual, node)
                if matches!(expected, Domain::Boxed(_))
                    && (actual == Domain::NullReference || actual == expected.primitive_operand()) =>
            {
                Some(Node::AsWideValue { value: Box::new(node) })
            }
            (Domain::Object(actual), node)
                if matches!(expected, Domain::Object(target)
                    if crate::admission::source_class_chain(program, &program.classes()[actual])
                        .any(|class| class.full_name() == program.classes()[target].full_name()))
                    || Self::object_implements_interface(program, actual, expected) =>
            {
                Some(node)
            }
            (Domain::RecordArray(_), node) if expected == Domain::ReferenceArrayView => Some(node),
            (Domain::KnownWideReference, node) => Some(node),
            (Domain::NullReference, node) if matches!(expected, Domain::Object(_)) => Some(node),
            (Domain::NullReference, _) if expected == Domain::TextArray => {
                Some(Self::constant(expected, b::lit_null()).1)
            }
            (Domain::NullReference, _) if expected == Domain::NullableText => {
                Some(Self::constant(expected, b::lit_null()).1)
            }
            (
                Domain::Text
                | Domain::NullableText
                | Domain::NullReference
                | Domain::Object(_)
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
            (Domain::Integer, node) if expected == Domain::NativeDecimal => {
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
                    Domain::Interface(_) | Domain::SpecializedInterface(_, _) | Domain::WideValue
                )
            {
                // The static type check already proved the condition boolean.
                let (Domain::Bool, cond) = self.primitive_expression(cond, scope)? else {
                    return None;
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
        self.bound_assignment(acquired, expected)
    }

    fn bound_assignment(&self, acquired: (Domain, Node), expected: Domain) -> Option<Node> {
        let integral_array = |domain| matches!(domain, Domain::Array | Domain::NonIntArray(_));
        if acquired.0 != expected && integral_array(acquired.0) && integral_array(expected) {
            return self.refuse(
                "NORM-PROJECT",
                "Java array element type differs from the declared array",
            );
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
