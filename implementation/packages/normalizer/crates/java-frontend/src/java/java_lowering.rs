//! Transitional Java front end for closed scalar functions and simple bound receivers.
//! This pass only reads declarations and emits the common execution nodes.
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
            t if crate::normalized::integral(t) => Some(Self::Integer),
            JavaType::Primitive(name) if name == "boolean" => Some(Self::Bool),
            JavaType::Array(item) if crate::normalized::integral(item) => {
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
            t if crate::normalized::root_object_type(program, t) => Some(Self::WideValue),
            t if crate::normalized::platform_string_type(program, t) => Some(Self::Text),
            t if crate::normalized::exact_decimal_type(t) => Some(Self::Decimal),
            t if crate::normalized::calendar_date_type(t) => Some(Self::Date),
            t if crate::normalized::native_decimal_type(t) => Some(Self::NativeDecimal),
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
        value: Node::Const(AdmittedConstant {
            ty: Ty::Unit,
            value: b::lit_null(),
        }),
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
    local_receiver: Option<usize>,
    state: Scope,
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
    pub(super) ports: BTreeMap<String, crate::normalized::source_ports::SourcePort>,
    pub(super) exception_bindings: crate::normalized::ExceptionBindings,
    pub(super) nullable_parameters: BTreeSet<String>,
    pub(super) exception_parents: &'a BTreeMap<String, String>,
}

struct Rejection {
    code: &'static str,
    detail: String,
}

