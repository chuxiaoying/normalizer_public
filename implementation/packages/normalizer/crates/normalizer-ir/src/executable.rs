//! Language-neutral contracts for executable IR, not rendered PERS.
use normalizer_feedback::{raise, Invariant as _, PanicKind::Unexpected};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordFields {
    fields: BTreeMap<String, ValueType>,
    optional: std::collections::BTreeSet<String>,
}

impl RecordFields {
    pub fn required(fields: BTreeMap<String, ValueType>) -> Arc<Self> {
        Arc::new(Self {
            fields,
            optional: Default::default(),
        })
    }

    pub fn is_optional(&self, name: &str) -> bool {
        self.optional.contains(name)
    }
}

impl std::ops::Deref for RecordFields {
    type Target = BTreeMap<String, ValueType>;

    fn deref(&self) -> &Self::Target {
        &self.fields
    }
}
/// An admitted invocation's positional signature. A front end supplies the
/// evaluated type contract; source-language type syntax does not cross here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature<T> {
    pub parameters: Vec<Parameter<T>>,
    pub returns: T,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parameter<T> {
    pub name: String,
    pub ty: T,
}

impl<T> Signature<T> {
    pub fn parameter_names(&self) -> impl Iterator<Item = &str> {
        self.parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
    }
}

/// A checked function body and the source location used for diagnostics.
/// The stored body is executable data, never a source-language declaration.
#[derive(Debug)]
pub struct Function<T, Body> {
    pub signature: Signature<T>,
    pub source_path: String,
    pub body: Body,
}

/// The linked, typed functions needed by an admitted invocation.
#[derive(Debug)]
pub struct Program<T, Body> {
    pub functions: std::collections::BTreeMap<String, Function<T, Body>>,
}

type Result<T> = std::result::Result<T, String>;

fn need(valid: bool, reason: &str) -> Result<()> {
    if valid {
        Ok(())
    } else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/executable.rs:51:12", None, None)
    }
}
/// Public source names follow the identifier production in the PERS schema.
pub fn source_identifier(name: &str) -> bool {
    static IDENTIFIER: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"\A[$_\p{ID_Start}\p{Sc}\p{Pc}][$\p{ID_Continue}\p{Sc}\p{Pc}\u{200C}\u{200D}]*\z",
        )
        .expect_invariant("valid PERS identifier grammar")
    });
    IDENTIFIER.is_match(name)
}

