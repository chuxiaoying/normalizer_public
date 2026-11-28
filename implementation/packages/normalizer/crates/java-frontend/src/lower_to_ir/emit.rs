//! Transitional Java front end for closed scalar functions and simple bound receivers.
//! This pass only reads declarations and emits the common execution nodes.
mod expression_to_ir;
mod statement_to_ir;
use super::*;
use normalizer_ir::executable::{Parameter as IrParameter, Signature};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Domain {
    Unit,
    Integer,
    Bool,
    Text,
    NullableText,
    Decimal,
    NativeDecimal,
    Date,
    Array,
    NonIntArray(PrimitiveArrayComponent),
    NestedArray,
    RecordArray(usize),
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrimitiveArrayComponent {
    Byte,
    Short,
    Char,
    Long,
}

impl Domain {
    fn declared(ty: &JavaType, program: &JavaProgram) -> Option<Self> {
        match ty {
            JavaType::Void => Some(Self::Unit),
            t if crate::admission::integral(t) => Some(Self::Integer),
            JavaType::Primitive(name) if name == "boolean" => Some(Self::Bool),
            JavaType::Array(item) if crate::admission::integral(item) => {
                use PrimitiveArrayComponent as C;
                let JavaType::Primitive(name) = item.as_ref() else {
                    return None;
                };
                Some(match name.as_str() {
                    "int" => Self::Array,
                    "byte" => Self::NonIntArray(C::Byte),
                    "short" => Self::NonIntArray(C::Short),
                    "char" => Self::NonIntArray(C::Char),
                    "long" => Self::NonIntArray(C::Long),
                    _ => return None,
                })
            }

            JavaType::Array(row)
                if matches!(row.as_ref(),JavaType::Array(element) if
                matches!(element.as_ref(),JavaType::Primitive(name) if name=="int")) =>
            {
                Some(Self::NestedArray)
            }
            t if crate::admission::root_object_type(program, t) => Some(Self::WideValue),
            t if crate::admission::platform_string_type(program, t) => Some(Self::Text),
            t if crate::admission::exact_decimal_type(t) => Some(Self::Decimal),
            t if crate::admission::calendar_date_type(t) => Some(Self::Date),
            t if crate::admission::native_decimal_type(t) => Some(Self::NativeDecimal),
            _ => None,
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
            Self::NestedArray => "seq<seq<number>>",
            Self::RecordArray(_) => "seq<ref?>",
            Self::Object(_)
            | Self::Interface(_)
            | Self::SpecializedInterface(_, _)
            | Self::NullReference
            | Self::OrderedRow(_)
            | Self::GenericTextProduct(_) => "ref?",
            Self::Rows(_) => "local-relation",
            Self::ProjectedRecord(_) => unreachable!("external record is a typed local projection"),
            Self::LocalTextMap => "local-text-map",
            Self::WideValue | Self::KnownWideReference | Self::OpenInterface(_) => "unknown",
        }
    }

    fn public(self) -> &'static str {
        match self {
            Self::Unit => "void",
            Self::Text => "text",
            Self::NullableText => "text?",
            Self::Decimal | Self::NativeDecimal => "number",
            Self::Array | Self::NonIntArray(_) => "number[]",
            Self::NestedArray => "number[][]",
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
            Self::NestedArray => Ty::Seq(Box::new(Ty::Seq(Box::new(Ty::Integer)))),
            Self::RecordArray(_) => Ty::Seq(Box::new(Ty::Ref)),
            Self::Object(_)
            | Self::Interface(_)
            | Self::SpecializedInterface(_, _)
            | Self::NullReference
            | Self::OrderedRow(_)
            | Self::GenericTextProduct(_) => Ty::Ref,
            Self::Rows(_) => Ty::LocalRelation,
            Self::ProjectedRecord(_) => unreachable!("external record retains its contract layout"),
            Self::LocalTextMap => Ty::LocalTextMap,
            Self::WideValue | Self::KnownWideReference | Self::OpenInterface(_) => Ty::UnknownInput,
        }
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
}

type Scope = BTreeMap<String, Domain>;

struct Lowering<'a> {
    program: &'a JavaProgram,
    evidence: &'a Evidence<'a>,
    rejection: &'a std::cell::RefCell<Option<Rejection>>,
    owner: &'a simulator_parser::JavaClass,
    entry_target: &'a str,
    entry_locator: &'a str,
    entry_owner: String,
    assembly: BTreeMap<String, BoundAssembly>,
    instance: bool,
    receiver_layout: Option<usize>,
    state_domains: Scope,
    public_receiver: Option<String>,
    used_ports: BTreeMap<String, (Domain, String)>,
    wrapper_receiver: Option<String>,
    explicit_null_reference: bool,
    next_pattern: usize,
    uses_member_choice: bool,
    uses_borrowed_array_query: bool,
    allocates_array: bool,
    stores_array: bool,
    stores_reference: bool,
    source: &'a str,
    root: &'a Path,
    visiting: BTreeSet<String>,
    functions: BTreeMap<String, Function>,
}

