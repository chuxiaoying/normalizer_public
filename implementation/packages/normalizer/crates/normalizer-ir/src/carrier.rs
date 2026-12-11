//! Language-neutral instruction and boundary data shared by compilers and the engine.
use crate::executable::{RegionExit, ValueType as Ty};
use math::{builder as b, Expr};
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
type Result<T> = std::result::Result<T, String>;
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
    pub key: OrderedMapKey,
    pub source: OrderedMapSource,
    #[serde(default)]
    pub presence: Option<OrderedMapPresence>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum OrderedMapPresence {
    Always,
    WhenNonNull { name: String },
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum OrderedMapKey {
    Literal(WireText),
    Acquired(OrderedMapSource),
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExactDecimalToken {
    digits: String,
    power: i32,
    negative: bool,
}

impl TryFrom<WireConstant> for AdmittedConstant {
    type Error = String;

    fn try_from(raw: WireConstant) -> Result<Self> {
        let ty = parse_ir_type(&raw.typ)?;
        let value = match (&ty, raw.value) {
            (Ty::Unit | Ty::Ref | Ty::NullableDecimal, serde_json::Value::Null) => b::lit_null(),
            (Ty::Bool, serde_json::Value::Bool(value)) => b::lit_bool(value),
            (Ty::Integer, serde_json::Value::String(value)) => {
                // The source adapter uses a canonical decimal string so the
                // JSON transport cannot round an admitted integer.
                let digits = value.strip_prefix('-').unwrap_or(&value);
                {
                    normalizer_feedback::expect_condition(
                        (!digits.is_empty()),
                        true,
                        "unobserved condition R465",
                    );
                    normalizer_feedback::expect_condition(
                        (digits.bytes().all(|byte| byte.is_ascii_digit())),
                        true,
                        "unobserved condition R467",
                    );
                    {
                        let condition = !digits.starts_with('0');
                        if !condition {
                            normalizer_feedback::expect_condition(
                                (value == "0"),
                                true,
                                "unobserved condition R469",
                            );
                        }
                    }
                }
                b::lit_integer(value.parse::<math::Integer>().unwrap_or_else(|_| {
                    normalizer_feedback::unreachable!(
                        "validated decimal digits must parse as an exact integer"
                    )
                }))
            }
            (Ty::Decimal, value) => {
                let token: ExactDecimalToken = serde_json::from_value(value).expect_invariant(
                    "the TypeScript adapter emits a complete exact decimal token",
                );
                {
                    normalizer_feedback::expect_condition(
                        !token.digits.is_empty(),
                        true,
                        "unobserved condition R471",
                    );
                    normalizer_feedback::expect_condition(
                        token.digits.bytes().all(|digit| digit.is_ascii_digit()),
                        true,
                        "unobserved condition R472",
                    );
                    normalizer_feedback::expect_condition(
                        token.power.unsigned_abs() <= 1_000_000,
                        true,
                        "unobserved condition R473",
                    );
                };
                let number =
                    math::domains::decimal::from_radix_digits(&token.digits, 10, token.power)
                        .expect_invariant(
                            "validated decimal digits must parse as an exact coefficient",
                        );
                if token.negative {
                    math::domains::decimal::negate(number)
                } else {
                    number
                }
            }
            (Ty::Text, serde_json::Value::Null) => {
                // parse_ir_type produces Text only for the nullable wire token.
                if raw.typ != "text?" {
                    normalizer_feedback::unreachable!(
                        "parsed wire text must come from the nullable text token"
                    );
                }
                b::lit_null()
            }
            (Ty::Text, value) => serde_json::from_value::<WireText>(value)
                .unwrap_or_else(|_| {
                    normalizer_feedback::unreachable!("source adapters emit text or UTF-16 units")
                })
                .to_expression(),
            _ => normalizer_feedback::unreachable!(
                "source adapters pair constant types with their wire values"
            ),
        };
        Ok(Self { ty, value })
    }
}

fn read_action_return<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> std::result::Result<Ty, D::Error> {
    parse_ir_type(&String::deserialize(reader)?).map_err(serde::de::Error::custom)
}

fn read_round_mode<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> std::result::Result<math::domains::decimal::Mode, D::Error> {
    use math::domains::decimal::Mode;
    match String::deserialize(reader)?.as_str() {
        "HALF_UP" => Ok(Mode::HalfUp),
        "HALF_EVEN" => Ok(Mode::HalfEven),
        mode => Err(serde::de::Error::unknown_variant(
            mode,
            &["HALF_UP", "HALF_EVEN"],
        )),
    }
}

fn read_union_members<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> std::result::Result<Vec<Ty>, D::Error> {
    match read_action_return(reader)? {
        Ty::Union(members) => Ok(members),
        _ => normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFN carrier:209:14:211:11:L",
            None,
            None,
        ),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum DefinedScalar {
    #[serde(rename = "decimal")]
    Decimal,
    #[serde(rename = "bool")]
    Bool,
    #[serde(rename = "text?")]
    Text,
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

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum EagerBooleanOperator {
    And,
    Or,
    Xor,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BoxedScalar {
    Boolean,
    Integer,
}

impl BoxedScalar {
    pub fn result(self) -> Ty {
        match self {
            Self::Boolean => Ty::Bool,
            Self::Integer => Ty::Integer,
        }
    }
}

/// How a checked call observes an acquired object as a by-value request.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(from = "String")]
pub enum RecordSnapshot {
    Nominal(String),
    /// Each admitted runtime owner maps public request keys to its actual storage fields.
    Projected(BTreeMap<String, BTreeMap<String, String>>),
}

impl From<String> for RecordSnapshot {
    fn from(owner: String) -> Self {
        Self::Nominal(owner)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordWidth {
    Int32,
    Int64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RecurrenceBase {
    Literal(i128),
    /// Pure source block with the formal bound to its first-period argument.
    Computed(Box<Node>),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NarrowIntegerStorage {
    SignedByte,
    SignedShort,
    UnsignedChar,
    SignedInt,
}

impl NarrowIntegerStorage {
    pub fn bounds(self) -> (i64, i64) {
        match self {
            Self::SignedByte => (i64::from(i8::MIN), i64::from(i8::MAX)),
            Self::SignedShort => (i64::from(i16::MIN), i64::from(i16::MAX)),
            Self::UnsignedChar => (0, i64::from(u16::MAX)),
            Self::SignedInt => (i64::from(i32::MIN), i64::from(i32::MAX)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignedShift {
    Left,
    Right,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Node {
    #[serde(skip_deserializing)]
    TextMapEmpty,
    #[serde(skip_deserializing)]
    TextMapNull,
    #[serde(skip_deserializing)]
    TextMapAccess {
        binding: String,
        key: Box<Node>,
        value: Box<Node>,
        store: bool,
    },
    AsWideValue {
        value: Box<Node>,
    },
    #[serde(skip_deserializing)]
    AsWideArrayReference {
        value: Box<Node>,
        nominal: String,
    },
    UnboxScalar {
        value: Box<Node>,
        scalar: BoxedScalar,
    },
    WideTextTest {
        value: Box<Node>,
    },
    NativeTypeTagTest {
        name: String,
        tag: WireText,
    },
    #[serde(alias = "wide_text_literal_equal")]
    WideTextEqual {
        value: Box<Node>,
        #[serde(alias = "literal")]
        text: Box<Node>,
    },
    NativePrimitiveEqual {
        left: Box<Node>,
        right: Box<Node>,
    },
    WideTextProjection {
        value: Box<Node>,
    },
    /// Java reference conversion: retain null or the original text, or throw at this check.
    #[serde(skip_deserializing)]
    CheckedWideTextCast {
        value: Box<Node>,
    },
    NominalTypeTest {
        value: Box<Node>,
        accepted: BTreeSet<String>,
    },
    #[serde(skip_deserializing)]
    NominalTypeProjection {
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
        /// A bound object receiver occupies the first operand. Dereference
        /// happens after argument acquisition and before reporting a missing body.
        #[serde(default)]
        check_object_receiver: bool,
    },
    #[serde(skip_deserializing)]
    ReadInitializingStaticInteger {
        owner: String,
        field: String,
    },
    #[serde(rename = "source.clock")]
    ReadClock,
    #[serde(rename = "value.exact_numeric_truth")]
    ExactNumericTruth {
        radix: u32,
        digits: String,
    },
    #[serde(rename = "source.state_value")]
    ReadState {
        path: Vec<String>,
    },
    #[serde(rename = "source.state_has_field")]
    StateHasField {
        path: Vec<String>,
    },
    #[serde(rename = "value.observe_tuple")]
    ObserveTuple(Observation),
    #[serde(rename = "value.data_record")]
    DataRecord {
        #[serde(default)]
        nominal: Option<String>,
        parts: Vec<DataPart>,
    },
    #[serde(rename = "value.field_at")]
    FieldAt {
        value: Box<Node>,
        key: Box<Node>,
    },
    #[serde(rename = "value.field_with_default")]
    FieldWithDefault {
        value: Box<Node>,
        name: String,
        fallback: Box<Node>,
    },
    #[serde(rename = "value.has_data_field")]
    HasDataField {
        key: Box<Node>,
        value: Box<Node>,
    },
    #[serde(rename = "value.delete_data_field")]
    DeleteDataField {
        value: Box<Node>,
        key: Box<Node>,
    },
    #[serde(rename = "value.undefined")]
    Undefined,
    #[serde(rename = "value.is_undefined")]
    IsUndefined {
        value: Box<Node>,
    },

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
    #[serde(skip_deserializing)]
    TextFromInteger {
        value: Box<Node>,
    },
    #[serde(rename = "value.text_from_decimal")]
    TextFromDecimal {
        value: Box<Node>,
    },
    #[serde(skip_deserializing)]
    TextFromDisplayedDecimal {
        value: Box<Node>,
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
    #[serde(rename = "value.text_utf16_length")]
    TextUtf16Length {
        value: Box<Node>,
    },
    /// Native nullish selection acquires the left text once and the
    /// fallback only when the acquired text is null, not when it is blank.
    #[serde(rename = "value.text_null_fallback")]
    TextNullFallback {
        value: Box<Node>,
        fallback: Box<Node>,
    },
    #[serde(rename = "value.narrow_nullable_decimal")]
    NarrowNullableDecimal {
        value: Box<Node>,
    },
    #[serde(rename = "value.decimal_null_fallback")]
    DecimalNullFallback {
        value: Box<Node>,
        fallback: Box<Node>,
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
    #[serde(rename = "value.vector_concat")]
    VectorConcat {
        parts: Vec<Node>,
    },
    #[serde(rename = "value.vector_number_at")]
    VectorNumberAt {
        vector: Box<Node>,
        index: Box<Node>,
    },
    #[serde(rename = "value.vector_every")]
    VectorEvery {
        vector: Box<Node>,
        item: String,
        index: String,
        predicate: Box<Node>,
    },
    #[serde(rename = "value.same_number")]
    SameNumber {
        left: Box<Node>,
        right: Box<Node>,
    },
    #[serde(rename = "value.fixed_tuple")]
    FixedTuple {
        items: Vec<Node>,
    },
    #[serde(rename = "value.tuple_at")]
    TupleAt {
        value: Box<Node>,
        index: usize,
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
    /// Preserve the selected value and its checked candidate range.
    WidenUnion {
        value: Box<Node>,
        #[serde(rename = "returns", deserialize_with = "read_union_members")]
        alternatives: Vec<Ty>,
    },
    /// Use the remaining member after a proved undefined check.
    NarrowDefined {
        value: Box<Node>,
        returns: DefinedScalar,
    },
    WidenInteger {
        value: Box<Node>,
    },
    ExactDecimalNegation {
        value: Box<Node>,
    },
    /// Source conversion from a finite exact decimal. Truncate toward zero,
    /// then saturate to the signed target's range.
    #[serde(skip_deserializing)]
    DecimalToSignedInteger {
        value: Box<Node>,
        width: WordWidth,
    },
    ExactDecimalBinary {
        operator: ExactDecimalOperator,
        left: Box<Node>,
        right: Box<Node>,
    },
    #[serde(skip_deserializing)]
    ExactDecimalQuotient {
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
        #[serde(deserialize_with = "read_round_mode")]
        mode: math::domains::decimal::Mode,
    },
    AffineRecurrence {
        value: Box<Node>,
        boundary: i128,
        base: i128,
        step: i128,
        increment: i128,
        /// Missing for a certified integral slope. Otherwise these first-period
        /// offsets override the value reached by stepping to the lower base.
        #[serde(skip_deserializing)]
        positive_bases: Option<Vec<(i128, RecurrenceBase)>>,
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
    /// Initialize an internal resource on first use in each execution path.
    #[serde(skip_deserializing)]
    InitializeOnce {
        key: String,
        initializer: Box<Node>,
        retry_exception: String,
        body: Box<Node>,
        returns: Ty,
    },
    #[serde(skip_deserializing)]
    DisplayedDecimalLiteral {
        exact: AdmittedConstant,
        display: String,
    },
    /// Acquire once in the surrounding expression without ending its frame.
    #[serde(rename = "value.let")]
    LetValue {
        name: String,
        initializer: Box<Node>,
        body: Box<Node>,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
    },
    If {
        cond: Box<Node>,
        then: Box<Node>,
        #[serde(rename = "else")]
        otherwise: Box<Node>,
    },
    InvokeVirtual {
        targets: BTreeMap<String, String>,
        /// Compiler-proved target types that cannot have runtime subtypes.
        #[serde(skip)]
        final_targets: BTreeSet<String>,
        receiver: Box<Node>,
        args: Vec<Node>,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
    },
    InvokeObject {
        function: String,
        args: Vec<Node>,
    },
    InvokeArguments {
        function: String,
        arguments: Vec<CallPart>,
        defaults: Vec<(usize, Node)>,
    },
    OptionalClosure {
        callee: Box<Node>,
        arguments: Vec<CallPart>,
        fallback: Box<Node>,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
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
        record_arguments: BTreeMap<usize, RecordSnapshot>,
    },
    NewIntegerArray {
        values: Vec<Node>,
    },
    #[serde(skip_deserializing)]
    NewTextArray {
        values: Vec<Node>,
    },
    #[serde(skip_deserializing)]
    NewIntegerMatrix {
        rows: Vec<Node>,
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
    #[serde(skip_deserializing)]
    RecordArrayField {
        array: Box<Node>,
        index: Box<Node>,
        field: String,
        returns: Ty,
    },
    #[serde(skip_deserializing)]
    AssignArrayElement {
        array: Box<Node>,
        index: Box<Node>,
        value: Box<Node>,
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
        /// Closed field values acquired by the source assembly proof.
        #[serde(skip)]
        fields: BTreeMap<String, Node>,
    },
    AssemblyReference {
        identity: String,
        nominal: String,
        /// Closed immutable field values carried by the source assembly proof.
        #[serde(skip)]
        fields: BTreeMap<String, Node>,
    },
    ConstructRecord {
        nominal: String,
        arguments: Vec<Node>,
        field_arguments: Vec<(String, usize)>,
    },
    NewObject {
        nominal: String,
        fields: BTreeMap<String, AdmittedConstant>,
        initializers: Vec<(String, Node)>,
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
    #[serde(skip_deserializing)]
    AssignLocal {
        name: String,
        value: Box<Node>,
    },
    UpdateIntegerLocal {
        name: String,
        delta: i64,
        yields_new: bool,
        #[serde(default)]
        storage: Option<NarrowIntegerStorage>,
    },
    #[serde(skip_deserializing)]
    NarrowInteger {
        storage: NarrowIntegerStorage,
        value: Box<Node>,
    },
    NewCell,
    ReadCell {
        cell: Box<Node>,
    },
    AllocateClosure {
        function: String,
        captures: Vec<Node>,
        /// Number of invocation slots after the captured prefix.
        #[serde(default)]
        arity: usize,
        /// Trailing invocation slots provably unread in the source body.
        #[serde(default)]
        unused_tail: usize,
    },
    SameClosure {
        left: Box<Node>,
        right: Box<Node>,
    },
    InvokeClosure {
        callee: Box<Node>,
        #[serde(default)]
        arguments: Vec<CallPart>,
        missing: String,
        #[serde(deserialize_with = "read_action_return")]
        returns: Ty,
    },
    /// Unlike a short-circuit guard, both operands of this typed Boolean
    /// value are acquired in sequence unless the first completes abruptly.
    EagerBoolean {
        operator: EagerBooleanOperator,
        left: Box<Node>,
        right: Box<Node>,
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
    /// Explicit signed word operations use the operand's proved source width.
    #[serde(skip_deserializing)]
    WordComplement {
        width: WordWidth,
        value: Box<Node>,
    },
    #[serde(skip_deserializing)]
    WordShift {
        width: WordWidth,
        operator: SignedShift,
        value: Box<Node>,
        distance: Box<Node>,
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
    NamedRecord { record: String, vector_depth: usize },
    Source(Ty),
}

impl<'de> Deserialize<'de> for DeclaredPortType {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Wire {
            Structural(String),
            Named(NamedPortRecord),
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct NamedPortRecord {
            record: String,
            vector_depth: usize,
        }
        Ok(match Wire::deserialize(decoder)? {
            Wire::Structural(typ) => Self::Adapter(typ),
            Wire::Named(named) => Self::NamedRecord {
                record: named.record,
                vector_depth: named.vector_depth,
            },
        })
    }
}

impl DeclaredPortType {
    pub fn resolve(&self) -> Result<Ty> {
        match self {
            Self::Adapter(typ) => parse_ir_type(typ),
            Self::NamedRecord { .. } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/carrier.rs:896:41", None, None),
            // Source records have one level of scalar fields. Retain the
            // field-name admission formerly enforced by the wire parser.
            Self::Source(Ty::Record(fields))
                if fields
                    .iter()
                    .any(|(name, field)| !crate::executable::valid_record_field(name, field)) =>
            { raise(Unexpected, "coverage blind spot: normalizer-ir/src/carrier.rs:617:20", None, None) }
            Self::Source(typ) => Ok(typ.clone()),
        }
    }
}

#[derive(Debug)]
struct ImmutablePortObservation;

impl<'de> Deserialize<'de> for ImmutablePortObservation {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> std::result::Result<Self, D::Error> {
        match String::deserialize(decoder)?.as_str() {
            "immutable_value" => Ok(Self),
            _ => normalizer_feedback::unreachable!(
                "source adapters declare immutable port observations"
            ),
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
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DataPart {
    Field {
        name: String,
        value: Node,
    },
    Spread {
        value: Node,
        #[serde(default)]
        except: Vec<String>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CallPart {
    Value {
        value: Node,
    },
    Spread {
        value: Node,
    },
    /// The checked primitive text iterator has no observations beyond its
    /// produced positional values.
    SpreadText {
        value: Node,
    },
    #[serde(skip_deserializing)]
    Discard {
        value: Node,
    },
}

/// Source induction evidence that depends on values in the loop frame.
#[derive(Clone, Debug, PartialEq)]
pub struct AcquiredLoopBound {
    pub counter: String,
    pub step: i64,
    pub limit: AcquiredLoopLimit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AcquiredLoopLimit {
    FixedEnd {
        end: i64,
        inclusive: bool,
        limits: (i64, i64),
    },
    /// The initializer is a native integer literal, and the tested bound
    /// is an already initialized frame slot that the body cannot write.
    LocalEnd {
        start: i64,
        end: String,
        inclusive: bool,
        limits: (i64, i64),
    },
    /// The counter is a field of the object held in the bound frame slot.
    FixedFieldEnd {
        field: String,
        end: i64,
        inclusive: bool,
        limits: (i64, i64),
    },
    /// An exclusive upper bound and a long accumulator. Only the private
    /// int counter and this accumulator change during a unit-step loop.
    IntegerSum { upper: String, accumulator: String },
    /// Only local bindings change, and every value produced by the body
    /// depends on the current counter or on bindings acquired in this trip.
    LastIteration { upper: String },
}

pub fn integer_trip_count(start: i128, end: i128, step: i128, inclusive: bool) -> i128 {
    let distance = ((end - start) * step.signum() + i128::from(inclusive)).max(0);
    let width = step.abs();
    (distance + width - 1) / width
}

#[derive(Clone, Debug, PartialEq)]
pub enum LocalAction {
    Relation(Box<crate::local::relation::Query>),
    Decimal(Box<crate::local::decimal::Assignment>),
    ProjectedUnionCount {
        binding: String,
        first: crate::local::UnionColumn,
        remaining: Vec<crate::local::UnionColumn>,
    },
    NumericRange {
        range: Box<crate::local::relation::IntegerRange>,
        slots: BTreeMap<String, String>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// A lexical slot exists before the source has provided its first value.
    DeclareLocal {
        name: String,
    },
    LocalIr {
        #[serde(rename = "source", deserialize_with = "read_local_action")]
        operation: LocalAction,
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
        first_destination: Option<crate::local::relation::ScalarFirstDestination>,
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
        first: crate::local::UnionColumn,
        remaining: Vec<crate::local::UnionColumn>,
    },
    #[serde(skip_deserializing)]
    LocalDecimal {
        operation: Box<crate::local::decimal::Assignment>,
    },
    #[serde(skip_deserializing)]
    LocalRange {
        range: Box<crate::local::relation::IntegerRange>,
        fresh: bool,
    },
    WriteState {
        target: Vec<String>,
        value: Node,
    },
    #[serde(skip_deserializing)]
    InitializeStaticField {
        owner: String,
        field: String,
        value: Node,
    },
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
    CallSync {
        port: Option<String>,
        target: String,
        site: String,
        #[serde(default)]
        args: Vec<Node>,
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
        #[serde(skip)]
        enum_selector: bool,
    },
    Scope {
        body: Vec<Action>,
    },
    #[serde(skip_deserializing)]
    ForEachIntegerArray {
        array: Node,
        item: String,
        body: Vec<Action>,
    },
    #[serde(skip_deserializing)]
    PostTestLoop {
        body: Vec<Action>,
        condition: Node,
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
        max_updates: usize,
        inactive_tail: Option<Node>,
        setup: Vec<Action>,
        condition: Node,
        update: Vec<Action>,
        body: Vec<Action>,
    },
    BoundedLoop {
        max_iterations: usize,
        #[serde(skip)]
        acquired_bound: Option<AcquiredLoopBound>,
        setup: Vec<Action>,
        condition: Node,
        update: Vec<Action>,
        body: Vec<Action>,
    },
    UnitDecimalWhile {
        binding: String,
        operator: ExactDecimalOperator,
        limit: AdmittedConstant,
    },
    InvokeDiscard {
        call: Node,
    },
    /// Invoke an unobserved async body with arguments already bound by its caller.
    InvokeDetached {
        function: String,
        args: Vec<String>,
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
    /// Issue a host request in the current scope without observing its completion.
    IssuePort {
        port: String,
        site: String,
        args: Vec<Node>,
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
        present: Node,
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
        #[serde(default)]
        cause: Option<Node>,
    },
    ThrowValue {
        value: Node,
    },
    #[serde(skip_deserializing)]
    ThrowObject {
        value: Node,
    },
    Rethrow {
        /// Source lowering binds this throw to its matching lexical handler.
        #[serde(skip)]
        enclosing_handlers: usize,
    },
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HandlerArm {
    pub classes: Vec<String>,
    #[serde(skip)]
    pub binding: Option<String>,
    pub body: Vec<Action>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DispatchGroup {
    pub labels: Vec<i64>,
    #[serde(default)]
    pub text_labels: Vec<AdmittedConstant>,
    /// Bound enum constants and null supplied by source lowering.
    #[serde(skip)]
    pub reference_labels: Vec<Node>,
    pub fallback: bool,
    pub falls_through: bool,
    pub body: Vec<Action>,
}

// Decode the authored local instruction with the shared parser before
// execution. The event adapter supplies the source destination's type.
fn read_local_action<'de, D>(decoder: D) -> std::result::Result<LocalAction, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use crate::local::{
        relation::{Operation, RowOperation},
        LocalIr,
    };
    #[derive(Deserialize)]
    struct LocatedSource {
        text: String,
        location: String,
        destination_type: Option<String>,
        #[serde(default)]
        official_n: bool,
        range_slots: Option<BTreeMap<String, String>>,
    }
    let LocatedSource {
        text,
        location,
        destination_type,
        official_n,
        range_slots,
    } = LocatedSource::deserialize(decoder)?;
    let error = |detail: &str| serde::de::Error::custom(format!("{detail} at {location}"));
    let operation =
        crate::local::parse(&text, official_n).map_err(|detail| error(&detail.to_string()))?;
    if let Some(slots) = range_slots {
        let LocalIr::IntegerRange(range) = operation else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/carrier.rs:1337:59", None, None)
        };
        if !slots.contains_key(&range.binding) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/carrier.rs:1340:48", None, None)
        }
        return Ok(LocalAction::NumericRange {
            range: Box::new(range),
            slots,
        });
    }
    let numeric_destination = destination_type.as_deref() == Some("number");
    let numeric_assignment = |binding: &str| {
        error(&format!(
            "local instruction produces number but destination {binding} has type {}",
            destination_type.as_deref().unwrap_or("non-numeric")
        ))
    };
    match operation {
        LocalIr::Relation(query) => {
            if matches!(
                query.operation,
                Operation::OnRows(RowOperation::Count { .. } | RowOperation::CountProjection { .. })
                    | Operation::JoinCount { .. }
            ) && !numeric_destination
            {
                return Err(numeric_assignment(&query.binding));
            }
            Ok(LocalAction::Relation(Box::new(query)))
        }
        LocalIr::Decimal(operation) if numeric_destination => {
            Ok(LocalAction::Decimal(Box::new(operation)))
        }
        LocalIr::Decimal(operation) => Err(numeric_assignment(&operation.binding)),
        LocalIr::ProjectedUnionCount {
            binding,
            first,
            remaining,
        } if numeric_destination => Ok(LocalAction::ProjectedUnionCount {
            binding,
            first,
            remaining,
        }),
        LocalIr::ProjectedUnionCount { binding, .. } => Err(numeric_assignment(&binding)),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/carrier.rs:1366:14", None, None),
    }
}

/// Unknown-length iteration may abstract only a total, effect-free predicate.
pub fn numeric_vector_predicate(node: &Node) -> bool {
    match node {
        Node::Const(_) | Node::Var { .. } => true,
        Node::WidenInteger { value }
        | Node::Not { value }
        | Node::ExactDecimalNegation { value } => numeric_vector_predicate(value),
        Node::VectorNumberAt { vector, index } => {
            ({
                if numeric_vector_predicate(vector) {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB carrier:1451:13:1451:45:F",
                        None,
                        None,
                    )
                }
            }) && numeric_vector_predicate(index)
        }
        Node::SameNumber { left, right } | Node::ExactDecimalBinary { left, right, .. } => {
            ({
                if numeric_vector_predicate(left) {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB carrier:1454:13:1454:43:F",
                        None,
                        None,
                    )
                }
            }) && numeric_vector_predicate(right)
        }
        Node::If {
            cond,
            then,
            otherwise,
        } => {
            ({
                if numeric_vector_predicate(cond) {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB carrier:1461:13:1461:43:F",
                        None,
                        None,
                    )
                }
            }) && ({
                if numeric_vector_predicate(then) {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB carrier:1462:20:1462:50:F",
                        None,
                        None,
                    )
                }
            }) && numeric_vector_predicate(otherwise)
        }
        _ => normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFN carrier:1527:14:1527:19:L",
            None,
            None,
        ),
    }
}
/// Check the expression contract of TypeScript event and tuple observation producers.
pub fn assert_closed_expression(node: &Node) {
    match node {
        Node::Const(_)
        | Node::Var { .. }
        | Node::ReadState { .. }
        | Node::StateHasField { .. }
        | Node::Undefined
        | Node::ExactNumericTruth { .. } => {}
        Node::Field { value, .. }
        | Node::ReferencePresent { value }
        | Node::IsUndefined { value }
        | Node::NarrowDefined { value, .. }
        | Node::Not { value }
        | Node::WidenUnion { value, .. }
        | Node::WidenInteger { value }
        | Node::ExactDecimalNegation { value } => assert_closed_expression(value),
        Node::HasDataField { value: left, key: right }
        | Node::Or { left, right }
        | Node::Add { left, right }
        | Node::Eq { left, right }
        | Node::TextEqual { left, right }
        | Node::DecimalRound { value: left, scale: right, .. }
        | Node::ExactDecimalBinary { left, right, .. } => {
            assert_closed_expression(left);
            assert_closed_expression(right);
        }
        Node::VectorNumberAt { vector, index } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/carrier.rs:1409:51", None, None) }
        Node::SameNumber { left, right } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/carrier.rs:1413:45", None, None) }
        Node::VectorEvery { vector, predicate, .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/carrier.rs:1417:56", None, None) }
        Node::NumberVector { items } | Node::VectorConcat { parts: items } => {
            items.iter().for_each(assert_closed_expression);
        }
        Node::If {
            cond,
            then,
            otherwise,
        } => {
            assert_closed_expression(cond);
            assert_closed_expression(then);
            assert_closed_expression(otherwise);
        }
        Node::TextNullFallback { value, fallback } => {
            assert_closed_expression(value);
            assert_closed_expression(fallback);
        }
        Node::ObjectField { object, .. } => assert_closed_expression(object),
        _ => normalizer_feedback::unreachable!(
            "the TypeScript adapters emit closed observation expressions"
        ),
    }
}

/// Compatibility for tuple handoff until its consumers use the assertion directly.
pub fn expression_is_closed(node: &Node) -> bool {
    assert_closed_expression(node);
    true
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
        validate_settled_scope(&steps, &BTreeSet::new()).map_err(serde::de::Error::custom)?;
        Ok(Self(steps))
    }
}

/// Synchronous scopes may compute values, call checked functions, update the
/// symbolic store and finish abruptly. As with Let and Return, Discard
/// may acquire any checked expression before dropping its value. These
/// scopes never create host task handles.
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
            Action::LocalIr { .. }
            | Action::CallSync { .. }
            | Action::InvokeDiscard {
                call: Node::Invoke { .. },
            }
            | Action::InvokeDetached { .. }
            | Action::InvokeClosureDiscard { .. }
            | Action::StoreCell { .. }
            | Action::StoreObjectField { .. }
            | Action::StoreArray { .. }
            | Action::Discard { .. }
            | Action::IssuePort { .. }
            | Action::StartDetached { .. }
            | Action::Let { .. }
            | Action::DeclareLocal { .. }
            | Action::AssignLocal { .. }
            | Action::UnitDecimalWhile { .. }
            | Action::Return { .. }
            | Action::WriteState { .. }
            | Action::ThrowValue {
                value: Node::Const(_) | Node::Undefined | Node::Var { .. },
            } => {}
            Action::Throw {
                payload: Some(Node::ConstructRecord { nominal, .. }),
                class,
                cause: None,
            } if ({
                normalizer_feedback::expect_condition(nominal == class, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/carrier.rs:1508:18");
                true
            }) => {}
            // A declared scalar error payload is checked against the closed
            // exception table on entry; its class is not a fixed host name.
            Action::Throw {
                payload: Some(payload),
                ..
            } if ({
                if !matches!(payload, Node::ConstructRecord { .. }) {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB carrier:1586:18:1586:66:F",
                        None,
                        None,
                    )
                }
            }) => {}
            Action::Guarded { body, .. } => validate_sync_scope(body)?,
            Action::Branch { yes, no, .. } => {
                validate_sync_scope(yes)?;
                validate_sync_scope(no)?;
            }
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
            Action::Scope { body } => validate_sync_scope(body)?,
            _ => normalizer_feedback::unreachable!(
                "the TypeScript adapter emits admitted synchronous actions"
            ),
        }
    }
    Ok(())
}

fn validate_settled_scope<'a>(
    steps: &'a [Action],
    enclosing_tasks: &BTreeSet<&'a str>,
) -> Result<()> {
    // Outer tasks are visible in this block. Tasks started here do not
    // escape it, and reaching the end does not require waiting for them.
    let mut tasks = enclosing_tasks.clone();
    for action in steps {
        match action {
            Action::Rethrow { .. } | Action::LocalIr { .. } | Action::DeclareLocal { .. } => {}
            Action::Let {
                value: Node::Invoke { args, .. },
                ..
            } => {
                args.iter().for_each(assert_closed_expression);
            }
            Action::WriteState { value, .. }
            | Action::Let { value, .. }
            | Action::AssignLocal { value, .. }
            | Action::Return { value } => assert_closed_expression(value),
            Action::Guarded { condition, body } => {
                assert_closed_expression(condition);
                validate_settled_scope(body, &tasks)?;
            }
            Action::Branch { condition, yes, no } => {
                assert_closed_expression(condition);
                validate_settled_scope(yes, &tasks)?;
                validate_settled_scope(no, &tasks)?;
            }
            Action::Catch { body, handler, .. } => {
                validate_settled_scope(body, &tasks)?;
                validate_settled_scope(handler, &tasks)?;
            }
            Action::TaskInvoke { name, args, .. } => {
                args.iter().for_each(assert_closed_expression);
                if !tasks.insert(name.as_str()) {
                    normalizer_feedback::unreachable!(
                        "each task invocation receives a fresh transport binding"
                    );
                }
            }
            Action::TaskWait {
                task: Node::Var { name },
                ..
            } => {
                tasks
                    .get(name.as_str())
                    .ok_or("wait requires a locally started task")?;
            }
            _ => normalizer_feedback::unreachable!(
                "the TypeScript adapter emits closed settled actions"
            ),
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Plan {
    NoResult,
    Bind {
        name: String,
        value: Box<Node>,
        body: Box<Plan>,
    },
    Literal {
        items: Vec<Slot>,
    },
    Branch {
        cond: Box<Node>,
        yes: Box<Plan>,
        no: Box<Plan>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Slot {
    Undefined,
    Null,
    BoundBoolean {
        name: String,
    },
    Number {
        value: AdmittedConstant,
    },
    Text {
        value: String,
    },
    Record {
        fields: BTreeMap<String, ScalarField>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum ScalarField {
    Number(AdmittedConstant),
    Flag(bool),
    Text(String),
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TupleBinding {
    IsUndefined {
        name: String,
        index: usize,
    },
    SlotTruth {
        name: String,
        index: usize,
    },
    SlotIsBoolean {
        name: String,
        index: usize,
        value: bool,
    },
    OptionalFlag {
        name: String,
        index: usize,
        field: String,
    },
    OptionalTextUtf16Length {
        name: String,
        index: usize,
    },
    RestLength {
        name: String,
        from: usize,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub tuple: Plan,
    #[serde(default)]
    pub defaults: Vec<Option<Slot>>,
    pub observations: Vec<TupleBinding>,
    pub body: Box<Node>,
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
    #[serde(skip)]
    pub static_state_roots: BTreeSet<String>,
    #[serde(default)]
    pub filter_state_to_observed: bool,
    // Compiler-proved numeric domain for declared state leaves; not a PERS key.
    #[serde(default)]
    pub dense_state_numbers: bool,
    #[serde(skip)]
    pub executable_layouts: BTreeMap<String, Vec<String>>,
    #[serde(skip)]
    pub integral_array_components: IntegralArrayComponents,
    #[serde(default)]
    pub open_references: BTreeSet<String>,
    #[serde(skip)]
    pub bound_port_locations: BTreeMap<String, String>,
    /// Closed preparations required before acquiring the invocation inputs.
    #[serde(skip)]
    pub startup_checks: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimitiveArrayComponent {
    Byte,
    Short,
    Char,
    Int,
    Long,
}

/// Components of acquired integral arrays, independently keyed by P and E.
/// The public signature can represent all of these arrays as number[].
#[derive(Clone, Default)]
pub struct IntegralArrayComponents {
    pub parameters: BTreeMap<String, PrimitiveArrayComponent>,
    pub states: BTreeMap<String, PrimitiveArrayComponent>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PublicParameter {
    pub position: usize,
    #[serde(rename = "type")]
    pub ty: String,
    /// This type provides a structural field contract, not a public type name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inline_record: bool,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub enum StateKind {
    #[serde(rename = "state")]
    State,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    // The executable numeric domain is independent of the published PERS type.
    #[serde(skip)]
    pub exact_decimal: bool,
    pub kind: StateKind,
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
    #[serde(default, skip_serializing)]
    pub optional_fields: BTreeSet<String>,
}
impl Record {
    pub fn public_fields(&self) -> BTreeMap<&str, serde_json::Value> {
        self.fields
            .iter()
            .map(|(name, value)| {
                let field = if self.optional_fields.contains(name) {
                    serde_json::json!({"optional": true, "type": value})
                } else {
                    serde_json::json!(value)
                };
                (name.as_str(), field)
            })
            .collect()
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Field {
    Leaf(String),
    Optional(OptionalField),
    Record(BTreeMap<String, Field>),
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OptionalField {
    pub optional: bool,
    #[serde(rename = "type")]
    pub ty: String,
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
                            inline_record: false,
                        },
                    )
                })
                .collect(),
            external_results: BTreeMap::new(),
            types: BTreeMap::new(),
            environment: BTreeMap::new(),
            static_state_roots: BTreeSet::new(),
            filter_state_to_observed: false,
            dense_state_numbers: false,
            executable_layouts: BTreeMap::new(),
            integral_array_components: IntegralArrayComponents::default(),
            open_references: BTreeSet::new(),
            bound_port_locations: BTreeMap::new(),
            startup_checks: Vec::new(),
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
                optional_fields: BTreeSet::new(),
            },
        );
    }
    pub fn bind_external_location(&mut self, contract: String, location: String) {
        self.bound_port_locations.insert(contract, location);
    }
    pub fn declare_external_result(&mut self, contract: String, ty: String) {
        self.external_results.insert(contract, ty);
    }
    pub fn declare_static_state(&mut self, root: String, source: String, ty: String) {
        self.static_state_roots.insert(root.clone());
        self.declare_state(root, source, ty, false);
    }

    pub fn declare_state(&mut self, name: String, source: String, ty: String, exact_decimal: bool) {
        self.environment.insert(
            name,
            State {
                kind: StateKind::State,
                source,
                ty: Some(ty),
                fields: BTreeMap::new(),
                exact_decimal,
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
