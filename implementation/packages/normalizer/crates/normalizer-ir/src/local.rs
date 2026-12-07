//! Source-independent syntax and typed operations of a local semantic declaration.
use std::collections::BTreeSet;

pub mod decimal;
pub mod relation;

#[derive(Clone, Debug, PartialEq)]
pub struct UnionColumn {
    pub source: String,
    pub field: String,
    /// A declared physical column contract. No type means an acquired row field.
    pub declared_type: Option<UnionColumnType>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnionColumnType {
    Number,
    Text,
    Bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LocalIr {
    SqlWrite(SqlWrite),
    LocalMapEmpty {
        binding: String,
    },
    LocalMapPut {
        binding: String,
        key: String,
        value: MapText,
    },
    LocalMapGet {
        binding: String,
        source: String,
        key: String,
        fallback: MapText,
    },
    ProjectedUnionCount {
        binding: String,
        first: UnionColumn,
        remaining: Vec<UnionColumn>,
    },
    MemberChoice {
        binding: String,
        members: String,
        empty: MemberChoiceFallback,
    },
    IntegerRange(relation::IntegerRange),
    Relation(relation::Query),
    Decimal(decimal::Assignment),
}

impl LocalIr {
    pub fn uses_official_namespace(&self) -> bool {
        match self {
            Self::Decimal(value) => value.round.is_some(),
            Self::IntegerRange(range) => range.uses_official_namespace(),
            Self::Relation(query) => query.uses_official_namespace(),
            _ => false,
        }
    }

    /// A map put mutates the existing map. Other directives assign a local.
    pub fn assigned_local(&self) -> Option<&str> {
        Some(match self {
            Self::LocalMapEmpty { binding }
            | Self::LocalMapGet { binding, .. }
            | Self::ProjectedUnionCount { binding, .. }
            | Self::MemberChoice { binding, .. } => binding,
            Self::SqlWrite(write) => &write.binding,
            Self::IntegerRange(range) => &range.binding,
            Self::Relation(query) => &query.binding,
            Self::Decimal(assignment) => &assignment.binding,
            Self::LocalMapPut { .. } => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SqlWrite {
    pub binding: String,
    pub table: String,
    pub operation: SqlOperation,
    pub assignments: Vec<(String, ScalarOperand)>,
    pub exception: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SqlOperation {
    Insert,
    Update {
        predicates: Vec<(String, ScalarOperand)>,
    },
    Delete {
        predicates: Vec<(String, ScalarOperand)>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum MemberChoiceFallback {
    Local(String),
    Integer(num_bigint::BigInt),
}

#[derive(Clone, Debug, PartialEq)]
pub enum MapText {
    Null,
    Literal(String),
    Local(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScalarOperand {
    Local(String),
    Text(String),
    Integer(num_bigint::BigInt),
}

impl SqlWrite {
    pub fn operands(&self) -> impl Iterator<Item = &(String, ScalarOperand)> {
        let predicates: &[(String, ScalarOperand)] = match &self.operation {
            SqlOperation::Update { predicates } | SqlOperation::Delete { predicates } => predicates,
            SqlOperation::Insert => &[],
        };
        self.assignments.iter().chain(predicates)
    }
}

#[derive(Clone, Copy)]
struct Tokens<'a> {
    source: &'a str,
    official_n: bool,
}

impl<'a> Tokens<'a> {
    fn rest(&self) -> &'a str {
        self.source.trim_start()
    }

    fn take(&mut self, token: &str) -> bool {
        let Some(rest) = self.rest().strip_prefix(token) else {
            return false;
        };
        let word_byte = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
        // A reserved token is one word, never the prefix of a longer
        // identifier (for example, countfrom is not count followed by from).
        if token.bytes().all(word_byte) && rest.bytes().next().is_some_and(word_byte) {
            return false;
        }
        self.source = rest;
        true
    }

    fn expect(&mut self, token: &str) -> Result<(), String> {
        self.take(token)
            .then_some(())
            .ok_or_else(|| format!("expected {token}"))
    }

    fn end(&self, diagnostic: &str) -> Result<(), String> {
        self.rest()
            .is_empty()
            .then_some(())
            .ok_or_else(|| diagnostic.into())
    }

    fn bound(&mut self, expected: &str, diagnostic: &str) -> Result<(), String> {
        (self.name()? == expected)
            .then_some(())
            .ok_or_else(|| diagnostic.into())
    }

    fn name(&mut self) -> Result<String, String> {
        let source = self.rest();
        let n = source
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        if n == 0 || source.as_bytes()[0].is_ascii_digit() {
            return Err("expected identifier".into());
        }
        self.source = &source[n..];
        Ok(source[..n].to_owned())
    }

    fn value(&mut self) -> Result<ScalarOperand, String> {
        let source = self.rest();
        if source.starts_with('"') {
            let mut chars = source[1..].char_indices();
            let mut value = String::new();
            while let Some((i, c)) = chars.next() {
                match c {
                    '"' => {
                        self.source = &source[i + 2..];
                        return Ok(ScalarOperand::Text(value));
                    }
                    '\\' => {
                        let (_, escaped) = chars.next().ok_or("unterminated escape")?;
                        if !matches!(escaped, '\\' | '"') {
                            return Err("unsupported text escape".into());
                        }
                        value.push(escaped);
                    }
                    _ => value.push(c),
                }
            }
            return Err("unterminated string".into());
        }
        if source.starts_with(|c: char| c.is_ascii_digit() || c == '-') {
            let n = source
                .trim_start_matches('-')
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count()
                + usize::from(source.starts_with('-'));
            let value = source[..n].parse().map_err(|_| "invalid integer literal")?;
            self.source = &source[n..];
            return Ok(ScalarOperand::Integer(value));
        }
        self.name().map(ScalarOperand::Local)
    }
}

#[derive(Debug)]
pub enum DirectiveError {
    Syntax(String),
    StandardSignature(String),
}

impl std::fmt::Display for DirectiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(message) | Self::StandardSignature(message) => f.write_str(message),
        }
    }
}

impl From<String> for DirectiveError {
    fn from(message: String) -> Self {
        Self::Syntax(message)
    }
}

impl From<&str> for DirectiveError {
    fn from(message: &str) -> Self {
        Self::Syntax(message.into())
    }
}

pub fn parse(input: &str, official_n: bool) -> Result<LocalIr, DirectiveError> {
    let mut tokens = Tokens {
        source: input,
        official_n,
    };
    let binding = tokens.name()?;
    // Destination bindings name Java locals, never the instance receiver.
    // SQL aliases and operand names are parsed separately.
    if binding == "this" {
        return Err("[NORM-UNSUPPORTED-LOCAL-IR] cannot bind the Java receiver this".into());
    }
    let accumulate = tokens.take("+=");
    if !accumulate && !tokens.take("=") {
        return Err("[NORM-UNSUPPORTED-LOCAL-IR] a local definition requires = or +=".into());
    }
    if !accumulate {
        let mut exact = tokens;
        if let Some(assignment) = decimal::parse(&binding, &mut exact)? {
            return Ok(LocalIr::Decimal(assignment));
        }
    }
    parse_operation(binding, accumulate, tokens).map_err(DirectiveError::from)
}

fn parse_operation(
    binding: String,
    accumulate: bool,
    mut tokens: Tokens<'_>,
) -> Result<LocalIr, String> {
    if let Some(source) = tokens
        .rest()
        .strip_prefix("value")
        .and_then(|tail| tail.trim_start().strip_prefix('.'))
    {
        let mut map = Tokens { source, ..tokens };
        let key = |t: &mut Tokens<'_>| match t.value()? {
            ScalarOperand::Text(text) => Ok(text),
            _ => Err("local map key must be a text literal".to_owned()),
        };
        let value = |t: &mut Tokens<'_>| match t.value()? {
            ScalarOperand::Local(name) if name == "null" => Ok(MapText::Null),
            ScalarOperand::Local(name) => Ok(MapText::Local(name)),
            ScalarOperand::Text(text) => Ok(MapText::Literal(text)),
            _ => Err("local map requires a nullable text value".to_owned()),
        };
        let operation = match map.name().ok().as_deref() {
            Some("map_empty") => {
                map.expect("(")?;
                map.expect("text")?;
                map.expect(",")?;
                map.expect("text")?;
                map.expect("?")?;
                LocalIr::LocalMapEmpty { binding }
            }
            Some("map_put") => {
                map.expect("(")?;
                let target = map.name()?;
                if target != binding {
                    return Err("local map update cannot alias to another binding".into());
                }
                map.expect(",")?;
                let key = key(&mut map)?;
                map.expect(",")?;
                LocalIr::LocalMapPut {
                    binding,
                    key,
                    value: value(&mut map)?,
                }
            }
            Some("map_get_or") => {
                map.expect("(")?;
                let source = map.name()?;
                map.expect(",")?;
                let key = key(&mut map)?;
                map.expect(",")?;
                LocalIr::LocalMapGet {
                    binding,
                    source,
                    key,
                    fallback: value(&mut map)?,
                }
            }
            _ if accumulate => {
                return Err(
                    "[NORM-UNSUPPORTED-LOCAL-IR] unknown accumulating local operation".into(),
                )
            }
            _ => return Err("[NORM-UNSUPPORTED-LOCAL-IR] unknown local operation".into()),
        };
        map.expect(")")?;
        if accumulate || !map.rest().is_empty() {
            return Err("local map requires a closed = definition".into());
        }
        return Ok(operation);
    }
    let mut union = tokens;
    if union.take("count") && union.take("distinct") && union.take("union") {
        if accumulate {
            return Err("projected union initializes its count with =".into());
        }
        let projection = |tokens: &mut Tokens<'_>| -> Result<UnionColumn, String> {
            let source = tokens.name()?;
            tokens.expect(".")?;
            let field = tokens.name()?;
            let declared_type = if tokens.take(":") {
                Some(match tokens.name()?.as_str() {
                    "number" => UnionColumnType::Number,
                    "text" => UnionColumnType::Text,
                    "bool" => UnionColumnType::Bool,
                    _ => return Err("physical union column needs number, text or bool".into()),
                })
            } else {
                None
            };
            Ok(UnionColumn {
                source,
                field,
                declared_type,
            })
        };
        let first = projection(&mut union)?;
        if !union.take(",") {
            return Err("projected union needs at least two closed branches".into());
        }
        let mut remaining = Vec::new();
        loop {
            remaining.push(projection(&mut union)?);
            if !union.take(",") {
                break;
            }
        }
        if !union.rest().is_empty() {
            return Err("projected union needs at least two closed branches".into());
        }
        return Ok(LocalIr::ProjectedUnionCount {
            binding,
            first,
            remaining,
        });
    }
    let mut range = tokens;
    if let Some(query) = relation::parse_range(&binding, accumulate, &mut range)? {
        return Ok(LocalIr::IntegerRange(query));
    }
    if tokens.take("choose") {
        if accumulate {
            return Err("member choice must initialize its binding with =".into());
        }
        tokens.expect("from")?;
        let members = tokens.name()?;
        tokens.expect("else")?;
        let empty = match tokens.value()? {
            ScalarOperand::Local(name) => MemberChoiceFallback::Local(name),
            ScalarOperand::Integer(value) => MemberChoiceFallback::Integer(value),
            ScalarOperand::Text(_) => {
                return Err("member choice requires one integer empty fallback".into())
            }
        };
        tokens.end("trailing member choice clauses")?;
        return Ok(LocalIr::MemberChoice {
            binding,
            members,
            empty,
        });
    }
    if let Some(query) = relation::parse(binding.clone(), accumulate, &mut tokens)? {
        return Ok(LocalIr::Relation(query));
    }
    if accumulate {
        return Err("[NORM-UNSUPPORTED-LOCAL-IR] unknown accumulating local operation".into());
    }
    let insert = tokens.take("insert");
    let delete = !insert && tokens.take("delete");
    if !insert && !delete && !tokens.take("update") {
        let operation = tokens.rest().chars().take(120).collect::<String>();
        let operation = if operation.is_empty() {
            String::new()
        } else {
            format!(": {operation}")
        };
        return Err(format!(
            "[NORM-UNSUPPORTED-LOCAL-IR] unknown local operation{operation}"
        ));
    }
    if insert {
        tokens.expect("into")?;
    }
    if delete {
        tokens.expect("from")?;
    }
    let table = tokens.name()?;
    let alias = if !insert && tokens.take("as") {
        tokens.name()?
    } else {
        table.clone()
    };
    let mut assignments = Vec::new();
    if !delete {
        tokens.expect(if insert { "values" } else { "set" })?;
        tokens.expect("{")?;
        let mut columns = BTreeSet::new();
        loop {
            let name = tokens.name()?;
            if !columns.insert(name.clone()) {
                return Err(format!("duplicate column {name}"));
            }
            tokens.expect(":")?;
            assignments.push((name, tokens.value()?));
            if tokens.take("}") {
                break;
            }
            tokens.expect(",")?;
        }
    }
    let operation = if insert {
        SqlOperation::Insert
    } else {
        let mut predicates = Vec::new();
        if tokens.take("where") {
            loop {
                tokens.bound(&alias, "unbound table alias in where")?;
                tokens.expect(".")?;
                let column = tokens.name()?;
                tokens.expect("==")?;
                predicates.push((column, tokens.value()?));
                if !tokens.take("and") {
                    break;
                }
            }
        }
        if delete {
            if predicates.is_empty() {
                return Err("delete requires an explicit predicate".into());
            }
            SqlOperation::Delete { predicates }
        } else {
            SqlOperation::Update { predicates }
        }
    };
    tokens.expect("returning")?;
    tokens.expect("affected_rows")?;
    tokens.expect("atomic")?;
    tokens.expect("throws")?;
    let exception = tokens.name()?;
    tokens.end("trailing input in SQL write")?;
    Ok(LocalIr::SqlWrite(SqlWrite {
        binding,
        table,
        operation,
        assignments,
        exception,
    }))
}