fn primitive_array_component(ty: &JavaType) -> Option<&str> {
    let JavaType::Array(component) = ty else {
        return None;
    };
    let JavaType::Primitive(name) = component.as_ref() else {
        return None;
    };
    Some(name)
}

pub(super) struct Evidence<'a> {
    pub(super) ports: BTreeMap<String, crate::admission::source_ports::SourcePort>,
    pub(super) exception_bindings: crate::admission::ExceptionBindings,
    pub(super) nullable_parameters: BTreeSet<String>,
    pub(super) exception_parents: &'a BTreeMap<String, String>,
}

struct Rejection {
    code: &'static str,
    detail: String,
}

pub(super) fn closed_scalar_graph(
    program: &JavaProgram,
    entry: &entry_binding::SourceEntry,
    evidence: &Evidence<'_>,
) -> Result<(
    BTreeMap<String, Function>,
    normalizer_ir::carrier::EntryContext,
)> {
    let rejection = std::cell::RefCell::new(None);
    lower_graph(program, entry, evidence, &rejection).ok_or_else(|| {
        let Rejection { code, detail } = rejection.take().unwrap_or(Rejection {
            code: "NORM-PROJECT",
            detail: "the adapter could not build a checked executable for the admitted source".into(),
        });
        crate::preprocess::required(code, &entry.locator, &detail,
            "按诊断定位缺失的类型或边界证明；如果原代码符合纯净工程规范，请报告适配器缺口，不要替换业务语义。")
    })
}