pub fn valid_record_field(name: &str, typ: &ValueType) -> bool {
    normalizer_feedback::assert_invariant!(
        !name.is_empty(),
        "source record fields have a nonempty name"
    );
    ({
        normalizer_feedback::expect_condition(source_identifier(name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/executable.rs:69:5");
        true
    }) && typ.state_value()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueType {
    Unit,
    Undefined,
    Task(Box<ValueType>),
    Bool,
    Integer,
    Decimal,
    NullableDecimal,
    CalendarDate,
    Ref,
    UnknownInput,
    Text,
    Seq(Box<ValueType>),
    Record(Arc<RecordFields>),
    Vector(Box<ValueType>),
    Tuple(Vec<ValueType>),
    Union(Vec<ValueType>),
    OrderedTextMap,
    LocalTextMap,
    LocalRelation,
}
impl ValueType {
    pub fn parse_wire(s: &str) -> Result<Self> {
        (need(
            s.chars().filter(|c| *c == '<').count() <= 4096,
            "structural type exceeds 4096 composite constructors",
        )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-ir/src/executable.rs:92:9", None, None));
        if let Some(ty) = structural_type(s)? {
            return Ok(ty);
        }
        Ok(match s {
            "unit" => Self::Unit,
            "undefined" => Self::Undefined,
            "bool" => Self::Bool,
            "number" => Self::Integer,
            "decimal" => Self::Decimal,
            "decimal?" => Self::NullableDecimal,
            "date" => Self::CalendarDate,
            "seq<ref?>" => Self::Seq(Box::new(Self::Ref)),
            "seq<number>" => Self::Seq(Box::new(Self::Integer)),
            "seq<text?>" => Self::Seq(Box::new(Self::Text)),
            "seq<decimal>" => Self::Seq(Box::new(Self::Decimal)),
            "seq<seq<number>>" => Self::Seq(Box::new(Self::Seq(Box::new(Self::Integer)))),
            "seq<seq<text?>>" => Self::Seq(Box::new(Self::Seq(Box::new(Self::Text)))),
            "ref?" => Self::Ref,
            "unknown" | "ts_unknown_input" => Self::UnknownInput,
            "text?" => Self::Text,
            "map<text,text>" => Self::OrderedTextMap,
            _ => raise(
                Unexpected,
                "coverage blind spot: normalizer-ir/src/executable.rs:100:1",
                None,
                None,
            ),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ValueBoundary {
    ImmutablePort,
    State,
}

impl ValueType {
    fn value_allowed(
        &self,
        boundary: ValueBoundary,
        checked: &mut HashSet<*const RecordFields>,
    ) -> bool {
        let state = boundary == ValueBoundary::State;
        match self {
            Self::Bool | Self::Integer | Self::Decimal | Self::Text | Self::Undefined => true,
            Self::NullableDecimal => state,
            Self::CalendarDate => boundary == ValueBoundary::ImmutablePort,
            Self::OrderedTextMap | Self::Ref => state,
            Self::Vector(t) => t.value_allowed(boundary, checked),
            Self::Union(alternatives) => alternatives.iter().all(|ty| ty.value_allowed(boundary, checked)),
            Self::Record(fields) => !checked.insert(Arc::as_ptr(fields))
                || fields.values().all(|field| field.value_allowed(boundary, checked)),
            Self::Unit
            | Self::Task(_)
            | Self::UnknownInput
            | Self::LocalTextMap
            | Self::LocalRelation
            | Self::Tuple(_)
            | Self::Seq(_) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/executable.rs:146:31", None, None),
        }
    }

    pub fn state_value(&self) -> bool {
        self.value_allowed(ValueBoundary::State, &mut HashSet::new())
    }

    // External immutable values carry no identity, callbacks, or heap mutation.
    // They are typed response data, not guessed library implementations.
    pub fn port_value(&self) -> bool {
        self.value_allowed(ValueBoundary::ImmutablePort, &mut HashSet::new())
    }
}

// Structural types are declarations, never external classes or executable code.
fn structural_type(s: &str) -> Result<Option<ValueType>> {
    if let Some(domains) = s.strip_prefix("union<").and_then(|s| s.strip_suffix('>')) {
        let mut alternatives = Vec::new();
        for name in domains.split('|') {
            let ty = ValueType::parse_wire(name)?;
            need(
                matches!(
                    ty,
                    ValueType::Bool
                        | ValueType::Integer
                        | ValueType::Decimal
                        | ValueType::Text
                        | ValueType::Undefined
                ) && !alternatives.contains(&ty),
                "union needs distinct checked scalar alternatives",
            )?;
            alternatives.push(ty);
        }
        need(
            alternatives.len() >= 2,
            "union needs at least two scalar alternatives",
        )?;
        return Ok(Some(ValueType::Union(alternatives)));
    }

    if let Some(t) = s.strip_prefix("vector<").and_then(|s| s.strip_suffix('>')) {
        let t = ValueType::parse_wire(t)?;
        need(t.state_value(), "vector element must be a state value")?;
        return Ok(Some(ValueType::Vector(Box::new(t))));
    }
    if let Some(t) = s.strip_prefix("record<").and_then(|s| s.strip_suffix('>')) {
        let mut fields = BTreeMap::new();
        let mut optional = std::collections::BTreeSet::new();
        let mut start = 0;
        // parse_wire bounds the number of opening delimiters.
        let mut depth = 0i32;
        let mut declarations = Vec::new();
        for (index, c) in t.char_indices() {
            match c {
                '<' => depth += 1,
                '>' => {
                    depth -= 1;
                    normalizer_feedback::assert_invariant!(
                        depth >= 0,
                        "source adapters emit balanced structural wire types"
                    );
                }
                ',' if ({
                    normalizer_feedback::expect_condition(depth == 0, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/executable.rs:184:24");
                    true
                }) =>
                {
                    declarations.push(&t[start..index]);
                    start = index + 1;
                }
                _ => {}
            }
        }
        need(depth == 0, "unbalanced record field type")?;
        if {
            normalizer_feedback::expect_condition(!t.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/executable.rs:192:12");
            true
        } {
            declarations.push(&t[start..]);
        }
        for p in declarations {
            let (name, typ) = p
                .split_once(':')
                .ok_or_else(|| "record field needs name:type".to_owned())?;
            let name = if let Some(name) = name.strip_suffix('?') {
                optional.insert(name.to_owned());
                name
            } else {
                name
            };
            let typ = ValueType::parse_wire(typ)?;
            need(typ != ValueType::Unit, "record field cannot have type void")?;
            (need(
                ({ normalizer_feedback::expect_condition(valid_record_field(name, &typ), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/executable.rs:202:17"); true }) && fields.insert(name.into(), typ).is_none(),
                "invalid/duplicate record field",
            )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-ir/src/executable.rs:199:13", None, None));
        }
        return Ok(Some(ValueType::Record(Arc::new(RecordFields {
            fields,
            optional,
        }))));
    }
    Ok(None)
}

/// A resolved nonlocal control transfer within an executable region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionExit {
    Switch,
    LoopBreak,
    LoopNext,
}
