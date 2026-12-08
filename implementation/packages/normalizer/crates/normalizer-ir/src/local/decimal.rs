//! Exact decimal source syntax, without inference from IEEE binary carriers.
use super::{DirectiveError, ScalarOperand, Tokens};
use num_bigint::BigInt;

#[derive(Clone, Debug, PartialEq)]
pub struct Assignment {
    pub binding: String,
    pub value: Decimal,
    pub round: Option<(Scale, Mode)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Scale {
    Literal(BigInt),
    Local(String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    HalfUp,
    HalfEven,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Decimal {
    Local(String),
    Literal { coefficient: BigInt, scale: usize },
    Product(Vec<Decimal>),
}

fn decimal(t: &mut Tokens<'_>) -> Result<Decimal, String> {
    let input = t.rest();
    if !input.starts_with(|c: char| c == '-' || c.is_ascii_digit()) {
        return Ok(Decimal::Local(t.name()?));
    }
    let sign = usize::from(input.starts_with('-'));
    let whole_end = sign + input[sign..].bytes().take_while(u8::is_ascii_digit).count();
    if sign == whole_end {
        return Err("decimal requires digits".into());
    }
    let fraction = input[whole_end..]
        .strip_prefix('.')
        .map(|tail| tail.bytes().take_while(u8::is_ascii_digit).count());
    let (scale, end) = match fraction {
        None => (0, whole_end),
        Some(0) => return Err("decimal requires digits after the point".into()),
        Some(digits) => (digits, whole_end + digits + 1),
    };
    let digits = input[..end].replace('.', "");
    let coefficient = digits.parse().map_err(|_| "invalid decimal literal")?;
    t.source = &input[end..];
    Ok(Decimal::Literal { coefficient, scale })
}

pub(super) fn parse(
    binding: &str,
    t: &mut Tokens<'_>,
) -> Result<Option<Assignment>, DirectiveError> {
    let mut prefix = *t;
    if prefix.take("N") && prefix.take(".") && prefix.take("round") && prefix.take("(") {
        if !t.official_n {
            return Err("N.round does not bind to the official N namespace".into());
        }
        *t = prefix;
        let first = decimal(t)?;
        let value = if t.take("*") {
            let mut factors = vec![first, decimal(t)?];
            while t.take("*") {
                factors.push(decimal(t)?);
            }
            Decimal::Product(factors)
        } else {
            first
        };
        t.expect(",")?;
        let signature = |detail: &str| {
            DirectiveError::StandardSignature(format!(
                "N.round requires an integer scale and an explicit N midpoint mode: {detail}"
            ))
        };
        let scale = match t.value()? {
            ScalarOperand::Integer(value) => Scale::Literal(value),
            ScalarOperand::Local(name) => Scale::Local(name),
            ScalarOperand::Text(_) => return Err(signature("scale is text")),
        };
        if !t.take(",") {
            return Err(signature("rounding mode is missing"));
        }
        if !t.take("N") || !t.take(".") {
            return Err(signature("mode must be qualified by N"));
        }
        let mode_name = t.name().map_err(|error| signature(&error))?;
        let mode = match mode_name.as_str() {
            "HALF_UP" => Mode::HalfUp,
            "HALF_EVEN" => Mode::HalfEven,
            _ => return Err(signature(&format!("unsupported mode N.{mode_name}"))),
        };
        t.expect(")")?;
        t.end("trailing decimal round input")?;
        return Ok(Some(Assignment {
            binding: binding.into(),
            value,
            round: Some((scale, mode)),
        }));
    }
    let mut value = *t;
    let parsed = match decimal(&mut value) {
        Ok(parsed) => parsed,
        Err(_) => return Ok(None),
    };
    if !value.rest().is_empty() {
        return Ok(None);
    }
    *t = value;
    Ok(Some(Assignment {
        binding: binding.into(),
        value: parsed,
        round: None,
    }))
}