fn lower_graph<'a>(
    program: &'a JavaProgram,
    entry: &'a entry_binding::SourceEntry,
    evidence: &'a Evidence<'a>,
    rejection: &'a std::cell::RefCell<Option<Rejection>>,
) -> Option<(
    BTreeMap<String, Function>,
    normalizer_ir::carrier::EntryContext,
)> {
    let (owner, _) = entry.target.rsplit_once('.')?;
    let owner = program.find_class(owner)?;
    // This profile emits no class initialization instructions. Only admit a
    // class whose static invocation has no implicit initializer to execute.
    if owner.supertype().is_some()
        || !owner.static_initializers().is_empty()
        || owner.fields().iter().any(|field| {
            field.is_static()
                && field.has_initializer()
                && !entry.receiver.as_ref().is_some_and(|receiver| {
                    receiver.owner == owner.full_name() && receiver.field == field.name()
                })
                && !entry_binding::inert_singleton(program, owner, field)
        })
    {
        return None;
    }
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
        instance: entry.receiver.is_some(),
        receiver_layout: None,
        state_domains: Scope::new(),
        public_receiver,
        used_ports: BTreeMap::new(),
        wrapper_receiver: None,
        explicit_null_reference: false,
        next_pattern: 0,
        uses_member_choice: false,
        uses_borrowed_array_query: false,
        allocates_array: false,
        stores_array: false,
        stores_reference: false,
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
                if !identifier(field.name())
                    || field.is_final()
                    || (crate::admission::source_nullable_field(owner, field)
                        && !crate::admission::nullable_text_field(owner, field))
                {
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
                        | Domain::Bool
                        | Domain::Text
                        | Domain::NullableText
                        | Domain::Array
                        | Domain::Object(_)
                ) {
                    return None;
                }
                lowering.state_domains.insert(field.name().into(), domain);
            } else if let Some(link) = receiver.dependency(&owner.full_name(), field.name()) {
                let target = program.find_class(&link.target_class)?;
                if !target.fields().is_empty() || target.is_interface() {
                    return None;
                }
                let domain = lowering.local_domain(field.java_type())?;
                if !matches!(domain, Domain::Object(_) | Domain::Interface(_)) {
                    return None;
                }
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
                    },
                );
            }
        }
    }
    let scalar_array_components = entry_method
        .params()
        .iter()
        .map(|(ty, _)| ty)
        .chain(
            owner
                .fields()
                .iter()
                .filter(|field| crate::admission::entry_state(owner, field))
                .map(|field| field.java_type()),
        )
        .filter_map(|ty| match ty {
            JavaType::Array(item) if crate::admission::integral(item) => {
                primitive_array_component(ty)
            }
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    if scalar_array_components.len() > 1 {
        return None;
    }
    let domain = lowering.function(entry_method, &entry.target)?;
    if lowering.stores_reference
        && (entry_method.params().iter().any(|(ty, _)| {
            matches!(
                lowering.local_domain(ty),
                Some(Domain::Object(_) | Domain::WideValue | Domain::RecordArray(_))
            )
        }) || lowering
            .state_domains
            .values()
            .any(|ty| matches!(ty, Domain::Object(_)))
            || !lowering.assembly.is_empty())
    {
        return None;
    }

    if lowering.stores_array {
        let state_arrays = lowering
            .state_domains
            .values()
            .filter(|d| **d == Domain::Array)
            .count();
        let parameters = entry_method
            .params()
            .iter()
            .filter(|(ty, _)| lowering.local_domain(ty) == Some(Domain::Array))
            .count();
        if state_arrays != 0 && state_arrays + parameters > 1 {
            return None;
        }
    }
    if matches!(domain, Domain::Object(_))
        && (lowering.explicit_null_reference || !evidence.nullable_parameters.is_empty())
    {
        return None;
    }

    // The shared choice contract accepts current local values or an unchanged
    // symbolic input sequence. An unmodeled borrowed store is not a snapshot.
    if lowering.uses_borrowed_array_query && lowering.allocates_array {
        return None;
    }
    if lowering.uses_member_choice && lowering.stores_array {
        return None;
    }
    if domain == Domain::WideValue
        && (!matches!(
            lowering.functions.get(&entry.target)?.body,
            Node::Var { .. }
        ) || entry_method.params().len() != 1
            || lowering.local_domain(&entry_method.params()[0].0) != Some(Domain::WideValue))
    {
        return None;
    }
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
                if evidence.nullable_parameters.contains(name) {
                    if !matches!(domain, Domain::Object(_) | Domain::Text | Domain::Array) {
                        return None;
                    }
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
        if matches!(
            lowering.formal_domain(owner, entry_method, ty, name),
            Some(Domain::WideValue | Domain::OpenInterface(_))
        ) {
            context.declare_open_reference(name.clone());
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
            );
        }
    }
    for (contract, (domain, location)) in std::mem::take(&mut lowering.used_ports) {
        if let Domain::ProjectedRecord(layout) = domain {
            lowering.register_record_tree(layout, &mut context, &mut BTreeSet::new())?;
        }
        context.bind_external_location(contract.clone(), location);
        context.declare_external_result(contract, lowering.public_domain(domain)?);
    }
    Some((lowering.functions, context))
}