pub(super) fn closed_scalar_graph(
    program: &JavaProgram,
    entry: &source_entry::SourceEntry,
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
    entry: &'a source_entry::SourceEntry,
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
                && !source_entry::inert_singleton(program, owner, field)
        })
    {
        return None;
    }
    let entry_method = crate::normalized::method_for_key(owner, &entry.target)?;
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
        local_receiver: None,
        state: Scope::new(),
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
            .filter(|f| !f.is_static() && !crate::normalized::source_ports::marked(owner, f))
        {
            if crate::normalized::entry_state(owner, field) {
                if !identifier(field.name())
                    || field.is_final()
                    || (crate::normalized::source_nullable_field(owner, field)
                        && !crate::normalized::nullable_text_field(owner, field))
                {
                    return None;
                }
                let domain = lowering.local_domain(field.java_type())?;
                let domain = if crate::normalized::nullable_text_field(owner, field) {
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
                lowering.state.insert(field.name().into(), domain);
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
                    source_entry::AssemblyObject::StaticField(field) => {
                        format!("{}.{field}", receiver.owner)
                    }
                    source_entry::AssemblyObject::ConstructorArgument(index) => {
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
                .filter(|field| crate::normalized::entry_state(owner, field))
                .map(|field| field.java_type()),
        )
        .filter_map(|ty| match ty {
            JavaType::Array(item) if crate::normalized::integral(item) => {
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
            .state
            .values()
            .any(|ty| matches!(ty, Domain::Object(_)))
            || !lowering.assembly.is_empty())
    {
        return None;
    }

    if lowering.stores_array {
        let state_arrays = lowering
            .state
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
        for (name, domain) in &lowering.state {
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
                    if crate::normalized::source_nullable_field(declaration, field) {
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

    fn runtime_function_key(&self, source_key: &str) -> String {
        if let Some(layout) = self.local_receiver {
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
            Domain::Interface(layout) if !self.instance || self.local_receiver.is_none() => {
                if crate::normalized::method_for_key(owner, self.entry_target)
                    .is_some_and(|entry| std::ptr::eq(entry, method))
                {
                    Domain::OpenInterface(layout)
                } else {
                    Domain::Interface(layout)
                }
            }
            domain => domain,
        };
        if crate::normalized::source_nullable_parameter(owner, method, name, ty).ok()? {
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
        let nullable_return = crate::normalized::nullable_text_return(self.owner, method);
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
        let runtime_key = self.runtime_function_key(key);
        if self.functions.contains_key(&runtime_key) {
            return Some(returns);
        }
        if method.is_static() == self.instance
            || (method.is_constructor() && self.local_receiver.is_none())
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
        if let Some(layout) = self.local_receiver {
            scope.insert("this".into(), Domain::Object(layout));
        }
        let affine = crate::normalized::affine_recursion::prove(method);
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
                    .local_receiver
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
        let (key, method) = crate::normalized::named_method_for_arity(owner, method, args.len())?;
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
        let prior_local_receiver = self.local_receiver.take();
        let prior_state = std::mem::take(&mut self.state);
        let result = self.function(method, &key);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.local_receiver = prior_local_receiver;
        self.state = prior_state;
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
        let (key, method) = crate::normalized::named_method_for_arity(owner, method, args.len())?;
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
        let prior_receiver = self.local_receiver.replace(layout);
        let prior_state = std::mem::take(&mut self.state);
        let runtime_key = self.runtime_function_key(&key);
        let result = self.function(method, &key);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.local_receiver = prior_receiver;
        self.state = prior_state;
        let args = std::iter::once(receiver).chain(actuals).collect();
        Some((
            result?,
            Node::InvokeObject {
                function: runtime_key,
                args,
            },
        ))
    }

    fn compile_for_receiver(&mut self, layout: usize, target: &str) -> Option<(String, Domain)> {
        let (owner, _) = target.rsplit_once('.')?;
        let owner = self.program.find_class(owner)?;
        let method = crate::normalized::method_for_key(owner, target)?;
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
        let prior_receiver = self.local_receiver.replace(layout);
        let prior_state = std::mem::take(&mut self.state);
        let key = self.runtime_function_key(target);
        let returns = self.function(method, target);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.local_receiver = prior_receiver;
        self.state = prior_state;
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
        let interface = crate::normalized::specialized_interface(self.program, &contract)?;
        let (_, _, signature) =
            crate::normalized::interface_member(self.program, interface, member, args.len())?;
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
                || !crate::normalized::implements_specialization(self.program, owner, &contract)
            {
                continue;
            }
            let target =
                crate::normalized::selected_interface_method(self.program, owner, signature)?;
            let (entry, actual) = self.compile_for_receiver(idx, &target)?;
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
        let (owner, method, key) = source_entry::inert_instance_method(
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
        let old_receiver = self.local_receiver.take();
        let old_state = std::mem::take(&mut self.state);
        let old_public = self.public_receiver.replace(identity);
        let returns = self.function(method, &key);
        self.owner = old_owner;
        self.source = old_file;
        self.instance = old_instance;
        self.local_receiver = old_receiver;
        self.state = old_state;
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
                Some((
                    field.name().to_owned(),
                    AdmittedConstant {
                        ty: domain.ty(),
                        value: default,
                    },
                ))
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
        let (key, constructor) =
            crate::normalized::constructor_for_arity(owner, source_args.len())?;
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
        let prior_receiver = self.local_receiver.replace(layout);
        let prior_state = std::mem::take(&mut self.state);
        let initializer = self.runtime_function_key(&key);
        let result = self.function(constructor, &key);
        self.owner = prior_owner;
        self.source = prior_source;
        self.instance = prior_instance;
        self.local_receiver = prior_receiver;
        self.state = prior_state;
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
            if domain == Domain::Text && crate::normalized::nullable_text_field(row, field) {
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
                .zip(crate::normalized::integer_token(value).map(i128::from))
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
                        crate::normalized::integer_token(right).map(i128::from)
                    }
                    J::BinOp {
                        op: B::Eq,
                        left,
                        right,
                    } if matches!(right.as_ref(),J::Ident(slot) if slot==name) => {
                        crate::normalized::integer_token(left).map(i128::from)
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

    fn statements(
        &mut self,
        statements: &[S],
        scope: &mut Scope,
        returns: Domain,
        key: &str,
    ) -> Option<(Vec<Action>, bool)> {
        let constructor =
            crate::normalized::method_for_key(self.owner, key).is_some_and(|m| m.is_constructor());
        let mut steps = Vec::with_capacity(statements.len());
        let mut exits = false;
        for (index, statement) in statements.iter().enumerate() {
            if exits {
                return None;
            }
            let (step, terminal) = match statement {
                S::VarDecl {
                    java_type,
                    name,
                    initializer: None,
                    ..
                } => {
                    use normalizer_ir::local::LocalIr;
                    let next = statements.get(index + 1);
                    let pending = if crate::normalized::exact_decimal_type(java_type) {
                        statements[index+1..].iter().take_while(|statement|matches!(statement,
                            S::LocalIr(_) | S::VarDecl{initializer:None,..})).find(|statement|
                                matches!(statement,S::LocalIr(LocalIr::Decimal(operation)) if &operation.binding==name))
                    } else {
                        None
                    };
                    let Some(S::LocalIr(instruction)) = pending.or(next) else {
                        return None;
                    };
                    let expected = match instruction {
                        LocalIr::LocalMapEmpty { .. }
                            if (matches!(java_type,JavaType::Class(name)
                            if self.program.find_class(name).is_some_and(|owner|!owner.is_interface()))
                                || declared_map(java_type)) =>
                        {
                            Domain::LocalTextMap
                        }
                        LocalIr::LocalMapGet { .. }
                            if crate::normalized::platform_string_type(self.program, java_type) =>
                        {
                            Domain::NullableText
                        }
                        LocalIr::Relation(query)
                            if matches!(
                                query.operation,
                                normalizer_ir::local::relation::Operation::OnRows(
                                    normalizer_ir::local::relation::RowOperation::Project(_)
                                )
                            ) =>
                        {
                            self.projected_row_domain(java_type)?
                        }
                        LocalIr::Relation(query)
                            if matches!(
                                query.operation,
                                normalizer_ir::local::relation::Operation::OnRows(
                                    normalizer_ir::local::relation::RowOperation::FirstRow
                                )
                            ) =>
                        {
                            Domain::Object(self.declared_row_owner(java_type)?)
                        }
                        _ => self
                            .local_domain(java_type)
                            .or_else(|| self.projected_row_domain(java_type))?,
                    };
                    let (destination, result_type) = match instruction {
                        LocalIr::LocalMapEmpty { binding } => (binding, Domain::LocalTextMap),
                        LocalIr::LocalMapGet { binding, .. } => (binding, Domain::NullableText),
                        LocalIr::IntegerRange(range) if !range.accumulate => {
                            (&range.binding, Domain::Integer)
                        }
                        LocalIr::Relation(query) if !query.accumulate => {
                            use normalizer_ir::local::relation::{Operation, RowOperation};
                            let output = match query.operation {
                                Operation::OnRows(RowOperation::Project(_))
                                    if matches!(expected, Domain::Rows(_)) =>
                                {
                                    expected
                                }
                                Operation::OnRows(RowOperation::EagerPath { .. }) => Domain::Array,
                                Operation::OnRows(RowOperation::FirstRow) => match expected {
                                    Domain::Object(layout) => Domain::OrderedRow(layout),
                                    _ => return None,
                                },
                                _ => Domain::Integer,
                            };
                            (&query.binding, output)
                        }
                        LocalIr::ProjectedUnionCount { binding, .. } => (binding, Domain::Integer),
                        LocalIr::MemberChoice { binding, .. } => (
                            binding,
                            match expected {
                                Domain::Object(layout) => Domain::ProjectedRecord(layout),
                                _ => Domain::Integer,
                            },
                        ),
                        LocalIr::SqlWrite(statement) => (&statement.binding, Domain::Integer),
                        LocalIr::Decimal(operation) => (&operation.binding, Domain::Decimal),
                        _ => return None,
                    };
                    let matches = expected == result_type
                        || matches!((expected,result_type),(Domain::Object(a),Domain::OrderedRow(b)) if a==b)
                        || matches!((expected,result_type),(Domain::Object(a),Domain::ProjectedRecord(b)) if a==b);
                    if !matches
                        || destination != name
                        || scope.insert(name.clone(), result_type).is_some()
                    {
                        return None;
                    }
                    continue;
                }
                S::LocalIr(normalizer_ir::local::LocalIr::LocalMapEmpty { binding }) => {
                    if scope.get(binding) != Some(&Domain::LocalTextMap)
                        || !matches!(
                        index.checked_sub(1).and_then(|i|statements.get(i)),Some(S::VarDecl {name,initializer:None,..}) if name==binding)
                    {
                        return None;
                    }
                    (
                        Action::LocalMapEmpty {
                            binding: binding.clone(),
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::LocalMapPut {
                    binding,
                    key,
                    value,
                }) => {
                    if scope.get(binding) != Some(&Domain::LocalTextMap)
                        || !Self::map_text(value, scope)
                    {
                        return None;
                    }
                    (
                        Action::LocalMapPut {
                            binding: binding.clone(),
                            key: key.clone(),
                            value: value.clone(),
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::LocalMapGet {
                    binding,
                    source,
                    key,
                    fallback,
                }) => {
                    if returns != Domain::NullableText {
                        return self.refuse(
                            "NORM-PROJECT",
                            "local map text result must declare a nullable return",
                        );
                    }
                    if scope.get(source) != Some(&Domain::LocalTextMap)
                        || !Self::map_text(fallback, scope)
                        || scope.get(binding) != Some(&Domain::NullableText)
                        || !matches!(index.checked_sub(1).and_then(|i|statements.get(i)),
                            Some(S::VarDecl {name,initializer:None,..}) if name==binding)
                    {
                        return None;
                    }
                    (
                        Action::LocalMapGet {
                            binding: binding.clone(),
                            source: source.clone(),
                            key: key.clone(),
                            fallback: fallback.clone(),
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::MemberChoice {
                    binding,
                    members,
                    empty,
                }) => {
                    use normalizer_ir::local::MemberChoiceFallback;
                    if let Some(Domain::ProjectedRecord(layout)) = scope.get(binding).copied() {
                        let MemberChoiceFallback::Local(empty) = empty else {
                            return self.refuse(
                                "NORM-PROJECT",
                                "record choice needs a same-type record parameter fallback",
                            );
                        };
                        if scope.get(members) != Some(&Domain::RecordArray(layout))
                            || scope.get(empty) != Some(&Domain::Object(layout))
                        {
                            return self.refuse(
                                "NORM-PROJECT",
                                "record choice needs a same-type record parameter fallback",
                            );
                        }
                        let shape = self.row_layout(layout)?;
                        let owner = self.program.classes().get(layout)?;
                        self.uses_member_choice = true;
                        steps.push(Action::ChooseRecordMember {
                            binding: binding.clone(),
                            members: members.clone(),
                            empty: empty.clone(),
                            nominal: owner.full_name(),
                            layout: shape.fields,
                        });
                        continue;
                    }
                    if scope.get(members) != Some(&Domain::Array) {
                        return self.refuse(
                            "NORM-PROJECT",
                            "member choice requires a direct integer source array",
                        );
                    }
                    if scope.get(binding) != Some(&Domain::Integer)
                        || matches!(empty, MemberChoiceFallback::Local(name) if scope.get(name)!=Some(&Domain::Integer))
                        || !matches!(index.checked_sub(1).and_then(|i| statements.get(i)),
                            Some(S::VarDecl {name, initializer: None,..}) if name == binding)
                    {
                        return None;
                    }
                    self.uses_member_choice = true;
                    (
                        Action::ChooseIntegerMember {
                            binding: binding.clone(),
                            members: members.clone(),
                            empty: empty.clone(),
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::SqlWrite(statement)) => {
                    use normalizer_ir::local::ScalarOperand;
                    if scope.get(&statement.binding) != Some(&Domain::Integer)
                        || !matches!(index.checked_sub(1).and_then(|i| statements.get(i)),
                            Some(S::VarDecl {name, initializer: None,..}) if name == &statement.binding)
                        || !((normalizer_ir::exception_catalog::builtin_exception_name(&statement.exception) == Some(statement.exception.as_str())) || self.evidence.exception_parents.contains_key(&statement.exception))
                        || statement.operands().any(|(_,value)| {
                            matches!(value,ScalarOperand::Local(name) if !matches!(scope.get(name),Some(Domain::Integer|Domain::Text)))
                        }) {
                        return None;
                    }
                    (
                        Action::WriteSql {
                            statement: Box::new(statement.clone()),
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::Decimal(operation)) => {
                    if scope.get(&operation.binding) != Some(&Domain::Decimal) {
                        return None;
                    }
                    (
                        Action::LocalDecimal {
                            operation: Box::new(operation.clone()),
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::IntegerRange(range)) => {
                    if scope.get(&range.binding) != Some(&Domain::Integer) {
                        return None;
                    }
                    let fresh = matches!(index.checked_sub(1).and_then(|i| statements.get(i)),
                        Some(S::VarDecl {name, initializer: None,..}) if *name==range.binding);
                    (
                        Action::LocalRange {
                            range: Box::new(range.clone()),
                            fresh,
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::Relation(query)) => {
                    use normalizer_ir::local::relation::{Operation, RowOperation};
                    let destination = scope.get(&query.binding).copied()?;
                    let source = scope.get(&query.source).copied();
                    if let (
                        Operation::OnRows(RowOperation::EagerPath { link, leaf }),
                        Domain::Array,
                        Some(Domain::RecordArray(row)),
                    ) = (&query.operation, destination, source)
                    {
                        if !query.clauses.is_empty() {
                            return None;
                        }
                        let row = self.program.classes().get(row)?;
                        let member = row.fields().iter().find(|f| f.name() == link)?;
                        let child = self
                            .program
                            .classes()
                            .get(self.declared_row_owner(member.java_type())?)?;
                        if !child
                            .fields()
                            .iter()
                            .any(|f| f.name() == leaf && crate::normalized::integral(f.java_type()))
                        {
                            return self.refuse(
                                "NORM-PROJECT",
                                "eager projection leaf must be a declared integer",
                            );
                        }
                        steps.push(Action::ProjectEagerIntegerField {
                            binding: query.binding.clone(),
                            source: query.source.clone(),
                            link: link.clone(),
                            leaf: leaf.clone(),
                            optional: crate::normalized::source_nullable_field(row, member),
                        });
                        continue;
                    }
                    let source_layout = if let Some(Domain::RecordArray(row)) = source {
                        Some(Box::new(self.row_layout(row)?))
                    } else {
                        None
                    };
                    let layout = match (&query.operation, destination, source) {
                        (
                            Operation::OnRows(
                                RowOperation::Count { .. }
                                | RowOperation::CountProjection { .. }
                                | RowOperation::Sum(_),
                            ),
                            Domain::Integer,
                            Some(Domain::RecordArray(_)),
                        ) => None,
                        (
                            Operation::OnRows(RowOperation::Project(_)),
                            Domain::Rows(layout),
                            Some(Domain::RecordArray(_)),
                        ) => Some(Box::new(self.row_layout(layout)?)),

                        (
                            Operation::OnRows(RowOperation::FirstRow),
                            Domain::OrderedRow(layout),
                            Some(Domain::Rows(_)),
                        ) => Some(Box::new(self.row_layout(layout)?)),

                        (
                            Operation::NestedSum { .. },
                            Domain::Integer,
                            Some(Domain::NestedArray),
                        ) if self.entry_target == key => None,

                        (
                            Operation::OnRows(RowOperation::Project(_)),
                            Domain::Rows(layout),
                            None | Some(Domain::Rows(_)),
                        ) => Some(Box::new(self.row_layout(layout)?)),
                        (
                            Operation::OnRows(
                                RowOperation::Count { .. }
                                | RowOperation::CountProjection { .. }
                                | RowOperation::Sum(_)
                                | RowOperation::GroupCount { .. }
                                | RowOperation::FirstValue { .. },
                            ),
                            Domain::Integer,
                            Some(Domain::Rows(_)),
                        ) => None,
                        (
                            Operation::JoinCount { source, .. },
                            Domain::Integer,
                            Some(Domain::Rows(_)),
                        ) if matches!(scope.get(source), Some(Domain::Rows(_))) => None,
                        (
                            Operation::FirstArray { .. }
                            | Operation::OnRows(
                                RowOperation::Count { .. }
                                | RowOperation::CountProjection { .. }
                                | RowOperation::Sum(_),
                            ),
                            Domain::Integer,
                            Some(Domain::Array),
                        ) => {
                            self.uses_borrowed_array_query = true;
                            None
                        }
                        (Operation::JoinCount { .. }, _, _) => {
                            return self
                                .refuse("NORM-PROJECT", "join requires two typed table bindings")
                        }
                        _ => return None,
                    };
                    (
                        Action::CheckedRelation {
                            query: Box::new(query.clone()),
                            layout,
                            source_layout,
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::ProjectedUnionCount {
                    binding,
                    first,
                    remaining,
                }) => {
                    if scope.get(binding) != Some(&Domain::Integer)
                        || std::iter::once(first)
                            .chain(remaining)
                            .any(|(source, _)| !matches!(scope.get(source), Some(Domain::Rows(_))))
                    {
                        return self.refuse(
                            "NORM-PROJECT",
                            "projected union needs a declared table row source",
                        );
                    }
                    (
                        Action::ProjectedUnionCount {
                            binding: binding.clone(),
                            first: first.clone(),
                            remaining: remaining.clone(),
                        },
                        false,
                    )
                }

                S::VarDecl {
                    java_type,
                    name,
                    initializer: Some(initializer),
                    ..
                } => {
                    let shape = self.local_domain(java_type).map(|shape| {
                        if shape == Domain::Text
                            && matches!(
                                returns,
                                Domain::Bool | Domain::Integer | Domain::NullableText
                            )
                            && Self::assigns_source_local(&statements[index + 1..], name)
                        {
                            Domain::NullableText
                        } else {
                            shape
                        }
                    });
                    let open_alias = match (shape, initializer) {
                        (Some(Domain::Interface(wanted)), J::Ident(source))
                            if scope.get(source) == Some(&Domain::OpenInterface(wanted)) =>
                        {
                            Some(wanted)
                        }
                        _ => None,
                    };
                    let (expected, value) = if let Some(layout) = open_alias {
                        (
                            Domain::OpenInterface(layout),
                            self.expression(initializer, scope)?.1,
                        )
                    } else if let Some(
                        shape @ (Domain::Interface(_) | Domain::SpecializedInterface(_, _)),
                    ) = shape
                    {
                        (
                            shape,
                            self.destination_expression(initializer, scope, shape)?,
                        )
                    } else {
                        let (actual, value) = self.expression(initializer, scope)?;
                        if shape == Some(Domain::WideValue)
                            && matches!(
                                actual,
                                Domain::Object(_)
                                    | Domain::NullReference
                                    | Domain::KnownWideReference
                            )
                        {
                            (
                                Domain::KnownWideReference,
                                Self::assignment(self.program, (actual, value), Domain::WideValue)?,
                            )
                        } else if let Domain::ProjectedRecord(layout) = actual {
                            if self.declared_row_owner(java_type) != Some(layout) {
                                return None;
                            }
                            (actual, value)
                        } else if actual == Domain::NullableText && shape == Some(Domain::Text) {
                            (actual, value)
                        } else {
                            let expected = shape?;
                            (expected, self.bound_assignment((actual, value), expected)?)
                        }
                    };
                    if scope.insert(name.clone(), expected).is_some() {
                        return None;
                    }
                    (
                        Action::Let {
                            name: name.clone(),
                            value,
                        },
                        false,
                    )
                }
                S::Assign { target, value, .. } => {
                    if let J::Ident(name) = target {
                        if let Some(expected) = scope.get(name).copied() {
                            let value = self.destination_expression(value, scope, expected)?;
                            steps.push(Action::AssignLocal {
                                name: name.clone(),
                                value,
                            });
                            continue;
                        }
                    }
                    if let J::ArrayAccess { target, index } = target {
                        if !(matches!(target.as_ref(), J::Ident(name) if scope.get(name)==Some(&Domain::Array))
                            || self
                                .entry_field(target, scope)
                                .is_some_and(|name| self.state[&name] == Domain::Array))
                            || !matches!(index.as_ref(), J::Lit(JavaLit::Int(_) | JavaLit::Char(_)))
                        {
                            return None;
                        }
                        let (_, array) = self.expression(target, scope)?;
                        let (Domain::Integer, index) = self.expression(index, scope)? else {
                            return None;
                        };
                        let (Domain::Integer, value) = self.expression(value, scope)? else {
                            return None;
                        };
                        self.stores_array = true;
                        steps.push(Action::StoreArray {
                            array,
                            index,
                            value,
                            out_of_bounds: "java.lang.ArrayIndexOutOfBoundsException".into(),
                        });
                        continue;
                    }
                    if let (Some(layout), J::Ident(field)) = (self.local_receiver, target) {
                        let expected = self.layout_field(layout, field)?;
                        if matches!(expected, Domain::Object(_)) && !constructor {
                            self.stores_reference = true;
                        }
                        let value = Self::assignment(
                            self.program,
                            self.expression(value, scope)?,
                            expected,
                        )?;
                        steps.push(Action::StoreObjectField {
                            object: Node::Var {
                                name: "this".into(),
                            },
                            field: field.clone(),
                            value,
                        });
                        continue;
                    }
                    if self.entry_field(target, scope).is_none() {
                        let J::FieldAccess { target, field } = target else {
                            return None;
                        };
                        // In this profile a receiver read is a local identity
                        // acquisition, so a compound RHS cannot replay effects.
                        if !matches!(target.as_ref(),J::Ident(name) if scope.contains_key(name)
                            || self.local_receiver.is_some_and(|layout|self.layout_field(layout,name).is_some()))
                            && self.entry_field(target, scope).is_none()
                        {
                            return None;
                        }
                        let (shape, object) = self.expression(target, scope)?;
                        if matches!(shape, Domain::ProjectedRecord(_)) {
                            return self.refuse(
                                "NORM-SOURCE-TYPE",
                                format!(
                                "field {field} of the acquired immutable record is not writable"
                            ),
                            );
                        }
                        let Domain::Object(layout) = shape else {
                            return None;
                        };
                        let expected = self.layout_field(layout, field)?;
                        if matches!(expected, Domain::Object(_))
                            && !(constructor
                                && matches!(target.as_ref(),J::Ident(name) if name=="this"))
                        {
                            self.stores_reference = true;
                        }
                        let value = Self::assignment(
                            self.program,
                            self.expression(value, scope)?,
                            expected,
                        )?;
                        steps.push(Action::StoreObjectField {
                            object,
                            field: field.clone(),
                            value,
                        });
                        continue;
                    }
                    let field = self.entry_field(target, scope)?;
                    let expected = self.state[&field];
                    if !matches!(
                        expected,
                        Domain::Integer | Domain::Bool | Domain::Text | Domain::NullableText
                    ) {
                        return None;
                    }
                    let value = self
                        .destination_expression(value, scope, expected)
                        .or_else(|| {
                            self.refuse(
                                "NORM-PROJECT",
                                "entry scalar state assignment type mismatch",
                            )
                        })?;
                    (
                        Action::WriteState {
                            target: vec![field],
                            value,
                            condition: None,
                        },
                        false,
                    )
                }
                S::ExprStmt(expression @ J::MethodCall { .. }) => {
                    let (_, value) = self.expression(expression, scope)?;
                    (Action::Discard { value }, false)
                }
                S::ThisConstructor(args) if self.local_receiver.is_some() => {
                    let (_, constructor) =
                        crate::normalized::constructor_for_arity(self.owner, args.len())?;
                    let (target, _) =
                        crate::normalized::constructor_for_arity(self.owner, args.len())?;
                    let lowered = args
                        .iter()
                        .zip(constructor.params())
                        .map(|(arg, (t, _))| {
                            self.destination_expression(arg, scope, self.local_domain(t)?)
                        })
                        .collect::<Option<Vec<_>>>()?;
                    let function = self.runtime_function_key(&target);
                    if self.function(constructor, &target)? != Domain::Unit {
                        return None;
                    }
                    let args = std::iter::once(Node::Var {
                        name: "this".into(),
                    })
                    .chain(lowered)
                    .collect();
                    (
                        Action::Discard {
                            value: Node::InvokeObject { function, args },
                        },
                        false,
                    )
                }
                S::ObjectSuperConstructor if self.local_receiver.is_some() => {
                    (Action::Scope { body: Vec::new() }, false)
                }
                S::Return(None) if returns == Domain::Unit => (unit_return(), true),
                S::Return(Some(expression)) => {
                    let value = self.return_value(expression, scope, returns)?;
                    (Action::Return { value }, true)
                }
                S::SwitchBreak | S::DoBreak | S::DoContinue | S::LoopBreak | S::LoopContinue => {
                    use normalizer_ir::executable::RegionExit;
                    let target = match statement {
                        S::SwitchBreak => RegionExit::Switch,
                        S::DoBreak | S::LoopBreak => RegionExit::LoopBreak,
                        S::DoContinue | S::LoopContinue => RegionExit::LoopNext,
                        _ => unreachable!(),
                    };
                    (Action::LeaveRegion { target }, true)
                }
                S::DoWhile { cond, body } => {
                    let (Domain::Bool, condition) = self.expression(cond, scope)? else {
                        return None;
                    };
                    let (body, _) = self.statements(body, &mut scope.clone(), returns, key)?;
                    (Action::PostTestLoop { body, condition }, false)
                }
                S::Switch {
                    selector,
                    cases,
                    default,
                    fall_through,
                } => {
                    let (domain, selector) = if let Some((name, op)) =
                        crate::normalized::switch_local_update(selector)
                    {
                        if scope.get(name) != Some(&Domain::Integer) {
                            return None;
                        }
                        (
                            Domain::Integer,
                            Node::UpdateIntegerLocal {
                                name: name.into(),
                                delta: if matches!(op, U::PreInc | U::PostInc) {
                                    1
                                } else {
                                    -1
                                },
                                yields_new: matches!(op, U::PreInc | U::PreDec),
                            },
                        )
                    } else {
                        self.expression(selector, scope)?
                    };
                    if !matches!(
                        domain,
                        Domain::Integer | Domain::Text | Domain::NullableText
                    ) {
                        return None;
                    }
                    let mut source_groups = cases
                        .iter()
                        .map(|(labels, body)| (Some(labels.as_slice()), body.as_slice()))
                        .collect::<Vec<_>>();
                    if let Some(flow) = fall_through {
                        if let Some(position) = flow.default_position {
                            source_groups.insert(position, (None, default));
                        }
                    } else if !default.is_empty() {
                        source_groups.push((None, default));
                    }
                    let has_default = source_groups.iter().any(|(labels, _)| labels.is_none());
                    let mut groups = Vec::with_capacity(source_groups.len());
                    let mut completion = Vec::with_capacity(source_groups.len());
                    for (index, (source_labels, body)) in source_groups.into_iter().enumerate() {
                        let mut labels = Vec::new();
                        let mut text_labels = Vec::new();
                        for label in source_labels.unwrap_or_default() {
                            match (domain, label) {
                                (Domain::Integer, J::Lit(JavaLit::Int(n))) => {
                                    labels.push(i64::from(*n))
                                }
                                (Domain::Integer, J::Lit(JavaLit::Char(n))) => {
                                    labels.push(i64::from(*n))
                                }
                                (Domain::Text | Domain::NullableText, J::Lit(JavaLit::Str(s))) => {
                                    text_labels.push(AdmittedConstant {
                                        ty: Ty::Text,
                                        value: b::lit_str(s),
                                    })
                                }
                                (
                                    Domain::Text | Domain::NullableText,
                                    J::Lit(JavaLit::StrUnits(s)),
                                ) => text_labels.push(AdmittedConstant {
                                    ty: Ty::Text,
                                    value: b::lit(math::Lit::from_text_units(s.clone())),
                                }),
                                _ => return None,
                            }
                        }
                        // A top-level separator exits this dispatch, not the
                        // method. Nested breaks require an explicit region.
                        let (body, breaks) = match body.split_last() {
                            Some((S::SwitchBreak, before)) => (before, true),
                            _ => (body, false),
                        };
                        let (body, exits) =
                            self.statements(body, &mut scope.clone(), returns, key)?;
                        let falls_through = !breaks
                            && fall_through
                                .as_ref()
                                .is_some_and(|flow| flow.continues[index]);
                        groups.push(DispatchGroup {
                            labels,
                            text_labels,
                            fallback: source_labels.is_none(),
                            falls_through,
                            body,
                        });
                        completion
                            .push(exits && !Self::leaves_current_switch(&groups.last()?.body));
                    }
                    let mut next_exits = false;
                    let mut all_exit = has_default;
                    for (group, exits) in groups.iter().zip(completion).rev() {
                        next_exits = exits || (group.falls_through && next_exits);
                        all_exit &= next_exits;
                    }
                    (Action::Dispatch { selector, groups }, all_exit)
                }
                S::Block(body) => {
                    let (body, exits) = self.statements(body, &mut scope.clone(), returns, key)?;
                    (Action::Scope { body }, exits)
                }
                S::For { cond, body, .. }
                    if crate::normalized::fixed_for::FixedFieldFor::from_for(statement)
                        .is_some() =>
                {
                    let proof = crate::normalized::fixed_for::FixedFieldFor::from_for(statement)?;
                    if !body.iter().all(|statement| matches!(statement,
                        S::Assign {target:J::Ident(name),..} if !proof.receivers.contains(&name.as_str()))) {
                        return None;
                    }
                    let reference = |name: &str| Some(Node::Var { name: name.into() });
                    let (Domain::Integer, initial) = self.expression(proof.initial_value, scope)?
                    else {
                        return None;
                    };
                    let (Domain::Bool, condition) = self.expression(cond.as_ref()?, scope)? else {
                        return None;
                    };
                    let setup = vec![
                        Action::RequirePrivateAlias {
                            references: proof
                                .receivers
                                .into_iter()
                                .map(reference)
                                .collect::<Option<Vec<_>>>()?,
                        },
                        Action::StoreObjectField {
                            object: reference(proof.receivers[0])?,
                            field: proof.field.into(),
                            value: initial,
                        },
                    ];
                    let update = vec![Action::StoreObjectField {
                        object: reference(proof.receivers[2])?,
                        field: proof.field.into(),
                        value: Node::Add {
                            left: Box::new(Node::ObjectField {
                                object: Box::new(reference(proof.receivers[2])?),
                                field: proof.field.into(),
                                returns: Ty::Integer,
                            }),
                            right: Box::new(
                                Self::constant(
                                    Domain::Integer,
                                    b::lit_int(i64::try_from(proof.step).ok()?),
                                )
                                .1,
                            ),
                        },
                    }];
                    let (body, _) = self.statements(body, &mut scope.clone(), returns, key)?;
                    (
                        Action::BoundedLoop {
                            max_iterations: usize::try_from(proof.count).ok()?,
                            setup,
                            condition,
                            update,
                            body,
                        },
                        false,
                    )
                }
                S::For { .. }
                    if crate::normalized::fixed_for::RectangularCounter::from_for(statement)
                        .is_some() =>
                {
                    let proof =
                        crate::normalized::fixed_for::RectangularCounter::from_for(statement)?;
                    if scope.get(proof.target) != Some(&Domain::Integer) {
                        return None;
                    }
                    let bounds = proof
                        .bounds
                        .iter()
                        .map(|(name, inclusive)| {
                            (scope.get(*name) == Some(&Domain::Integer)).then_some((
                                Node::Var {
                                    name: (*name).into(),
                                },
                                *inclusive,
                            ))
                        })
                        .collect::<Option<Vec<_>>>()?;
                    let initial = Box::new(Node::Var {
                        name: proof.target.into(),
                    });
                    (
                        Action::AssignLocal {
                            name: proof.target.into(),
                            value: Node::RectangularCount {
                                initial,
                                increment: proof.increment,
                                bounds,
                            },
                        },
                        false,
                    )
                }
                S::ForEach {
                    var_type,
                    var_name,
                    iterable,
                    body,
                } if crate::normalized::integral(var_type) => {
                    let (total, offset) = crate::normalized::array_sum(var_name, body)?;
                    if scope.get(total) != Some(&Domain::Integer) {
                        return None;
                    }
                    let (Domain::Array, array) = self.expression(iterable, scope)? else {
                        return None;
                    };
                    (
                        Action::AssignLocal {
                            name: total.into(),
                            value: Node::SumAcquiredIntegerArray {
                                array: Box::new(array),
                                initial: Box::new(Node::Var { name: total.into() }),
                                offset,
                            },
                        },
                        false,
                    )
                }
                S::For {
                    init, cond, body, ..
                } if crate::normalized::fixed_for::BoundedControlFor::from_for(statement)
                    .is_some() =>
                {
                    let proof =
                        crate::normalized::fixed_for::BoundedControlFor::from_for(statement)?;
                    let mut lexical = scope.clone();
                    let init = match init.as_deref()? {
                        S::Block(initial) => initial.as_slice(),
                        initial => std::slice::from_ref(initial),
                    };
                    let setup = self.statements(init, &mut lexical, returns, key)?.0;
                    let (Domain::Bool, condition) = self.expression(cond.as_ref()?, &lexical)?
                    else {
                        return None;
                    };
                    let update = vec![Action::AssignLocal {
                        name: proof.counter.into(),
                        value: Node::Add {
                            left: Box::new(Node::Var {
                                name: proof.counter.into(),
                            }),
                            right: Box::new(Self::constant(Domain::Integer, b::lit_int(1)).1),
                        },
                    }];
                    let (body, _) = self.statements(body, &mut lexical, returns, key)?;
                    if Self::assigns_slot(&body, proof.counter) {
                        return self.refuse("NORM-LOOP", "a source write to the induction slot invalidates the finite iteration proof");
                    }
                    (
                        Action::ClosedInductionLoop {
                            max_iterations: proof.candidate_limit,
                            setup,
                            condition,
                            update,
                            body,
                        },
                        false,
                    )
                }
                S::For {
                    init,
                    cond,
                    update,
                    body,
                } => {
                    use crate::normalized::fixed_for::FixedFor;
                    let header =
                        FixedFor::from_header(init.as_deref(), cond.as_ref(), update.as_ref())?;
                    let count = usize::try_from(header.count).ok()?;
                    let mut lexical = scope.clone();
                    let setup = if header.assigns_outer {
                        if lexical.get(header.counter) != Some(&Domain::Integer) {
                            return None;
                        }
                        vec![Action::AssignLocal {
                            name: header.counter.into(),
                            value: Self::constant(
                                Domain::Integer,
                                b::lit_int(i64::try_from(header.start).ok()?),
                            )
                            .1,
                        }]
                    } else {
                        let init = match init.as_deref()? {
                            S::Block(init) => init.as_slice(),
                            declaration => std::slice::from_ref(declaration),
                        };
                        self.statements(init, &mut lexical, returns, key)?.0
                    };
                    let (Domain::Bool, condition) = self.expression(cond.as_ref()?, &lexical)?
                    else {
                        return None;
                    };
                    let update = vec![Action::AssignLocal {
                        name: header.counter.into(),
                        value: Node::Add {
                            left: Box::new(Node::Var {
                                name: header.counter.into(),
                            }),
                            right: Box::new(
                                Self::constant(
                                    Domain::Integer,
                                    b::lit_int(i64::try_from(header.step).ok()?),
                                )
                                .1,
                            ),
                        },
                    }];
                    let forward =
                        Self::forward_counter_writes(body, header.counter, header.step, None);
                    let (body, _) = self.statements(body, &mut lexical, returns, key)?;
                    if Self::assigns_slot(&body, header.counter) && !forward {
                        return self.refuse("NORM-LOOP", "a source write to the induction slot invalidates the finite iteration proof");
                    }
                    (
                        Action::BoundedLoop {
                            max_iterations: count,
                            setup,
                            condition,
                            update,
                            body,
                        },
                        false,
                    )
                }
                S::Try {
                    resource,
                    body,
                    catches,
                    finally_block,
                } => {
                    let mut lexical = scope.clone();
                    let resource_plan = if let Some(r) = resource.as_deref() {
                        let (binding, close) =
                            crate::normalized::closed_resource_binding(self.program, r)?;
                        let setup = self
                            .statements(std::slice::from_ref(r), &mut lexical, returns, key)?
                            .0;
                        let Domain::Object(layout) = lexical.get(binding).copied()? else {
                            return None;
                        };
                        let (function, returned) = self.compile_for_receiver(layout, &close)?;
                        if returned != Domain::Unit {
                            return None;
                        }
                        let release = Node::InvokeObject {
                            function,
                            args: vec![Node::Var {
                                name: binding.into(),
                            }],
                        };
                        let ignore = catches
                            .iter()
                            .filter(|c| !crate::normalized::rethrows_caught_value(c))
                            .flat_map(|c| c.exception_classes().iter())
                            .map(|name| self.evidence.exception_bindings.get(key)?.get(name))
                            .collect::<Option<Vec<_>>>()?;
                        let known = self
                            .evidence
                            .exception_parents
                            .keys()
                            .cloned()
                            .chain(crate::normalized::builtin_exception_names().map(str::to_owned))
                            .filter(|class| {
                                ignore.iter().any(|parent| {
                                    crate::normalized::subtype(
                                        class,
                                        parent,
                                        &self.evidence.exception_parents,
                                    )
                                })
                            })
                            .collect();
                        Some((setup, release, known))
                    } else {
                        None
                    };
                    let (mut protected, mut exits) =
                        self.statements(body, &mut lexical, returns, key)?;
                    if let Some((setup, release, ignored_primary)) = resource_plan {
                        protected = vec![Action::ResourceScope {
                            setup,
                            body: protected,
                            release,
                            ignored_primary,
                        }];
                    }
                    if Self::has_local_assignment(&protected) {
                        return None;
                    }
                    if !catches.is_empty() {
                        let mut handlers = Vec::with_capacity(catches.len());
                        for catch in catches {
                            let declared = catch
                                .exception_classes()
                                .iter()
                                .map(|name| self.evidence.exception_bindings.get(key)?.get(name))
                                .collect::<Option<Vec<_>>>()?;
                            let hierarchy = &self.evidence.exception_parents;
                            let classes = hierarchy
                                .keys()
                                .cloned()
                                .chain(
                                    crate::normalized::builtin_exception_names().map(str::to_owned),
                                )
                                .chain(declared.iter().map(|name| (*name).clone()))
                                .filter(|name| {
                                    declared.iter().any(|caught| {
                                        crate::normalized::subtype(name, caught, hierarchy)
                                    })
                                })
                                .collect::<BTreeSet<_>>()
                                .into_iter()
                                .collect();
                            let (steps, terminates) =
                                if crate::normalized::rethrows_caught_value(catch) {
                                    (vec![Action::Rethrow], true)
                                } else {
                                    let mut lexical = scope.clone();
                                    lexical.remove(catch.var_name());
                                    self.statements(catch.body(), &mut lexical, returns, key)?
                                };
                            if Self::has_local_assignment(&steps) {
                                return None;
                            }
                            handlers.push(HandlerArm {
                                classes,
                                body: steps,
                            });
                            exits &= terminates;
                        }
                        protected = vec![Action::Handle {
                            body: protected,
                            handlers,
                        }];
                    }
                    if let Some(cleanup) = finally_block {
                        let (cleanup, cleanup_exit) =
                            self.statements(cleanup, &mut scope.clone(), returns, key)?;
                        // Pending exits carry heap effects; crossing this
                        // region with assigned lexical locals needs per-exit frames.
                        if Self::has_local_assignment(&cleanup) {
                            return None;
                        }
                        (Action::Unwind { protected, cleanup }, exits || cleanup_exit)
                    } else {
                        let [handle]: [Action; 1] = protected.try_into().ok()?;
                        (handle, exits)
                    }
                }
                S::Throw(expression) => {
                    use crate::normalized::NativeThrowMessage;
                    let (class, payload) = if let Some((class, payload)) =
                        crate::normalized::native_literal_throw(expression)
                    {
                        (class.to_owned(), payload)
                    } else if matches!(expression, J::Lit(JavaLit::Null)) {
                        (
                            "java.lang.NullPointerException".into(),
                            NativeThrowMessage::Absent,
                        )
                    } else {
                        let raw = crate::normalized::type_only_throw_name(statement)?;
                        (
                            self.evidence.exception_bindings.get(key)?.get(raw)?.clone(),
                            NativeThrowMessage::Absent,
                        )
                    };
                    let payload = match payload {
                        NativeThrowMessage::Absent => None,
                        NativeThrowMessage::Null => Some(b::lit_null()),
                        NativeThrowMessage::Text(text) => Some(b::lit_str(text)),
                        NativeThrowMessage::TextUnits(units) => {
                            Some(b::lit(math::Lit::from_text_units(units.to_vec())))
                        }
                    };
                    let payload = payload.map(|value| {
                        Node::Const(AdmittedConstant {
                            ty: Ty::Text,
                            value,
                        })
                    });
                    (Action::Throw { class, payload }, true)
                }
                S::If {
                    cond,
                    then_block,
                    else_block,
                } if cond.direct_type_pattern().is_some() => {
                    let pattern = cond.direct_type_pattern()?;
                    if !crate::normalized::platform_string_type(self.program, pattern.target)
                        || scope.contains_key(pattern.name)
                    {
                        return None;
                    }
                    let (domain, operand) = self.expression(pattern.operand, scope)?;
                    if !matches!(
                        domain,
                        Domain::WideValue
                            | Domain::KnownWideReference
                            | Domain::Text
                            | Domain::NullReference
                    ) {
                        return None;
                    }
                    let captured = format!("<pattern:{}>", self.next_pattern);
                    self.next_pattern += 1;
                    steps.push(Action::Let {
                        name: captured.clone(),
                        value: operand,
                    });
                    let mut matching = scope.clone();
                    matching.insert(pattern.name.into(), Domain::Text);
                    let narrowed = Action::Let {
                        name: pattern.name.into(),
                        value: Node::WideTextProjection {
                            value: Box::new(Node::Var {
                                name: captured.clone(),
                            }),
                        },
                    };
                    let no_block = else_block.as_deref().unwrap_or_default();
                    let ((mut yes, yes_exit), (mut no, no_exit)) = if pattern.matched_when_true {
                        (
                            self.statements(then_block, &mut matching, returns, key)?,
                            self.statements(no_block, &mut scope.clone(), returns, key)?,
                        )
                    } else {
                        (
                            self.statements(then_block, &mut scope.clone(), returns, key)?,
                            self.statements(no_block, &mut matching, returns, key)?,
                        )
                    };
                    if pattern.matched_when_true {
                        yes.insert(0, narrowed);
                    } else {
                        no.insert(0, narrowed);
                    }
                    let condition = Node::WideTextTest {
                        value: Box::new(Node::Var { name: captured }),
                    };
                    let condition = if pattern.matched_when_true {
                        condition
                    } else {
                        Node::Not {
                            value: Box::new(condition),
                        }
                    };
                    let export = if S::pattern_in_continuation(
                        pattern.matched_when_true,
                        then_block,
                        else_block.as_deref(),
                    ) {
                        scope.insert(pattern.name.into(), Domain::Text);
                        Some((pattern.name.into(), pattern.matched_when_true))
                    } else {
                        None
                    };
                    (
                        Action::PatternBranch {
                            condition,
                            yes,
                            no,
                            export,
                        },
                        yes_exit && no_exit,
                    )
                }
                S::If {
                    cond,
                    then_block,
                    else_block,
                } => {
                    let (Domain::Bool, condition) = self.expression(cond, scope)? else {
                        return None;
                    };
                    let (yes, yes_exit) =
                        self.statements(then_block, &mut scope.clone(), returns, key)?;
                    let (no, no_exit) = self.statements(
                        else_block.as_deref().unwrap_or_default(),
                        &mut scope.clone(),
                        returns,
                        key,
                    )?;
                    (Action::Branch { condition, yes, no }, yes_exit && no_exit)
                }
                _ => return None,
            };
            steps.push(step);
            exits = terminal;
        }
        Some((steps, exits))
    }

    fn leaves_current_switch(steps: &[Action]) -> bool {
        steps.iter().any(|step| match step {
            Action::LeaveRegion {
                target: normalizer_ir::executable::RegionExit::Switch,
            } => true,
            Action::Scope { body } | Action::PostTestLoop { body, .. } => {
                Self::leaves_current_switch(body)
            }
            Action::Branch { yes, no, .. } => {
                Self::leaves_current_switch(yes) || Self::leaves_current_switch(no)
            }
            Action::Handle { body, handlers } => {
                Self::leaves_current_switch(body)
                    || handlers
                        .iter()
                        .any(|handler| Self::leaves_current_switch(&handler.body))
            }
            Action::Unwind { protected, cleanup } => {
                Self::leaves_current_switch(protected) || Self::leaves_current_switch(cleanup)
            }
            _ => false,
        })
    }

    fn has_local_assignment(steps: &[Action]) -> bool {
        Self::any_slot_assignment(steps, None)
    }

    fn assigns_slot(steps: &[Action], name: &str) -> bool {
        Self::any_slot_assignment(steps, Some(name))
    }

    fn any_slot_assignment(steps: &[Action], slot: Option<&str>) -> bool {
        let assigns = |body: &[Action]| Self::any_slot_assignment(body, slot);
        steps.iter().any(|step| match step {
            Action::AssignLocal { name, .. } => slot.is_none_or(|slot| slot == name),
            Action::LocalMapPut { binding, .. } => slot.is_none_or(|slot| slot == binding),
            Action::ChooseRecordMember { binding, .. } => slot.is_none_or(|slot| slot == binding),
            Action::ChooseIntegerMember { binding, .. } => slot.is_none_or(|slot| slot == binding),
            Action::WriteSql { statement } => slot.is_none_or(|slot| slot == statement.binding),
            Action::ProjectEagerIntegerField { binding, .. } => {
                slot.is_none_or(|slot| slot == binding)
            }
            Action::CheckedRelation { query, .. } => slot.is_none_or(|slot| slot == query.binding),
            Action::ProjectedUnionCount { binding, .. } => slot.is_none_or(|slot| slot == binding),
            Action::LocalIr { query } => slot.is_none_or(|slot| slot == query.binding),
            Action::LocalDecimal { operation } => slot.is_none_or(|slot| slot == operation.binding),
            Action::LocalRange { range, fresh } => {
                !fresh && slot.is_none_or(|slot| slot == range.binding)
            }
            Action::Scope { body } | Action::PostTestLoop { body, .. } => assigns(body),
            Action::Branch { yes, no, .. } | Action::PatternBranch { yes, no, .. } => {
                assigns(yes) || assigns(no)
            }
            Action::Dispatch { selector, groups } => {
                matches!(selector, Node::UpdateIntegerLocal {name,..}
                if slot.is_none_or(|slot|slot==name))
                    || groups.iter().any(|group| assigns(&group.body))
            }
            Action::BoundedLoop {
                setup,
                update,
                body,
                ..
            }
            | Action::ClosedInductionLoop {
                setup,
                update,
                body,
                ..
            } => assigns(setup) || assigns(update) || assigns(body),
            Action::ResourceScope { setup, body, .. } => assigns(setup) || assigns(body),
            Action::Unwind { protected, cleanup } => assigns(protected) || assigns(cleanup),
            Action::Handle { body, handlers } => {
                assigns(body) || handlers.iter().any(|handler| assigns(&handler.body))
            }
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
            if let Some(interface) = crate::normalized::specialized_interface(self.program, ty) {
                let declaration = self
                    .program
                    .classes()
                    .iter()
                    .position(|c| c.full_name() == interface.full_name())?;
                let witness = self.program.classes().iter().position(|c| {
                    !c.is_interface()
                        && crate::normalized::implements_specialization(self.program, c, ty)
                })?;
                return Some(Domain::SpecializedInterface(declaration, witness));
            }
        }
        if let JavaType::Generic(owner, _) = ty {
            crate::normalized::generic_product::instantiated(self.program, ty)?;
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
            let specialized = crate::normalized::specialized_interface(self.program, ty)?;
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
                        && !crate::normalized::source_nullable_field(class, field))
                    || field.initializer().is_some_and(|value| {
                        crate::normalized::closed_field_initializer(field.java_type(), value)
                            .is_none()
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
        if domain == Domain::Text && crate::normalized::nullable_text_field(class, field) {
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
        if self.local_receiver.is_some() || self.owner.full_name() != self.entry_owner {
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
        self.state.contains_key(name).then(|| name.clone())
    }

    fn map_text(value: &normalizer_ir::local::MapText, scope: &Scope) -> bool {
        !matches!(value,normalizer_ir::local::MapText::Local(name)
            if !matches!(scope.get(name),Some(Domain::Text|Domain::NullableText)))
    }

    fn constant(domain: Domain, value: Expr) -> (Domain, Node) {
        (
            domain,
            Node::Const(AdmittedConstant {
                ty: domain.ty(),
                value,
            }),
        )
    }

    fn assignment(program: &JavaProgram, value: (Domain, Node), expected: Domain) -> Option<Node> {
        match value {
            (actual, node) if actual == expected => Some(node),
            (Domain::Object(actual), node)
                if Self::interface_contract(program, expected).is_some() =>
            {
                crate::normalized::implements_specialization(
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

    fn expression(&mut self, expression: &J, scope: &Scope) -> Option<(Domain, Node)> {
        use Domain::{Bool, Integer, Text};
        Some(match expression {
            J::Ident(name) if scope.contains_key(name) => {
                if scope[name] == Domain::LocalTextMap {
                    return self.refuse(
                        "NORM-PROJECT",
                        "local map carrier can only be used through declared map operators",
                    );
                }
                (scope[name], Node::Var { name: name.clone() })
            }
            J::Ident(_) | J::FieldAccess { .. }
                if self.bound_assembly(expression, scope).is_some() =>
            {
                let slot = self.bound_assembly(expression, scope)?;
                (
                    slot.domain,
                    Node::AssemblyReference {
                        identity: slot.identity.clone(),
                        nominal: slot.nominal.clone(),
                    },
                )
            }
            J::Ident(name)
                if name == "this"
                    && self.instance
                    && self.owner.full_name() == self.entry_owner =>
            {
                let idx = self
                    .program
                    .classes()
                    .iter()
                    .position(|class| class.full_name() == self.entry_owner)?;
                (
                    Domain::Object(idx),
                    Node::EntryReceiverReference {
                        nominal: self.entry_owner.clone(),
                    },
                )
            }
            J::Ident(field) if self.local_receiver.is_some() => {
                let domain = self.layout_field(self.local_receiver?, field)?;
                (
                    domain,
                    Node::ObjectField {
                        object: Box::new(Node::Var {
                            name: "this".into(),
                        }),
                        field: field.clone(),
                        returns: domain.ty(),
                    },
                )
            }
            J::Ident(_) | J::FieldAccess { .. }
                if self.entry_field(expression, scope).is_some() =>
            {
                let name = self.entry_field(expression, scope)?;
                (self.state[&name], Node::ReadState { path: vec![name] })
            }
            J::ArrayInitializer {
                element_type: JavaType::Primitive(kind),
                elements,
            } if matches!(kind.as_str(), "int" | "byte" | "short" | "char" | "long") => {
                let domain = self.local_domain(&JavaType::Array(Box::new(JavaType::Primitive(
                    kind.clone(),
                ))))?;
                self.allocates_array = true;
                let values = elements
                    .iter()
                    .map(|element| {
                        let (Integer, value) = self.expression(element, scope)? else {
                            return None;
                        };
                        Some(value)
                    })
                    .collect::<Option<Vec<_>>>()?;
                (domain, Node::NewIntegerArray { values })
            }
            J::ArrayAllocation {
                element_type: JavaType::Primitive(kind),
                length,
            } if matches!(kind.as_str(), "int" | "byte" | "short" | "char" | "long") => {
                let domain = self.local_domain(&JavaType::Array(Box::new(JavaType::Primitive(
                    kind.clone(),
                ))))?;
                self.allocates_array = true;
                let (Integer, length) = self.expression(length, scope)? else {
                    return None;
                };
                (
                    domain,
                    Node::ZeroIntegerArray {
                        length: Box::new(length),
                        negative_length: "java.lang.NegativeArraySizeException".into(),
                    },
                )
            }
            J::ArrayAccess { target, index } => {
                let (domain, array) = self.expression(target, scope)?;
                let (Integer, index) = self.expression(index, scope)? else {
                    return None;
                };
                if let Domain::Rows(layout) = domain {
                    return Some((
                        Domain::OrderedRow(layout),
                        Node::OrderedRowIndex {
                            rows: Box::new(array),
                            index: Box::new(index),
                        },
                    ));
                }
                if domain != Domain::Array {
                    return None;
                }
                (
                    Integer,
                    Node::ArrayRead {
                        array: Box::new(array),
                        index: Box::new(index),
                        out_of_bounds: "java.lang.ArrayIndexOutOfBoundsException".into(),
                    },
                )
            }
            J::FieldAccess { target, field }
                if field == "length"
                    && matches!(
                        target.as_ref(),
                        J::ArrayInitializer {
                            element_type: JavaType::Array(_),
                            ..
                        }
                    ) =>
            {
                let J::ArrayInitializer { elements, .. } = target.as_ref() else {
                    unreachable!();
                };
                let rows = elements
                    .iter()
                    .map(|row| {
                        let (Domain::Array, body) = self.expression(row, scope)? else {
                            return None;
                        };
                        if !matches!(
                            body,
                            Node::NewIntegerArray { .. } | Node::ZeroIntegerArray { .. }
                        ) {
                            return None;
                        }
                        Some(body)
                    })
                    .collect::<Option<Vec<_>>>()?;
                (Integer, Node::InlineMatrixLength { rows })
            }
            J::FieldAccess { target, field } => {
                let (shape, object) = self.expression(target, scope)?;
                if field == "length"
                    && matches!(
                        shape,
                        Domain::Array | Domain::NonIntArray(_) | Domain::RecordArray(_)
                    )
                {
                    return Some((
                        Integer,
                        Node::ArrayLength {
                            array: Box::new(object),
                        },
                    ));
                }
                if let Domain::GenericTextProduct(layout) = shape {
                    let declaration = self.program.classes().get(layout)?;
                    if !declaration.fields().iter().any(|f| f.name() == field) {
                        return None;
                    }
                    return Some((
                        Domain::NullableText,
                        Node::ObjectField {
                            object: Box::new(object),
                            field: field.clone(),
                            returns: Ty::Text,
                        },
                    ));
                }
                if let Domain::ProjectedRecord(layout) = shape {
                    let record = self.program.classes().get(layout)?;
                    let field_info = record
                        .fields()
                        .iter()
                        .find(|f| !f.is_static() && f.name() == field)?;
                    let domain = self.field_domain(record, field_info)?;
                    if !matches!(
                        domain,
                        Domain::Integer | Domain::Bool | Domain::Text | Domain::NullableText
                    ) {
                        return None;
                    }
                    return Some((
                        domain,
                        Node::Field {
                            value: Box::new(object),
                            name: field.clone(),
                        },
                    ));
                }
                let layout = match shape {
                    Domain::Object(layout) | Domain::OrderedRow(layout) => layout,
                    _ => return None,
                };
                let domain = self.field_domain(
                    self.program.classes().get(layout)?,
                    self.program.classes()[layout]
                        .fields()
                        .iter()
                        .find(|declared| declared.name() == field)?,
                )?;
                if matches!(shape, Domain::OrderedRow(_)) {
                    return Some((
                        domain,
                        Node::OrderedRowField {
                            row: Box::new(object),
                            field: field.clone(),
                            returns: domain.ty(),
                        },
                    ));
                }
                let domain =
                    if domain == Domain::Text && !self.program.classes()[layout].is_record() {
                        Domain::NullableText
                    } else {
                        domain
                    };
                (
                    domain,
                    Node::ObjectField {
                        object: Box::new(object),
                        field: field.clone(),
                        returns: domain.ty(),
                    },
                )
            }
            J::New {
                java_type: java_type @ JavaType::Generic(..),
                args,
            } => {
                let domain = self.local_domain(java_type)?;
                let proof =
                    crate::normalized::generic_product::instantiated(self.program, java_type)?;
                if proof.arity() != args.len() {
                    return None;
                }
                let arguments = args
                    .iter()
                    .map(|arg| self.destination_expression(arg, scope, Domain::NullableText))
                    .collect::<Option<Vec<_>>>()?;
                (
                    domain,
                    Node::ConstructRecord {
                        nominal: proof.name(),
                        arguments,
                        field_arguments: proof
                            .bindings()
                            .iter()
                            .map(|(field, index)| ((*field).to_owned(), *index))
                            .collect(),
                    },
                )
            }
            J::New { java_type, args } => {
                let Domain::Object(layout) = self.local_domain(java_type)? else {
                    return None;
                };
                return self.construct(layout, args, scope);
            }
            J::Lit(JavaLit::Null) => {
                self.explicit_null_reference = true;
                Self::constant(Domain::NullReference, b::lit_null())
            }
            J::Lit(JavaLit::Int(value)) => Self::constant(Integer, b::lit_int(i64::from(*value))),
            J::Lit(JavaLit::Decimal {
                digits,
                radix,
                power,
                ..
            }) => Self::constant(
                Domain::NativeDecimal,
                math::domains::decimal::from_radix_digits(digits, *radix, *power)?,
            ),
            J::Lit(JavaLit::Long(value)) => Self::constant(Integer, b::lit_int(*value)),
            J::Lit(JavaLit::Char(value)) => Self::constant(Integer, b::lit_int(i64::from(*value))),
            J::Lit(JavaLit::Bool(value)) => Self::constant(Bool, b::lit_bool(*value)),
            J::Lit(JavaLit::Str(value)) => Self::constant(Text, b::lit_str(value)),
            J::Lit(JavaLit::StrUnits(units)) => {
                Self::constant(Text, b::lit(math::Lit::from_text_units(units.to_vec())))
            }

            J::UnaryOp {
                op: U::Neg,
                operand,
            } => {
                let (domain, value) = self.expression(operand, scope)?;
                let value = Box::new(value);
                match domain {
                    Integer => (Integer, Node::Neg { value }),
                    Domain::NativeDecimal => (domain, Node::ExactDecimalNegation { value }),
                    _ => return None,
                }
            }
            J::UnaryOp {
                op: U::Not,
                operand,
            } => {
                let (Bool, value) = self.expression(operand, scope)? else {
                    return None;
                };
                (
                    Bool,
                    Node::Not {
                        value: Box::new(value),
                    },
                )
            }
            J::InstanceOf {
                value,
                target,
                binding: None,
            } => {
                let (domain, value) = self.expression(value, scope)?;
                let value = Box::new(value);
                if crate::normalized::platform_string_type(self.program, target)
                    && matches!(
                        domain,
                        Domain::Text | Domain::WideValue | Domain::NullReference
                    )
                {
                    (Bool, Node::WideTextTest { value })
                } else if crate::normalized::root_object_type(self.program, target)
                    && matches!(
                        domain,
                        Domain::Text
                            | Domain::WideValue
                            | Domain::NullReference
                            | Domain::Object(_)
                    )
                {
                    (Bool, Node::ReferencePresent { value })
                } else if matches!(
                    domain,
                    Domain::Object(_) | Domain::NullReference | Domain::KnownWideReference
                ) {
                    let JavaType::Class(name) = target else {
                        return None;
                    };
                    self.program.find_class(name)?;
                    let accepted = self
                        .program
                        .classes()
                        .iter()
                        .filter(|owner| {
                            owner.full_name() == *name
                                || crate::normalized::implements_specialization(
                                    self.program,
                                    owner,
                                    target,
                                )
                        })
                        .map(|owner| owner.full_name())
                        .collect();
                    (Bool, Node::NominalTypeTest { value, accepted })
                } else {
                    return None;
                }
            }
            J::Cast {
                target_type: JavaType::Primitive(target),
                operand,
            } if target == "long" => {
                let (Integer, operand) = self.expression(operand, scope)? else {
                    return None;
                };
                (Integer, operand)
            }
            J::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let (Bool, cond) = self.expression(cond, scope)? else {
                    return None;
                };
                let (yes_type, yes) = self.expression(then_expr, scope)?;
                let (no_type, no) = self.expression(else_expr, scope)?;
                let domain = if yes_type == no_type {
                    yes_type
                } else if yes_type == Domain::NullReference && matches!(no_type, Domain::Object(_))
                {
                    no_type
                } else if no_type == Domain::NullReference && matches!(yes_type, Domain::Object(_))
                {
                    yes_type
                } else if matches!(
                    (yes_type, no_type),
                    (Domain::Text, Domain::NullableText) | (Domain::NullableText, Domain::Text)
                ) {
                    Domain::NullableText
                } else {
                    Self::native_number_join(yes_type, no_type)?
                };
                (
                    domain,
                    Node::If {
                        cond: Box::new(cond),
                        then: Box::new(Self::assignment(self.program, (yes_type, yes), domain)?),
                        otherwise: Box::new(Self::assignment(self.program, (no_type, no), domain)?),
                    },
                )
            }
            J::BinOp { op, left, right } => {
                let (lhs, left) = self.expression(left, scope)?;
                let (rhs, right) = self.expression(right, scope)?;
                if let Some(domain) = Self::native_number_join(lhs, rhs) {
                    use ExactDecimalOperator as O;
                    let op = match op {
                        B::Add => O::Add,
                        B::Sub => O::Sub,
                        B::Mul => O::Mul,
                        B::Eq => O::Eq,
                        B::Ne => O::Ne,
                        B::Lt => O::Lt,
                        B::Le => O::Le,
                        B::Gt => O::Gt,
                        B::Ge => O::Ge,
                        _ => return None,
                    };
                    let left = Box::new(Self::assignment(self.program, (lhs, left), domain)?);
                    let right = Box::new(Self::assignment(self.program, (rhs, right), domain)?);
                    return Some((
                        if op.result() == Ty::Bool {
                            Bool
                        } else {
                            domain
                        },
                        Node::ExactDecimalBinary {
                            operator: op,
                            left,
                            right,
                        },
                    ));
                }
                let (left, right) = (Box::new(left), Box::new(right));
                match (*op, lhs, rhs) {
                    (B::Add, Text, Domain::NullReference) => (
                        Text,
                        Node::TextConcat {
                            left,
                            right: Box::new(Self::constant(Text, b::lit_str("null")).1),
                        },
                    ),
                    (B::Add, Domain::NullReference, Text) => (
                        Text,
                        Node::TextConcat {
                            left: Box::new(Self::constant(Text, b::lit_str("null")).1),
                            right,
                        },
                    ),
                    (B::Add, Text | Domain::NullableText, Text | Domain::NullableText)
                        if lhs == Domain::NullableText || rhs == Domain::NullableText =>
                    {
                        (Text, Node::TextConcatDisplayingNull { left, right })
                    }
                    (B::Add, Text, Text) => (Text, Node::TextConcat { left, right }),
                    (B::Add, Integer, Integer) => (Integer, Node::Add { left, right }),
                    (B::Sub, Integer, Integer) => (Integer, Node::Sub { left, right }),
                    (B::Mul, Integer, Integer) => (Integer, Node::Mul { left, right }),
                    (B::Div | B::Mod, Integer, Integer) => (
                        Integer,
                        Node::IntegerQuotient {
                            left,
                            right,
                            remainder: *op == B::Mod,
                            zero_exception: "java.lang.ArithmeticException".into(),
                        },
                    ),
                    (B::Gt, Integer, Integer) => (Bool, Node::Gt { left, right }),
                    (B::Lt, Integer, Integer) => (Bool, Node::Lt { left, right }),
                    (B::Ge, Integer, Integer) => (Bool, Node::Ge { left, right }),
                    (B::Le, Integer, Integer) => (Bool, Node::Le { left, right }),
                    (B::Eq | B::Ne, Domain::ProjectedRecord(_), _)
                    | (B::Eq | B::Ne, _, Domain::ProjectedRecord(_)) => {
                        return self.refuse(
                            "NORM-PROJECT",
                            "member choice record has content but no Java reference identity",
                        );
                    }
                    (B::Eq | B::Ne, Domain::Array, Domain::NullReference) => (
                        Bool,
                        Node::ArrayNullTest {
                            array: left,
                            present: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Domain::NullReference, Domain::Array) => (
                        Bool,
                        Node::ArrayNullTest {
                            array: right,
                            present: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Domain::Array, Domain::Array) => {
                        let test = Node::ArrayEqual { left, right };
                        (
                            Bool,
                            if *op == B::Eq {
                                test
                            } else {
                                Node::Not {
                                    value: Box::new(test),
                                }
                            },
                        )
                    }
                    (B::Eq | B::Ne, Domain::OrderedRow(_), Domain::NullReference) => (
                        Bool,
                        Node::OrderedRowPresent {
                            row: left,
                            present: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Domain::NullReference, Domain::OrderedRow(_)) => (
                        Bool,
                        Node::OrderedRowPresent {
                            row: right,
                            present: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Text | Domain::NullableText, Domain::NullReference) => (
                        Bool,
                        Node::TextNullTest {
                            value: left,
                            different: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Domain::NullReference, Text | Domain::NullableText) => (
                        Bool,
                        Node::TextNullTest {
                            value: right,
                            different: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, a, z)
                        if (matches!(a, Domain::WideValue | Domain::KnownWideReference)
                            || matches!(z, Domain::WideValue | Domain::KnownWideReference))
                            && matches!(
                                a,
                                Domain::WideValue
                                    | Domain::KnownWideReference
                                    | Domain::Object(_)
                                    | Domain::NullReference
                            )
                            && matches!(
                                z,
                                Domain::WideValue
                                    | Domain::KnownWideReference
                                    | Domain::Object(_)
                                    | Domain::NullReference
                            ) =>
                    {
                        (
                            Bool,
                            Node::LocalReferenceEqual {
                                left,
                                right,
                                different: *op == B::Ne,
                            },
                        )
                    }
                    (B::Eq | B::Ne, a, z)
                        if matches!(
                            a,
                            Domain::Object(_) | Domain::Interface(_) | Domain::NullReference
                        ) && matches!(
                            z,
                            Domain::Object(_) | Domain::Interface(_) | Domain::NullReference
                        ) && (a == z
                            || a == Domain::NullReference
                            || z == Domain::NullReference) =>
                    {
                        (
                            Bool,
                            Node::LocalReferenceEqual {
                                left,
                                right,
                                different: *op == B::Ne,
                            },
                        )
                    }
                    (B::Eq, a, z) if a == z && matches!(a, Integer | Bool) => {
                        (Bool, Node::Eq { left, right })
                    }
                    (B::Ne, a, z) if a == z && matches!(a, Integer | Bool) => (
                        Bool,
                        Node::Not {
                            value: Box::new(Node::Eq { left, right }),
                        },
                    ),
                    (B::And, Bool, Bool) => (
                        Bool,
                        Node::If {
                            cond: left,
                            then: right,
                            otherwise: Box::new(Self::constant(Bool, b::lit_bool(false)).1),
                        },
                    ),
                    (B::Or, Bool, Bool) => (
                        Bool,
                        Node::If {
                            cond: left,
                            then: Box::new(Self::constant(Bool, b::lit_bool(true)).1),
                            otherwise: right,
                        },
                    ),
                    _ => return None,
                }
            }
            J::MethodCall {
                target: Some(target),
                method,
                args,
            } if matches!(target.as_ref(), J::Ident(name) if name == "N" && !scope.contains_key(name))
                && crate::normalized_text::clock_intrinsic(
                    self.program,
                    self.owner,
                    &format!("N.{method}"),
                    args.len(),
                ) =>
            {
                (Integer, Node::ReadClock)
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name) if name == "N" && !scope.contains_key(name))
                && crate::normalized_decimal::decimal_intrinsic(
                    self.program,
                    self.owner,
                    &format!("N.{method}"),
                )
                .is_some() =>
            {
                use crate::normalized_decimal::{decimal_intrinsic, round_mode, DecimalIntrinsic};
                match (
                    decimal_intrinsic(self.program, self.owner, &format!("N.{method}"))?,
                    args.as_slice(),
                ) {
                    (DecimalIntrinsic::Multiply, [left, right]) => {
                        let (Domain::Decimal, left) = self.expression(left, scope)? else {
                            return None;
                        };
                        let (Domain::Decimal, right) = self.expression(right, scope)? else {
                            return None;
                        };
                        (
                            Domain::Decimal,
                            Node::DecimalProduct {
                                left: Box::new(left),
                                right: Box::new(right),
                            },
                        )
                    }
                    (DecimalIntrinsic::Round, [value, scale, mode]) => {
                        let mode = round_mode(mode)?;
                        let (Domain::Decimal, value) = self.expression(value, scope)? else {
                            return None;
                        };
                        let (Integer, scale) = self.expression(scale, scope)? else {
                            return None;
                        };
                        (
                            Domain::Decimal,
                            Node::DecimalRound {
                                value: Box::new(value),
                                scale: Box::new(scale),
                                mode,
                            },
                        )
                    }
                    _ => return None,
                }
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name) if name == "N" && !scope.contains_key(name))
                && crate::normalized_text::source_intrinsic(
                    self.program,
                    self.owner,
                    &format!("N.{method}"),
                    args.len(),
                )
                .is_some() =>
            {
                use crate::normalized_text::SourceIntrinsic;
                let (domain, value) = self.expression(args.first()?, scope)?;
                if !matches!(domain, Text | Domain::NullableText | Domain::NullReference) {
                    return None;
                }
                match crate::normalized_text::source_intrinsic(
                    self.program,
                    self.owner,
                    &format!("N.{method}"),
                    args.len(),
                )? {
                    SourceIntrinsic::Trim => (
                        if domain == Text {
                            Text
                        } else {
                            Domain::NullableText
                        },
                        Node::TrimText {
                            value: Box::new(value),
                        },
                    ),
                    SourceIntrinsic::DefaultIfBlank => {
                        let (Text, fallback) = self.expression(args.get(1)?, scope)? else {
                            return None;
                        };
                        (
                            Text,
                            Node::DefaultTextIfBlank {
                                value: Box::new(value),
                                fallback: Box::new(fallback),
                            },
                        )
                    }
                }
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if !self.instance
                && matches!(receiver.as_ref(),J::Ident(name)
                    if !scope.contains_key(name) && self.owner.fields().iter().any(|f|f.is_static() && f.name()==name)) =>
            {
                let J::Ident(field) = receiver.as_ref() else {
                    unreachable!()
                };
                return self.static_receiver_call(self.owner, field, method, args, scope);
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if !self.instance
                && matches!(receiver.as_ref(),J::FieldAccess {target,field}
                    if matches!(target.as_ref(),J::Ident(holder) if !scope.contains_key(holder)
                        && self.program.find_class(holder).is_some_and(|c|c.fields().iter().any(|f|f.is_static()&&f.name()==field)))) =>
            {
                let J::FieldAccess { target, field } = receiver.as_ref() else {
                    unreachable!()
                };
                let J::Ident(holder) = target.as_ref() else {
                    unreachable!()
                };
                return self.static_receiver_call(
                    self.program.find_class(holder)?,
                    field,
                    method,
                    args,
                    scope,
                );
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if self.bound_assembly(receiver, scope).is_some() => {
                let (domain, value) = self.expression(receiver, scope)?;
                return match domain {
                    Domain::Object(layout) => self.local_call(layout, value, method, args, scope),
                    Domain::Interface(layout) => {
                        self.virtual_call(Domain::Interface(layout), value, method, args, scope)
                    }
                    _ => None,
                };
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if method == "equals" && args.len() == 1 => {
                let (Text, left) = self.expression(receiver, scope)? else {
                    return None;
                };
                let (Text, right) = self.expression(&args[0], scope)? else {
                    return None;
                };
                (
                    Bool,
                    Node::TextEqual {
                        left: Box::new(left),
                        right: Box::new(right),
                    },
                )
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if self.instance
                && !matches!(receiver.as_ref(), J::Ident(name) if scope.contains_key(name))
                && crate::normalized::source_ports::receiver(receiver).is_some_and(|field| {
                    self.owner.fields().iter().any(|declared| {
                        declared.name() == field
                            && crate::normalized::source_ports::marked(self.owner, declared)
                    })
                }) =>
            {
                let field = crate::normalized::source_ports::receiver(receiver)?;
                let contract = format!("{}.{field}.{method}", self.owner.full_name());
                let declared = self.evidence.ports.get(&contract)?;
                let returns = Domain::declared(&declared.returns, self.program).or_else(|| {
                    self.declared_row_owner(&declared.returns)
                        .map(Domain::ProjectedRecord)
                })?;
                if !matches!(
                    returns,
                    Domain::Unit | Integer | Bool | Text | Domain::ProjectedRecord(_)
                ) || declared.params.len() != args.len()
                {
                    return None;
                }
                let mut record_arguments = BTreeMap::new();
                let args = args
                    .iter()
                    .zip(&declared.params)
                    .enumerate()
                    .map(|(index, (arg, (ty, _)))| {
                        let domain = self.local_domain(ty)?;
                        if let Domain::Object(layout) = domain {
                            let class = self.program.classes().get(layout)?;
                            if !class.is_record() {
                                return None;
                            }
                            record_arguments.insert(index, class.full_name());
                        } else if !matches!(domain, Integer | Bool | Text) {
                            return None;
                        }
                        self.destination_expression(arg, scope, domain)
                    })
                    .collect::<Option<Vec<_>>>()?;
                let endpoint = format!("{}.{field}.{method}", self.public_receiver.as_ref()?);
                if self
                    .used_ports
                    .get(&contract)
                    .is_some_and(|(_, prior)| prior != &endpoint)
                {
                    return None;
                }
                self.used_ports
                    .insert(contract.clone(), (returns, endpoint.clone()));
                (
                    returns,
                    Node::ExternalCall {
                        contract,
                        endpoint,
                        args,
                        record_arguments,
                    },
                )
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name)
                    if !scope.contains_key(name) && name != "this"
                        && !self.owner.fields().iter().any(|field| field.name()==name)
                        && self.program.find_class(name).is_some()) =>
            {
                let J::Ident(name) = receiver.as_ref() else {
                    return None;
                };
                let owner = self.program.find_class(name)?;
                return self.static_call(owner, method, args, scope);
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name) if matches!(scope.get(name), Some(Domain::OpenInterface(_)))) =>
            {
                let (Domain::OpenInterface(layout), acquired) = self.expression(receiver, scope)?
                else {
                    return None;
                };
                let interface = self.program.classes().get(layout)?;
                let (_, _, declaration) = crate::normalized::interface_member(
                    self.program,
                    interface,
                    method,
                    args.len(),
                )?;
                let returns = self.local_domain(declaration.return_type())?;
                let operands = std::iter::once(Some(acquired))
                    .chain(args.iter().zip(declaration.params()).map(|(arg, (ty, _))| {
                        self.destination_expression(arg, scope, self.local_domain(ty)?)
                    }))
                    .collect::<Option<Vec<_>>>()?;
                (
                    returns,
                    Node::UnavailableCall {
                        location: self.entry_locator.into(),
                        target: format!("{}.{}", interface.full_name(), method),
                        returns: returns.ty(),
                        operands,
                    },
                )
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(),J::Ident(name) if matches!(scope.get(name),Some(Domain::Interface(_) | Domain::SpecializedInterface(_,_)))) =>
            {
                let (domain, receiver) = self.expression(receiver, scope)?;
                return self.virtual_call(domain, receiver, method, args, scope);
            }
            J::MethodCall {
                target: Some(qualifier),
                method,
                args,
            } if self.local_receiver.is_some()
                && crate::normalized::interface_super_qualifier(qualifier).is_some() =>
            {
                let (target, signature) = crate::normalized::interface_super_method(
                    self.program,
                    self.owner,
                    crate::normalized::interface_super_qualifier(qualifier)?,
                    method,
                    args.len(),
                )?;
                let values = args
                    .iter()
                    .zip(signature.params())
                    .map(|(arg, (ty, _))| {
                        self.destination_expression(arg, scope, self.local_domain(ty)?)
                    })
                    .collect::<Option<Vec<_>>>()?;
                let (function, returns) =
                    self.compile_for_receiver(self.local_receiver?, &target)?;
                let args = std::iter::once(Node::Var {
                    name: "this".into(),
                })
                .chain(values)
                .collect();
                (returns, Node::InvokeObject { function, args })
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if args.is_empty()
                && matches!(receiver.as_ref(),J::Ident(name)
                    if matches!(scope.get(name),Some(Domain::Object(layout)|Domain::ProjectedRecord(layout))
                        if self.program.classes()[*layout].is_record()
                        && self.program.classes()[*layout].fields().iter().any(|f|f.name()==method)
                        && !self.program.classes()[*layout].methods().iter().any(|m|m.name()==method && m.arity()==0))) =>
            {
                let (kind, value) = self.expression(receiver, scope)?;
                let (layout, projected) = match kind {
                    Domain::Object(i) => (i, false),
                    Domain::ProjectedRecord(i) => (i, true),
                    _ => return None,
                };
                let declaration = self.program.classes().get(layout)?;
                let component = declaration.fields().iter().find(|f| f.name() == method)?;
                let domain = self.field_domain(declaration, component)?;
                let value = Box::new(value);
                if projected {
                    (
                        domain,
                        Node::Field {
                            value,
                            name: method.clone(),
                        },
                    )
                } else {
                    (
                        domain,
                        Node::ObjectField {
                            object: value,
                            field: method.clone(),
                            returns: domain.ty(),
                        },
                    )
                }
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if args.is_empty()
                && matches!(receiver.as_ref(),J::Ident(name) if matches!(scope.get(name),Some(Domain::ProjectedRecord(_)))) =>
            {
                let (Domain::ProjectedRecord(layout), value) = self.expression(receiver, scope)?
                else {
                    return None;
                };
                let owner = self.program.classes().get(layout)?;
                let (_, declaration) = crate::normalized::named_method_for_arity(owner, method, 0)?;
                let [S::Return(Some(result))] = declaration.body()? else {
                    return None;
                };
                let field = match result {
                    J::Ident(name) => name,
                    J::FieldAccess { target, field } if matches!(target.as_ref(),J::Ident(name) if name=="this") => {
                        field
                    }
                    _ => return None,
                };
                let domain = self.layout_field(layout, field)?;
                (
                    domain,
                    Node::Field {
                        value: Box::new(value),
                        name: field.clone(),
                    },
                )
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(),J::Ident(name) if matches!(scope.get(name),Some(Domain::Object(_))))
                || matches!(receiver.as_ref(), J::New { .. }) =>
            {
                let (Domain::Object(layout), receiver) = self.expression(receiver, scope)? else {
                    return None;
                };
                return self.local_call(layout, receiver, method, args, scope);
            }
            J::MethodCall {
                target,
                method,
                args,
            } if self.owner.is_interface()
                && self.local_receiver.is_some()
                && (target.is_none()
                    || matches!(target.as_deref(),Some(J::Ident(name)) if name=="this")) =>
            {
                let (_, _, signature) = crate::normalized::interface_member(
                    self.program,
                    self.owner,
                    method,
                    args.len(),
                )?;
                let shape = self.local_receiver?;
                let actual = self.program.classes().get(shape)?;
                let target =
                    crate::normalized::selected_interface_method(self.program, actual, signature)?;
                let values = args
                    .iter()
                    .zip(signature.params())
                    .map(|(arg, (ty, _))| {
                        self.destination_expression(arg, scope, self.local_domain(ty)?)
                    })
                    .collect::<Option<Vec<_>>>()?;
                let (function, returns) = self.compile_for_receiver(shape, &target)?;
                let args = std::iter::once(Node::Var {
                    name: "this".into(),
                })
                .chain(values)
                .collect();
                (returns, Node::InvokeObject { function, args })
            }
            J::MethodCall {
                target: None,
                method,
                args,
            } if self.local_receiver.is_some() => {
                return self.local_call(
                    self.local_receiver?,
                    Node::Var {
                        name: "this".into(),
                    },
                    method,
                    args,
                    scope,
                );
            }
            J::MethodCall {
                target,
                method,
                args,
            } if target.is_none()
                || (self.instance
                    && matches!(target.as_deref(), Some(J::Ident(name)) if name == "this")) =>
            {
                let owner = self.owner;
                let mut candidates = owner.methods().iter().enumerate().filter(|(_, candidate)| {
                    candidate.name() == method && candidate.params().len() == args.len()
                });
                let (index, chosen) = candidates.next()?;
                if candidates.next().is_some() {
                    return None;
                }
                let args = args
                    .iter()
                    .zip(chosen.params())
                    .map(|(arg, (ty, name))| {
                        self.destination_expression(
                            arg,
                            scope,
                            self.formal_domain(owner, chosen, ty, name)?,
                        )
                    })
                    .collect::<Option<Vec<_>>>()?;
                let key = crate::normalized::method_key(owner, index, chosen);
                if chosen.is_native() && chosen.is_static() {
                    let returns = self.local_domain(chosen.return_type())?;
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
                let returns = self.function(chosen, &key)?;
                (
                    returns,
                    Node::Invoke {
                        function: key,
                        args,
                    },
                )
            }
            _ => return None,
        })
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
