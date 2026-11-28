//! Language-neutral instruction and boundary data shared by compilers and the engine.
use crate::executable::{RegionExit, ValueType as Ty};
use math::{builder as b, Expr};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
type Result<T> = std::result::Result<T, String>;
fn need(ok: bool, detail: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(detail.into())
    }
}
fn parse_ir_type(text: &str) -> Result<Ty> {
    Ty::parse_wire(text).map_err(String::from)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Function {
    pub params: Vec<Parameter>,
    pub returns: String,
    pub origin: Origin,
    pub body: Node,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter<T = String> {
    pub name: String,
    #[serde(rename = "type")]
    pub typ: T,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub path: String,
    pub excerpt: String,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OrderedMapEntry {
    pub key: WireText,
    pub source: OrderedMapSource,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum OrderedMapSource {
    Literal { text: WireText },
    Parameter { name: String },
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum WireText {
    Plain(String),
    Units(Vec<u16>),
}

impl WireText {
    pub fn to_expression(&self) -> Expr {
        match self {
            Self::Plain(text) => b::lit_str(text),
            Self::Units(units) => b::lit(math::Lit::from_text_units(units.clone())),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireConstant {
    #[serde(rename = "type")]
    typ: String,
    value: serde_json::Value,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(try_from = "WireConstant")]
pub struct AdmittedConstant {
    pub ty: Ty,
    pub value: Expr,
}

impl TryFrom<WireConstant> for AdmittedConstant {
    type Error = String;

    fn try_from(raw: WireConstant) -> Result<Self> {
        let ty = parse_ir_type(&raw.typ)?;
        let value = match (&ty, raw.value) {
            (Ty::Unit, serde_json::Value::Null) => b::lit_null(),
            (Ty::Bool, serde_json::Value::Bool(value)) => b::lit_bool(value),
            (Ty::Integer, serde_json::Value::Number(value)) => {
                b::lit_int(value.as_i64().ok_or("integer range")?)
            }
            (Ty::Integer, serde_json::Value::String(value)) => {
                // The source adapter uses a canonical decimal string so the
                // JSON transport cannot round an admitted integer.
                let digits = value.strip_prefix('-').unwrap_or(&value);
                need(
                    !digits.is_empty()
                        && digits.bytes().all(|byte| byte.is_ascii_digit())
                        && (!digits.starts_with('0') || value == "0"),
                    "invalid exact integer constant",
                )?;
                b::lit_integer(
                    value
                        .parse::<math::Integer>()
                        .map_err(|_| "invalid exact integer constant")?,
                )
            }
            (Ty::Text, serde_json::Value::Null) if raw.typ == "text?" => b::lit_null(),
            (Ty::Text, value) => serde_json::from_value::<WireText>(value)
                .map_err(|_| "invalid text constant")?
                .to_expression(),
            _ => return Err("invalid constant".into()),
        };
        Ok(Self { ty, value })
    }
}

fn read_action_return<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> std::result::Result<Ty, D::Error> {
    parse_ir_type(&String::deserialize(reader)?).map_err(serde::de::Error::custom)
}

fn read_rounding<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> std::result::Result<math::domains::decimal::Mode, D::Error> {
    use math::domains::decimal::Mode;
    match String::deserialize(reader)?.as_str() {
        "half_up" => Ok(Mode::HalfUp),
        "half_even" => Ok(Mode::HalfEven),
        _ => Err(serde::de::Error::custom("unbound decimal rounding mode")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum ExactDecimalOperator {
    Add,
    Sub,
    Mul,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl ExactDecimalOperator {
    pub fn result(self) -> Ty {
        match self {
            Self::Add | Self::Sub | Self::Mul => Ty::Decimal,
            _ => Ty::Bool,
        }
    }
    pub fn math(self) -> math::domains::decimal::Operator {
        use math::domains::decimal::Operator as O;
        match self {
            Self::Add => O::Add,
            Self::Sub => O::Sub,
            Self::Mul => O::Mul,
            Self::Eq => O::Eq,
            Self::Ne => O::Ne,
            Self::Lt => O::Lt,
            Self::Le => O::Le,
            Self::Gt => O::Gt,
            Self::Ge => O::Ge,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Node {
    AsWideValue {
        value: Box<Node>,
    },
    WideTextTest {
        value: Box<Node>,
    },
    WideTextLiteralEqual {
        value: Box<Node>,
        literal: Box<Node>,
    },
    WideTextProjection {
        value: Box<Node>,
    },
    NominalTypeTest {
        value: Box<Node>,
        accepted: BTreeSet<String>,
    },
    ReferencePresent {
        value: Box<Node>,
    },
    #[serde(rename = "source.throw_unknown_input")]
    ThrowUnknownInput {
        name: String,
    },
    #[serde(rename = "source.unavailable_call")]
    UnavailableCall {
        location: String,
        target: String,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
        operands: Vec<Node>,
    },
    #[serde(rename = "source.clock")]
    ReadClock,
    #[serde(rename = "source.state_value")]
    ReadState {
        path: Vec<String>,
    },
    #[serde(rename = "value.observe_tuple")]
    ObserveTuple(Observation),
    #[serde(rename = "value.text_equal")]
    TextEqual {
        left: Box<Node>,
        right: Box<Node>,
    },
    #[serde(rename = "value.text_concat")]
    TextConcat {
        left: Box<Node>,
        right: Box<Node>,
    },
    AssertPresentText {
        value: Box<Node>,
    },
    TextConcatDisplayingNull {
        left: Box<Node>,
        right: Box<Node>,
    },
    TextNullTest {
        value: Box<Node>,
        different: bool,
    },
    #[serde(rename = "value.text_trim")]
    TrimText {
        value: Box<Node>,
    },
    #[serde(rename = "value.text_default_if_blank")]
    DefaultTextIfBlank {
        value: Box<Node>,
        fallback: Box<Node>,
    },
    #[serde(rename = "value.number_vector")]
    NumberVector {
        items: Vec<Node>,
    },
    #[serde(rename = "value.ordered_text_map")]
    OrderedTextMap {
        entries: Vec<OrderedMapEntry>,
    },
    #[serde(rename = "value.field")]
    Field {
        value: Box<Node>,
        name: String,
    },
    /// Completes when the selected async entry settles. Nested regular
    /// functions and detached tasks retain their own completion boundaries.
    Settled {
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
        steps: SettledSteps,
    },
    Action {
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
        #[serde(deserialize_with = "read_sync_steps")]
        steps: Vec<Action>,
    },
    Add {
        left: Box<Node>,
        right: Box<Node>,
    },
    Sub {
        left: Box<Node>,
        right: Box<Node>,
    },
    Mul {
        left: Box<Node>,
        right: Box<Node>,
    },
    WidenInteger {
        value: Box<Node>,
    },
    ExactDecimalNegation {
        value: Box<Node>,
    },
    ExactDecimalBinary {
        operator: ExactDecimalOperator,
        left: Box<Node>,
        right: Box<Node>,
    },
    DecimalProduct {
        left: Box<Node>,
        right: Box<Node>,
    },
    DecimalRound {
        value: Box<Node>,
        scale: Box<Node>,
        #[serde(deserialize_with = "read_rounding")]
        mode: math::domains::decimal::Mode,
    },
    AffineRecurrence {
        value: Box<Node>,
        boundary: i128,
        base: i128,
        slope: i128,
    },
    RectangularCount {
        initial: Box<Node>,
        increment: i64,
        bounds: Vec<(Node, bool)>,
    },
    IntegerQuotient {
        left: Box<Node>,
        right: Box<Node>,
        remainder: bool,
        zero_exception: String,
    },
    Var {
        name: String,
    },
    Const(AdmittedConstant),
    If {
        cond: Box<Node>,
        then: Box<Node>,
        #[serde(rename = "else")]
        otherwise: Box<Node>,
    },
    InvokeVirtual {
        targets: BTreeMap<String, String>,
        receiver: Box<Node>,
        args: Vec<Node>,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
    },
    InvokeObject {
        function: String,
        args: Vec<Node>,
    },
    Invoke {
        function: String,
        args: Vec<Node>,
    },
    ExternalCall {
        contract: String,
        endpoint: String,
        args: Vec<Node>,
        #[serde(default)]
        record_arguments: BTreeMap<usize, String>,
    },
    NewIntegerArray {
        values: Vec<Node>,
    },
    ZeroIntegerArray {
        length: Box<Node>,
        negative_length: String,
    },
    SumAcquiredIntegerArray {
        array: Box<Node>,
        initial: Box<Node>,
        offset: i64,
    },
    InlineMatrixLength {
        rows: Vec<Node>,
    },
    ArrayLength {
        array: Box<Node>,
    },
    ArrayRead {
        array: Box<Node>,
        index: Box<Node>,
        out_of_bounds: String,
    },
    ArrayNullTest {
        array: Box<Node>,
        present: bool,
    },
    ArrayEqual {
        left: Box<Node>,
        right: Box<Node>,
    },
    EntryReceiverReference {
        nominal: String,
    },
    AssemblyReference {
        identity: String,
        nominal: String,
    },
    ConstructRecord {
        nominal: String,
        fields: Vec<(String, Node)>,
    },
    NewObject {
        nominal: String,
        fields: BTreeMap<String, AdmittedConstant>,
    },
    Construct {
        nominal: String,
        fields: BTreeMap<String, AdmittedConstant>,
        initializer: String,
        args: Vec<Node>,
    },
    OrderedRowIndex {
        rows: Box<Node>,
        index: Box<Node>,
    },
    OrderedRowPresent {
        row: Box<Node>,
        present: bool,
    },
    OrderedRowField {
        row: Box<Node>,
        field: String,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
    },
    ObjectField {
        object: Box<Node>,
        field: String,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
    },
    LocalReferenceEqual {
        left: Box<Node>,
        right: Box<Node>,
        #[serde(default)]
        different: bool,
    },
    UpdateIntegerLocal {
        name: String,
        delta: i64,
        yields_new: bool,
    },
    NewCell,
    ReadCell {
        cell: Box<Node>,
    },
    AllocateClosure {
        function: String,
        captures: Vec<Node>,
    },
    SameClosure {
        left: Box<Node>,
        right: Box<Node>,
    },
    InvokeClosure {
        callee: Box<Node>,
        missing: String,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
    },
    And {
        left: Box<Node>,
        right: Box<Node>,
    },
    Or {
        left: Box<Node>,
        right: Box<Node>,
    },
    Not {
        value: Box<Node>,
    },
    Neg {
        value: Box<Node>,
    },
    Eq {
        left: Box<Node>,
        right: Box<Node>,
    },
    Gt {
        left: Box<Node>,
        right: Box<Node>,
    },
    Ge {
        left: Box<Node>,
        right: Box<Node>,
    },
    Le {
        left: Box<Node>,
        right: Box<Node>,
    },
    Lt {
        left: Box<Node>,
        right: Box<Node>,
    },
}
/// Adapters may declare only the runtime contract actually executed.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PortHeapEffect {
    None,
}

#[derive(Debug)]
pub enum DeclaredPortType {
    Adapter(String),
    Source(Ty),
}

impl<'de> Deserialize<'de> for DeclaredPortType {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(decoder).map(Self::Adapter)
    }
}

impl DeclaredPortType {
    pub fn resolve(&self) -> Result<Ty> {
        match self {
            Self::Adapter(typ) => parse_ir_type(typ),
            Self::Source(typ) => {
                // Source records have one level of scalar fields. Retain the
                // field-name admission formerly enforced by the wire parser.
                if let Ty::Record(fields) = typ {
                    need(
                        fields.iter().all(|(name, field)| {
                            crate::executable::valid_record_field(name, field)
                        }),
                        "invalid/duplicate record field",
                    )?;
                }
                Ok(typ.clone())
            }
        }
    }
}

#[derive(Debug)]
struct ImmutablePortObservation;

impl<'de> Deserialize<'de> for ImmutablePortObservation {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> std::result::Result<Self, D::Error> {
        match String::deserialize(decoder)?.as_str() {
            "immutable_value" => Ok(Self),
            _ => Err(serde::de::Error::custom(
                "unsupported port observation contract",
            )),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    pub origin: Origin,
    pub endpoint: String,
    pub params: Vec<Parameter<DeclaredPortType>>,
    pub returns: DeclaredPortType,
    pub throws: Vec<String>,
    #[serde(rename = "heap_effect")]
    _heap_effect: PortHeapEffect,
    #[serde(rename = "argument_observation")]
    _argument_observation: ImmutablePortObservation,
    pub effect: String,
}

impl Port {
    pub fn parameter_type(&self, position: usize) -> Result<Ty> {
        self.params
            .get(position)
            .ok_or("missing port parameter")?
            .typ
            .resolve()
    }

    pub fn from_source(
        origin: Origin,
        endpoint: String,
        params: Vec<Parameter<Ty>>,
        returns: Ty,
        throws: Vec<String>,
    ) -> Self {
        Self {
            origin,
            endpoint,
            params: params
                .into_iter()
                .map(|param| Parameter {
                    name: param.name,
                    typ: DeclaredPortType::Source(param.typ),
                })
                .collect(),
            returns: DeclaredPortType::Source(returns),
            throws,
            _heap_effect: PortHeapEffect::None,
            _argument_observation: ImmutablePortObservation,
            effect: "sync".into(),
        }
    }
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    LocalIr {
        #[serde(rename = "source", deserialize_with = "read_relation_action")]
        query: Box<crate::local::relation::Query>,
    },
    #[serde(skip_deserializing)]
    ChooseIntegerMember {
        binding: String,
        members: String,
        empty: crate::local::MemberChoiceFallback,
    },
    #[serde(skip_deserializing)]
    ChooseRecordMember {
        binding: String,
        members: String,
        empty: String,
        nominal: String,
        layout: BTreeMap<String, Ty>,
    },
    #[serde(skip_deserializing)]
    WriteSql {
        statement: Box<crate::local::SqlWrite>,
    },
    #[serde(skip_deserializing)]
    CheckedRelation {
        query: Box<crate::local::relation::Query>,
        layout: Option<Box<crate::local::relation::RowLayout>>,
        source_layout: Option<Box<crate::local::relation::RowLayout>>,
    },
    #[serde(skip_deserializing)]
    ProjectEagerIntegerField {
        binding: String,
        source: String,
        link: String,
        leaf: String,
        optional: bool,
    },
    #[serde(skip_deserializing)]
    ProjectedUnionCount {
        binding: String,
        first: (String, String),
        remaining: Vec<(String, String)>,
    },
    #[serde(skip_deserializing)]
    LocalMapEmpty {
        binding: String,
    },
    #[serde(skip_deserializing)]
    LocalMapPut {
        binding: String,
        key: String,
        value: crate::local::MapText,
    },
    #[serde(skip_deserializing)]
    LocalMapGet {
        binding: String,
        source: String,
        key: String,
        fallback: crate::local::MapText,
    },
    LocalDecimal {
        #[serde(rename = "source", deserialize_with = "read_decimal_action")]
        operation: Box<crate::local::decimal::Assignment>,
    },
    LocalRange {
        #[serde(rename = "source", deserialize_with = "read_range_action")]
        range: Box<crate::local::relation::IntegerRange>,
        fresh: bool,
    },
    WriteState {
        target: Vec<String>,
        value: Node,
        condition: Option<Node>,
    },
    /// Access an immutable input bound for the selected invocation.
    StoreArray {
        array: Node,
        index: Node,
        value: Node,
        out_of_bounds: String,
    },
    StoreObjectField {
        object: Node,
        field: String,
        value: Node,
    },
    ReadInput {
        name: String,
        input: String,
    },
    CallSync {
        port: Option<String>,
        target: String,
        site: String,
        condition: Option<Node>,
    },
    Guarded {
        condition: Node,
        body: Vec<Action>,
    },
    Branch {
        condition: Node,
        yes: Vec<Action>,
        no: Vec<Action>,
    },
    #[serde(skip_deserializing)]
    PatternBranch {
        condition: Node,
        yes: Vec<Action>,
        no: Vec<Action>,
        export: Option<(String, bool)>,
    },
    Dispatch {
        selector: Node,
        groups: Vec<DispatchGroup>,
    },
    Scope {
        body: Vec<Action>,
    },
    #[serde(skip_deserializing)]
    SinglePassLoop {
        body: Vec<Action>,
    },
    #[serde(skip_deserializing)]
    LeaveRegion {
        target: RegionExit,
    },
    #[serde(skip_deserializing)]
    RequirePrivateAlias {
        references: Vec<Node>,
    },
    #[serde(skip_deserializing)]
    ClosedInductionLoop {
        max_iterations: usize,
        setup: Vec<Action>,
        condition: Node,
        update: Vec<Action>,
        body: Vec<Action>,
    },
    BoundedLoop {
        max_iterations: usize,
        setup: Vec<Action>,
        condition: Node,
        update: Vec<Action>,
        body: Vec<Action>,
    },
    InvokeDiscard {
        call: Node,
    },
    Discard {
        value: Node,
    },
    InvokeClosureDiscard {
        callee: Node,
        missing: String,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
    },
    StoreCell {
        cell: Node,
        value: Node,
    },
    StartDetached {
        port: String,
        site: String,
        args: Vec<Node>,
    },
    TaskInvoke {
        name: String,
        port: String,
        site: String,
        args: Vec<Node>,
    },
    TaskWait {
        name: String,
        task: Node,
    },
    Let {
        name: String,
        value: Node,
    },
    AssignLocal {
        name: String,
        value: Node,
    },
    Catch {
        classes: Vec<String>,
        body: Vec<Action>,
        handler: Vec<Action>,
    },
    Handle {
        body: Vec<Action>,
        handlers: Vec<HandlerArm>,
    },
    #[serde(skip_deserializing)]
    ResourceScope {
        setup: Vec<Action>,
        body: Vec<Action>,
        release: Node,
        ignored_primary: BTreeSet<String>,
    },
    Unwind {
        protected: Vec<Action>,
        cleanup: Vec<Action>,
    },
    Return {
        value: Node,
    },
    Throw {
        class: String,
        payload: Option<Node>,
    },
    ThrowValue {
        value: Node,
    },
    Rethrow,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HandlerArm {
    pub classes: Vec<String>,
    pub body: Vec<Action>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DispatchGroup {
    pub labels: Vec<i64>,
    #[serde(default)]
    pub text_labels: Vec<AdmittedConstant>,
    pub fallback: bool,
    pub falls_through: bool,
    pub body: Vec<Action>,
}

// The wire still carries the authored AIR string. Admit only relation
// actions at input; the executor receives an already parsed query.
fn read_local_action<'de, D, Value>(
    decoder: D,
    expected: &str,
    accept: impl FnOnce(crate::local::LocalIr) -> Option<Value>,
) -> std::result::Result<Value, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Source {
        Located { text: String, location: String },
        Bare(String),
    }
    let (source, location) = match Source::deserialize(decoder)? {
        Source::Located { text, location } => (text, format!(" at {location}")),
        Source::Bare(text) => (text, String::new()),
    };
    match crate::local::parse(&source) {
        Ok(local) => {
            accept(local).ok_or_else(|| serde::de::Error::custom(format!("{expected}{location}")))
        }
        Err(error) => Err(serde::de::Error::custom(format!(
            "{expected}{location}: {error}"
        ))),
    }
}

fn read_relation_action<'de, D>(
    decoder: D,
) -> std::result::Result<Box<crate::local::relation::Query>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use crate::local::LocalIr;
    read_local_action(
        decoder,
        "expected a typed relation @normalizer-ir query",
        |local| match local {
            LocalIr::Relation(query) => Some(Box::new(query)),
            _ => None,
        },
    )
}

fn read_range_action<'de, D>(
    decoder: D,
) -> std::result::Result<Box<crate::local::relation::IntegerRange>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use crate::local::LocalIr;
    read_local_action(
        decoder,
        "expected a typed integer range @normalizer-ir query",
        |local| match local {
            LocalIr::IntegerRange(range) => Some(Box::new(range)),
            _ => None,
        },
    )
}

fn read_decimal_action<'de, D>(
    decoder: D,
) -> std::result::Result<Box<crate::local::decimal::Assignment>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use crate::local::LocalIr;
    read_local_action(
        decoder,
        "expected typed decimal @normalizer-ir instruction",
        |local| match local {
            LocalIr::Decimal(operation) => Some(Box::new(operation)),
            _ => None,
        },
    )
}

pub fn expression_is_closed(node: &Node) -> bool {
    match node {
        Node::Const(_) | Node::Var { .. } | Node::ReadState { .. } => true,
        Node::Field { value, .. } | Node::Not { value } | Node::Neg { value } => {
            expression_is_closed(value)
        }
        Node::And { left, right }
        | Node::Or { left, right }
        | Node::Add { left, right }
        | Node::Sub { left, right }
        | Node::Mul { left, right }
        | Node::Gt { left, right }
        | Node::Lt { left, right }
        | Node::Eq { left, right }
        | Node::TextEqual { left, right }
        | Node::TextConcat { left, right } => {
            expression_is_closed(left) && expression_is_closed(right)
        }
        Node::If {
            cond,
            then,
            otherwise,
        } => [cond, then, otherwise]
            .into_iter()
            .all(|node| expression_is_closed(node)),
        _ => false,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettledSteps(Vec<Action>);

impl SettledSteps {
    pub fn as_slice(&self) -> &[Action] {
        &self.0
    }
}

impl<'de> Deserialize<'de> for SettledSteps {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> std::result::Result<Self, D::Error> {
        let steps = Vec::<Action>::deserialize(reader)?;
        validate_settled_scope(&steps).map_err(serde::de::Error::custom)?;
        Ok(Self(steps))
    }
}

/// Synchronous scopes may compute values, call checked functions, update the
/// symbolic store and finish abruptly. They never create host task handles.
pub fn read_sync_steps<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> std::result::Result<Vec<Action>, D::Error> {
    let steps = Vec::<Action>::deserialize(reader)?;
    validate_sync_scope(&steps).map_err(serde::de::Error::custom)?;
    Ok(steps)
}

fn validate_sync_scope(steps: &[Action]) -> Result<()> {
    for action in steps {
        match action {
            Action::ReadInput { .. }
            | Action::LocalIr { .. }
            | Action::LocalRange { .. }
            | Action::LocalDecimal { .. }
            | Action::CallSync { .. }
            | Action::InvokeDiscard {
                call: Node::Invoke { .. },
            }
            | Action::InvokeClosureDiscard { .. }
            | Action::StoreCell { .. }
            | Action::StoreObjectField { .. }
            | Action::StoreArray { .. }
            | Action::Discard {
                value:
                    Node::Invoke { .. }
                    | Node::InvokeObject { .. }
                    | Node::InvokeVirtual { .. }
                    | Node::ExternalCall { .. }
                    | Node::UpdateIntegerLocal { .. },
            }
            | Action::StartDetached { .. }
            | Action::Let { .. }
            | Action::AssignLocal { .. }
            | Action::Return { .. }
            | Action::WriteState { .. }
            | Action::ThrowValue {
                value: Node::Const(_),
            } => {}
            Action::Throw {
                payload: Some(Node::Const(_)),
                class,
            } if matches!(class.as_str(), "Error" | "TypeError") => {}
            Action::Guarded { body, .. } => validate_sync_scope(body)?,
            Action::Branch { yes, no, .. } => {
                validate_sync_scope(yes)?;
                validate_sync_scope(no)?;
            }
            Action::Dispatch { groups, .. } => {
                for group in groups {
                    validate_sync_scope(&group.body)?;
                }
            }
            Action::Scope { body } => validate_sync_scope(body)?,
            Action::BoundedLoop {
                setup,
                update,
                body,
                ..
            } => {
                validate_sync_scope(setup)?;
                validate_sync_scope(update)?;
                validate_sync_scope(body)?;
            }
            Action::Unwind { protected, cleanup } => {
                validate_sync_scope(protected)?;
                validate_sync_scope(cleanup)?;
            }
            Action::Handle { body, handlers } => {
                validate_sync_scope(body)?;
                for handler in handlers {
                    validate_sync_scope(&handler.body)?;
                }
            }
            Action::Rethrow => {}
            _ => return Err("synchronous scope contains a task or an unadmitted operation".into()),
        }
    }
    Ok(())
}

fn validate_settled_scope(mut steps: &[Action]) -> Result<()> {
    while let Some((action, tail)) = steps.split_first() {
        steps = tail;
        match action {
            Action::ReadInput { .. } | Action::Rethrow | Action::LocalIr { .. } => {}
            Action::CallSync { condition, .. }
                if condition.as_ref().is_none_or(expression_is_closed) => {}
            Action::WriteState {
                value, condition, ..
            } if expression_is_closed(value)
                && condition.as_ref().is_none_or(expression_is_closed) => {}
            Action::Let { value, .. } | Action::Return { value } if expression_is_closed(value) => {
            }
            Action::Guarded { condition, body } if expression_is_closed(condition) => {
                validate_settled_scope(body)?;
            }
            Action::InvokeDiscard {
                call: Node::Invoke { args, .. },
            } if args.iter().all(expression_is_closed) => {}
            Action::StartDetached { args, .. } if args.iter().all(expression_is_closed) => {}
            Action::Catch { body, handler, .. } => {
                validate_settled_scope(body)?;
                validate_settled_scope(handler)?;
            }
            Action::TaskInvoke { name, args, .. } if args.iter().all(expression_is_closed) => {
                let Some((
                    Action::TaskWait {
                        task: Node::Var { name: awaited },
                        ..
                    },
                    tail,
                )) = steps.split_first()
                else {
                    return Err("entry contains an outstanding task".into());
                };
                if name != awaited {
                    return Err("wait does not belong to the preceding invocation".into());
                }
                steps = tail;
            }
            _ => return Err("unclosed operation in settled entry".into()),
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum WirePlan {
    Literal {
        items: Vec<Slot>,
    },
    Branch {
        cond: Box<Node>,
        yes: Box<WirePlan>,
        no: Box<WirePlan>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Slot {
    Undefined,
    Text {
        value: String,
    },
    Record {
        fields: BTreeMap<String, ScalarField>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
enum ScalarField {
    Flag(bool),
    Text(String),
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Binding {
    IsUndefined {
        name: String,
        index: usize,
    },
    SlotTruth {
        name: String,
        index: usize,
    },
    OptionalFlag {
        name: String,
        index: usize,
        field: String,
    },
    RestLength {
        name: String,
        from: usize,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireObservation {
    tuple: WirePlan,
    observations: Vec<Binding>,
    body: Box<Node>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(try_from = "WireObservation")]
pub struct Observation {
    pub tuple: Plan,
    pub body: Box<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    Literal(Vec<(String, Ty, Expr)>),
    Branch {
        cond: Box<Node>,
        yes: Box<Plan>,
        no: Box<Plan>,
    },
}

fn admit_plan(plan: WirePlan, observations: &[Binding]) -> Result<Plan> {
    Ok(match plan {
        WirePlan::Branch { cond, yes, no } => {
            if !expression_is_closed(&cond) {
                return Err("tuple branch requires a pure condition".into());
            }
            Plan::Branch {
                cond,
                yes: Box::new(admit_plan(*yes, observations)?),
                no: Box::new(admit_plan(*no, observations)?),
            }
        }
        WirePlan::Literal { items } => {
            let fields = observations
                .iter()
                .map(|binding| {
                    let field = match binding {
                        Binding::IsUndefined { name, index } => {
                            let flag = matches!(items.get(*index), None | Some(Slot::Undefined));
                            (name, Ty::Bool, b::lit_bool(flag))
                        }
                        Binding::SlotTruth { name, index } => {
                            let flag = match items.get(*index) {
                                None | Some(Slot::Undefined) => false,
                                Some(Slot::Text { value }) => !value.is_empty(),
                                Some(Slot::Record { .. }) => true,
                            };
                            (name, Ty::Bool, b::lit_bool(flag))
                        }
                        Binding::OptionalFlag { name, index, field } => {
                            let flag = match items.get(*index) {
                                None | Some(Slot::Undefined) => false,
                                Some(Slot::Record { fields }) => match fields.get(field) {
                                    None => false,
                                    Some(ScalarField::Flag(value)) => *value,
                                    Some(ScalarField::Text(_)) => {
                                        return Err("optional tuple property is not Boolean".into())
                                    }
                                },
                                _ => {
                                    return Err("optional tuple receiver is not a record".to_owned())
                                }
                            };
                            (name, Ty::Bool, b::lit_bool(flag))
                        }
                        Binding::RestLength { name, from } => {
                            let count = i64::try_from(items.get(*from..).unwrap_or_default().len())
                                .map_err(|_| "tuple length range".to_owned())?;
                            (name, Ty::Integer, b::lit_int(count))
                        }
                    };
                    Ok((field.0.clone(), field.1, field.2))
                })
                .collect::<Result<_>>()?;
            Plan::Literal(fields)
        }
    })
}

impl TryFrom<WireObservation> for Observation {
    type Error = String;

    fn try_from(raw: WireObservation) -> Result<Self> {
        if !expression_is_closed(&raw.body) {
            return Err("tuple observation requires a pure scalar body".into());
        }
        Ok(Self {
            tuple: admit_plan(raw.tuple, &raw.observations)?,
            body: raw.body,
        })
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryContext {
    pub function: String,
    #[serde(default)]
    pub external_results: BTreeMap<String, String>,
    pub returns: String,
    pub parameters: BTreeMap<String, PublicParameter>,
    #[serde(default)]
    pub types: BTreeMap<String, Record>,
    #[serde(default)]
    pub environment: BTreeMap<String, State>,
    #[serde(default)]
    pub bindings: BTreeMap<String, StateBinding>,
    #[serde(default)]
    pub filter_state_to_observed: bool,
    #[serde(skip)]
    pub executable_layouts: BTreeMap<String, Vec<String>>,
    #[serde(skip)]
    pub open_references: BTreeSet<String>,
    #[serde(skip)]
    pub bound_port_locations: BTreeMap<String, String>,
}

#[derive(Clone)]
pub struct StateBinding {
    pub root: String,
    pub fields: Vec<String>,
}

impl<'de> Deserialize<'de> for StateBinding {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> std::result::Result<Self, D::Error> {
        let parts = Vec::<String>::deserialize(reader)?;
        let mut parts = parts.into_iter();
        let kind = parts.next();
        let root = parts.next();
        let fields: Vec<_> = parts.collect();
        match (kind.as_deref(), root) {
            (Some("E"), Some(root)) if !fields.is_empty() => Ok(Self { root, fields }),
            _ => Err(serde::de::Error::custom("invalid business source binding")),
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PublicParameter {
    pub position: usize,
    #[serde(rename = "type")]
    pub ty: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub kind: String,
    pub source: String,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub ty: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, Field>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub fields: BTreeMap<String, String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Field {
    Leaf(String),
    Record(BTreeMap<String, Field>),
}

impl EntryContext {
    pub fn from_scalar_signature(
        function: String,
        signature: crate::executable::Signature<String>,
    ) -> Self {
        Self {
            function,
            returns: signature.returns,
            parameters: signature
                .parameters
                .into_iter()
                .enumerate()
                .map(|(position, parameter)| {
                    (
                        parameter.name,
                        PublicParameter {
                            position,
                            ty: parameter.ty,
                        },
                    )
                })
                .collect(),
            external_results: BTreeMap::new(),
            types: BTreeMap::new(),
            environment: BTreeMap::new(),
            bindings: BTreeMap::new(),
            filter_state_to_observed: false,
            executable_layouts: BTreeMap::new(),
            open_references: BTreeSet::new(),
            bound_port_locations: BTreeMap::new(),
        }
    }

    pub fn declare_open_reference(&mut self, name: String) {
        self.open_references.insert(name);
    }

    pub fn declare_nominal_type(&mut self, nominal: String, fields: Vec<(String, String)>) {
        self.executable_layouts.insert(
            nominal.clone(),
            fields.iter().map(|(name, _)| name.clone()).collect(),
        );
        self.types.insert(
            nominal,
            Record {
                fields: fields.into_iter().collect(),
            },
        );
    }
    pub fn bind_external_location(&mut self, contract: String, location: String) {
        self.bound_port_locations.insert(contract, location);
    }
    pub fn declare_external_result(&mut self, contract: String, ty: String) {
        self.external_results.insert(contract, ty);
    }
    pub fn declare_state(&mut self, name: String, source: String, ty: String) {
        self.environment.insert(
            name,
            State {
                kind: "state".into(),
                source,
                ty: Some(ty),
                fields: BTreeMap::new(),
            },
        );
    }
}

/// Produced by a language adapter after source resolution and type admission.
/// Runtime artifacts and source ASTs cannot cross this boundary.
pub struct LoweredEntry {
    pub entry: String,
    pub functions: BTreeMap<String, Function>,
    pub context: EntryContext,
    pub heap_fields: BTreeMap<String, String>,
    pub exceptions: BTreeMap<String, String>,
    pub ports: BTreeMap<String, Port>,
}