impl<'a> Lowering<'a> {
    fn refuse<T>(&self, code: &'static str, detail: impl Into<String>) -> Option<T> {
        if self.rejection.borrow().is_none() {
            self.rejection.replace(Some(Rejection {
                code,
                detail: detail.into(),
            }));
        }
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
                    && c.fields().iter().all(|f| !f.is_static())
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
        let fields = declaration
            .fields()
            .iter()
            .map(|field| {
                let domain = self.field_domain(declaration, field);
                let ty = if let Some(domain) = domain.filter(|d| !matches!(d, Domain::Object(_))) {
                    if !matches!(
                        domain,
                        Domain::Integer | Domain::Bool | Domain::Text | Domain::NullableText
                    ) {
                        return None;
                    }
                    domain.public().to_owned()
                } else {
                    let child = self.declared_row_owner(field.java_type())?;
                    self.register_record_tree(child, context, visited)?;
                    let mut ty = self.program.classes()[child].full_name();
                    if crate::admission::source_nullable_field(declaration, field) {
                        ty.push('?');
                    }
                    ty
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
        ) {
            return None;
        }
        Some(domain.public().to_owned())
    }

    fn ir_function_key(&self, source_key: &str) -> String {
        if let Some(layout) = self.receiver_layout {
            // The same Java declaration can be invoked with a frame-bound
            // local receiver or the entry's already-bound receiver.
            format!(
                "owned:{}:{source_key}",
                self.program.classes()[layout].full_name()
            )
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
        if crate::admission::source_nullable_parameter(owner, method, name, ty).ok()? {
            match domain {
                Domain::Text => Some(Domain::NullableText),
                Domain::Object(_) | Domain::Array => Some(domain),
                _ => None,
            }
        } else {
            Some(domain)
        }
    }

    fn function(&mut self, method: &JavaMethod, key: &str) -> Option<Domain> {
        let nullable_return = crate::admission::nullable_text_return(self.owner, method);
        let mut returns = if nullable_return {
            Domain::NullableText
        } else {
            self.local_domain(method.return_type())?
        };
        if matches!(
            returns,
            Domain::Array | Domain::NonIntArray(_) | Domain::NestedArray | Domain::RecordArray(_)
        ) {
            return None;
        }
        let runtime_key = self.ir_function_key(key);
        if self.functions.contains_key(&runtime_key) {
            return Some(returns);
        }
        if method.is_static() == self.instance
            || (method.is_constructor() && self.receiver_layout.is_none())
            || method
                .params()
                .iter()
                .any(|(ty, name)| self.formal_domain(self.owner, method, ty, name).is_none())
            || (!method.annotations().is_empty() && !nullable_return)
            || self.visiting.len() >= 128
            || !self.visiting.insert(runtime_key.clone())
        {
            return None;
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
            .collect::<Option<Scope>>()?;
        if let Some(layout) = self.receiver_layout {
            scope.insert("this".into(), Domain::Object(layout));
        }
        let affine = crate::admission::affine_recursion::prove(method);
        let body = if let Some(proof) = affine {
            let (_, name) = method.params().first()?;
            Node::AffineRecurrence {
                value: Box::new(Node::Var { name: name.clone() }),
                boundary: proof.boundary,
                base: proof.base,
                step: proof.step,
                increment: proof.increment,
            }
        } else {
            match method.body()? {
                [S::Return(Some(expression))] => {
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
                    if method.is_constructor()
                        && !statements
                            .iter()
                            .any(|step| matches!(step, S::ThisConstructor(_)))
                    {
                        // A delegating constructor does not initialize fields a
                        // second time. At the terminal constructor, preserve
                        // any prologue before explicit super().
                        if let Some(super_at) = statements
                            .iter()
                            .position(|step| matches!(step, S::ObjectSuperConstructor))
                        {
                            let (start, end) = statements.split_at(super_at + 1);
                            let (prologue, exits) =
                                self.statements(start, &mut lexical, returns, key)?;
                            if exits {
                                return None;
                            }
                            steps.extend(prologue);
                            remaining = end;
                        }
                        steps.extend(self.instance_initializers(self.owner)?.into_iter().map(
                            |(field, value)| Action::StoreObjectField {
                                object: Node::Var {
                                    name: "this".into(),
                                },
                                field,
                                value,
                            },
                        ));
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
                        returns: returns.ty(),
                        steps,
                    }
                }
            }
        };
        self.visiting.remove(&runtime_key);
        self.functions.insert(
            runtime_key,
            Function {
                params: self
                    .receiver_layout
                    .into_iter()
                    .map(|_| Parameter {
                        name: "this".into(),
                        typ: "ref?".into(),
                    })
                    .chain(method.params().iter().map(|(_, name)| Parameter {
                        name: name.clone(),
                        typ: scope[name].wire().into(),
                    }))
                    .collect(),
                returns: if let Domain::ProjectedRecord(layout) = returns {
                    let declaration = self.program.classes().get(layout)?;
                    let fields = declaration
                        .fields()
                        .iter()
                        .map(|field| {
                            let ty = self.field_domain(declaration, field)?;
                            if !matches!(
                                ty,
                                Domain::Integer
                                    | Domain::Bool
                                    | Domain::Text
                                    | Domain::NullableText
                            ) {
                                return None;
                            }
                            Some(format!("{}:{}", field.name(), ty.wire()))
                        })
                        .collect::<Option<Vec<_>>>()?
                        .join(",");
                    format!("record<{fields}>")
                } else {
                    returns.wire().into()
                },
                origin: Origin {
                    path: self.source.into(),
                    excerpt: method.name().into(),
                },
                body,
            },
        );
        Some(returns)
    }

    // Statement lowering retains lexical bindings and exits in the IR. It
    // never evaluates a source initializer or follows a branch itself.
    fn static_call(
        &mut self,
        owner: &'a simulator_parser::JavaClass,
        method: &str,
        args: &[J],
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        if owner.supertype().is_some()
            || !owner.static_initializers().is_empty()
            || owner
                .fields()
                .iter()
                .any(|field| field.is_static() && field.has_initializer())
        {
            return None;
        }
        let (key, method) = crate::admission::named_method_for_arity(owner, method, args.len())?;
        if !method.is_static() {
            return None;
        }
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
                },
            ));
        }
        let file = Path::new(owner.source_file())
            .strip_prefix(self.root)
            .ok()?
            .to_str()?;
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
        Some((
            result?,
            Node::Invoke {
                function: key,
                args,
            },
        ))
    }

    fn local_call(
        &mut self,
        layout: usize,
        receiver: Node,
        method: &str,
        args: &[J],
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let owner = self.program.classes().get(layout)?;
        let (key, method) = crate::admission::named_method_for_arity(owner, method, args.len())?;
        if method.is_static() || method.is_constructor() {
            return None;
        }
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
                },
            ));
        }
        let file = Path::new(owner.source_file())
            .strip_prefix(self.root)
            .ok()?
            .to_str()?;
        let prior_owner = std::mem::replace(&mut self.owner, owner);
        let prior_source = std::mem::replace(&mut self.source, file);
        let prior_instance = std::mem::replace(&mut self.instance, true);
        let prior_receiver = self.receiver_layout.replace(layout);
        let prior_state = std::mem::take(&mut self.state_domains);
        let runtime_key = self.ir_function_key(&key);
        let result = self.function(method, &key);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.receiver_layout = prior_receiver;
        self.state_domains = prior_state;
        let args = std::iter::once(receiver).chain(actuals).collect();
        Some((
            result?,
            Node::InvokeObject {
                function: runtime_key,
                args,
            },
        ))
    }

    fn lower_receiver_callable(&mut self, layout: usize, target: &str) -> Option<(String, Domain)> {
        let (owner, _) = target.rsplit_once('.')?;
        let owner = self.program.find_class(owner)?;
        let method = crate::admission::method_for_key(owner, target)?;
        if method.is_static() || method.is_constructor() {
            return None;
        }
        let file = Path::new(owner.source_file())
            .strip_prefix(self.root)
            .ok()?
            .to_str()?;
        let prior_owner = std::mem::replace(&mut self.owner, owner);
        let prior_source = std::mem::replace(&mut self.source, file);
        let prior_instance = std::mem::replace(&mut self.instance, true);
        let prior_receiver = self.receiver_layout.replace(layout);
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
        let returns = self.local_domain(signature.return_type())?;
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
            let (entry, actual) = self.lower_receiver_callable(idx, &target)?;
            if actual != returns {
                return None;
            }
            targets.insert(owner.full_name(), entry);
        }
        if targets.is_empty() {
            return None;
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
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let (owner, method, key) = entry_binding::inert_instance_method(
            self.program,
            self.owner,
            holder,
            field,
            name,
            args.len(),
        )?;
        let identity = format!(
            "{}#{}.{field}",
            Path::new(holder.source_file())
                .strip_prefix(self.root)
                .ok()?
                .to_str()?,
            holder.full_name()
        );
        if self
            .wrapper_receiver
            .as_ref()
            .is_some_and(|prior| prior != &identity)
        {
            return None;
        }
        self.wrapper_receiver = Some(identity.clone());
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
        let source = Path::new(owner.source_file())
            .strip_prefix(self.root)
            .ok()?
            .to_str()?;
        let old_owner = std::mem::replace(&mut self.owner, owner);
        let old_file = std::mem::replace(&mut self.source, source);
        let old_instance = std::mem::replace(&mut self.instance, true);
        let old_receiver = self.receiver_layout.take();
        let old_state = std::mem::take(&mut self.state_domains);
        let old_public = self.public_receiver.replace(identity);
        let returns = self.function(method, &key);
        self.owner = old_owner;
        self.source = old_file;
        self.instance = old_instance;
        self.receiver_layout = old_receiver;
        self.state_domains = old_state;
        self.public_receiver = old_public;
        Some((
            returns?,
            Node::Invoke {
                function: key,
                args: arguments,
            },
        ))
    }

    // Static validation has already proved the initializer's legal type and
    // range. Emit its operation, not the value used in that proof.
    fn instance_initializers(
        &mut self,
        owner: &'a simulator_parser::JavaClass,
    ) -> Option<Vec<(String, Node)>> {
        owner
            .fields()
            .iter()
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

    fn construct(
        &mut self,
        layout: usize,
        source_args: &[J],
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let owner = self.program.classes().get(layout)?;
        if owner.is_record() && !owner.methods().iter().any(|m| m.is_constructor()) {
            if source_args.len() != owner.fields().len() {
                return None;
            }
            let arguments = source_args
                .iter()
                .zip(owner.fields())
                .map(|(argument, field)| {
                    let expected = self.field_domain(owner, field)?;
                    if !matches!(
                        expected,
                        Domain::Integer | Domain::Bool | Domain::Text | Domain::NullableText
                    ) {
                        return None;
                    }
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
        let fields = owner
            .fields()
            .iter()
            .map(|field| {
                let domain = self.field_domain(owner, field)?;
                let default = match domain {
                    Domain::Integer => b::lit_int(0),
                    Domain::Bool => b::lit_bool(false),
                    Domain::Text | Domain::NullableText | Domain::Object(_) => b::lit_null(),
                    _ => return None,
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
                    initializers: self.instance_initializers(owner)?,
                },
            ));
        }
        let (key, constructor) = crate::admission::constructor_for_arity(owner, source_args.len())?;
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
            .ok()?
            .to_str()?;
        let prior_owner = std::mem::replace(&mut self.owner, owner);
        let prior_source = std::mem::replace(&mut self.source, file);
        let prior_instance = std::mem::replace(&mut self.instance, true);
        let prior_receiver = self.receiver_layout.replace(layout);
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
            JavaType::Generic(owner, args) if owner == "java.util.List" && args.len() == 1 => {
                &args[0]
            }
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
        if row.supertype().is_some() || row.fields().iter().any(|field| field.is_static()) {
            return None;
        }
        let mut fields = BTreeMap::new();
        let mut nullable_text = BTreeSet::new();
        for field in row.fields() {
            let domain = Domain::declared(field.java_type(), self.program)?;
            if !matches!(domain, Domain::Integer | Domain::Text | Domain::Bool) {
                return None;
            }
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

    fn forward_counter_writes(statements: &[S], name: &str, step: i128, at: Option<i128>) -> bool {
        statements.iter().all(|statement| match statement {
            S::Assign {
                target: J::Ident(slot),
                value,
                ..
            } if slot == name => at
                .zip(crate::admission::integer_token(value).map(i128::from))
                .is_some_and(|(old, new)| (new - old) * step >= 0),
            S::Block(body) => Self::forward_counter_writes(body, name, step, at),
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
                Self::forward_counter_writes(then_block, name, step, equality.or(at))
                    && else_block
                        .as_ref()
                        .is_none_or(|body| Self::forward_counter_writes(body, name, step, at))
            }
            S::Assign {
                target: J::Ident(_),
                ..
            }
            | S::VarDecl { .. } => true,
            _ => false,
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
        if matches!(ty, JavaType::Array(item) if matches!(item.as_ref(),
            JavaType::Primitive(name) if name=="int"))
        {
            return Some(Domain::Array);
        }

        if let Some(domain) = Domain::declared(ty, self.program) {
            return Some(domain);
        }
        if let JavaType::Array(element) = ty {
            return Some(Domain::RecordArray(self.declared_row_owner(element)?));
        }
        if let JavaType::Generic(_, _) = ty {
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
        }
        if let JavaType::Generic(owner, _) = ty {
            crate::admission::generic_product::instantiated(self.program, ty)?;
            let class = self
                .program
                .classes()
                .iter()
                .position(|class| class.full_name() == *owner)?;
            return Some(Domain::GenericTextProduct(class));
        }
        let JavaType::Class(name) = ty else {
            return None;
        };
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
        if class.supertype().is_some()
            || class.interfaces().iter().any(|name| {
                self.program.find_class(name).is_none()
                    && !matches!(name.as_str(), "AutoCloseable" | "java.lang.AutoCloseable")
            })
            || !class.static_initializers().is_empty()
            || class.fields().iter().any(|field| {
                field.is_static()
                    || (!field.annotations().is_empty()
                        && !crate::admission::source_nullable_field(class, field))
                    || field.initializer().is_some_and(|value| {
                        !crate::admission::accepts_field_initializer(field.java_type(), value)
                    })
                    || !(self.field_domain(class, field) == Some(Domain::Text)
                        || matches!(
                            self.field_domain(class, field),
                            Some(
                                Domain::Integer
                                    | Domain::Bool
                                    | Domain::NullableText
                                    | Domain::Object(_)
                            )
                        ))
            })
        {
            return None;
        }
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
            self.declared_row_owner(field.java_type())
                .map(Domain::Object)
        })?;
        if domain == Domain::Text && crate::admission::nullable_text_field(class, field) {
            return Some(Domain::NullableText);
        }
        Some(domain)
    }

    fn layout_field(&self, layout: usize, field: &str) -> Option<Domain> {
        let class = self.program.classes().get(layout)?;
        let field = class
            .fields()
            .iter()
            .find(|declared| declared.name() == field)?;
        self.field_domain(class, field)
    }

    fn bound_assembly(&self, expression: &J, scope: &Scope) -> Option<&BoundAssembly> {
        if self.receiver_layout.is_some() || self.owner.full_name() != self.entry_owner {
            return None;
        }
        let member = match expression {
            J::Ident(name) if !scope.contains_key(name) => name,
            J::FieldAccess { target, field } if matches!(target.as_ref(),J::Ident(name) if name=="this") => {
                field
            }
            _ => return None,
        };
        self.assembly.get(member)
    }

    fn entry_field(&self, expression: &J, scope: &Scope) -> Option<String> {
        let name = match expression {
            J::Ident(name) if !scope.contains_key(name) => name,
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

    fn assignment(program: &JavaProgram, value: (Domain, Node), expected: Domain) -> Option<Node> {
        match value {
            (actual, node) if actual == expected => Some(node),
            (Domain::Object(actual), node)
                if Self::interface_contract(program, expected).is_some() =>
            {
                crate::admission::implements_specialization(
                    program,
                    program.classes().get(actual)?,
                    &Self::interface_contract(program, expected)?,
                )
                .then_some(node)
            }
            (Domain::KnownWideReference, node) if expected == Domain::WideValue => Some(node),
            (Domain::NullReference, node) if matches!(expected, Domain::Object(_)) => Some(node),
            (Domain::NullReference, _) if expected == Domain::NullableText => {
                Some(Self::constant(expected, b::lit_null()).1)
            }
            (Domain::Text, node) if expected == Domain::NullableText => Some(node),
            (Domain::NullReference | Domain::Object(_) | Domain::Interface(_), node)
                if expected == Domain::WideValue =>
            {
                Some(Node::AsWideValue {
                    value: Box::new(node),
                })
            }
            (Domain::Integer, node) if expected == Domain::NativeDecimal => {
                Some(Node::WidenInteger {
                    value: Box::new(node),
                })
            }
            _ => None,
        }
    }

    fn return_value(&mut self, expression: &J, scope: &Scope, expected: Domain) -> Option<Node> {
        let (actual, value) = self.expression(expression, scope)?;
        if actual == Domain::NullableText && expected == Domain::Text {
            return Some(Node::AssertPresentText {
                value: Box::new(value),
            });
        }
        Self::assignment(self.program, (actual, value), expected)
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
            if matches!(
                expected,
                Domain::Interface(_) | Domain::SpecializedInterface(_, _) | Domain::WideValue
            ) {
                let (Domain::Bool, cond) = self.expression(cond, scope)? else {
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
        let numeric_array = |d| matches!(d, Domain::Array | Domain::NonIntArray(_));
        if acquired.0 != expected && numeric_array(acquired.0) && numeric_array(expected) {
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
pub(super) fn declared_map(declaration: &JavaType) -> bool {
    matches!(declaration, JavaType::Generic(name, arguments)
        if name == "java.util.HashMap" && arguments.len() == 2
            && arguments.iter().all(declared_text))
}

pub(super) fn declared_text(declaration: &JavaType) -> bool {
    matches!(declaration, JavaType::Class(name) if matches!(name.as_str(), "String" | "java.lang.String"))
}
