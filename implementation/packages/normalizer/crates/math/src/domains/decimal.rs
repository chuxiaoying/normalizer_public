//! Finite exact decimals as signed integer coefficients and powers of ten.
//! Operations are distinct from fixed-width words and IEEE binary values.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use crate::domains::primitive::registry::FuncSemantics;
use crate::{builder as b, BinOpKind, Expr, Primitive};
use normalizer_feedback::Invariant as _;
use num_bigint::{BigInt, Sign};
use std::cmp::Ordering;

pub const VALUE_TAG: &str = "exact_decimal";

const LITERAL: &str = "decimal.literal";
const ROUND: &str = "decimal.round";

// This caps work for expansion, not the business value or its scale.
const MAX_RADIX_EXPANSION: u32 = 1_000_000;

fn resource_limit(detail: &'static str) -> ! {
    normalizer_feedback::capacity(format_args!("{detail}; no canonical result was produced"))
}

fn expansion_limit() -> ! {
    resource_limit("exact decimal expansion exceeded the digit budget");
}

fn check_expansion(digits: u32) {
    if digits > MAX_RADIX_EXPANSION {
        expansion_limit();
    }
}

/// Check the actual expansion budget before narrowing a count from exact arithmetic.
fn checked_rounding_expansion(digits: BigInt) -> u32 {
    if digits > BigInt::from(MAX_RADIX_EXPANSION) { raise(Unexpected, "coverage blind spot: math/src/domains/decimal.rs:34:8", None, None) }
    digits
        .try_into()
        .expect_invariant("removed places are positive and bounded by the expansion budget")
}

fn combined_scale(left: u32, right: u32) -> u32 {
    left.checked_add(right)
        .unwrap_or_else(|| resource_limit("exact decimal scale exceeds its representation"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    HalfUp,
    HalfEven,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::HalfUp => "HALF_UP",
            Self::HalfEven => "HALF_EVEN",
        }
    }
}

pub enum View<'a> {
    Literal(BigInt, u32),
    Round(&'a Expr, &'a Expr, Mode),
}

pub fn view(expr: &Expr) -> Option<View<'_>> {
    let (key, args) = expr.as_call()?;
    let natural = |expr: &Expr| expr.as_lit()?.as_integer()?.try_into().ok();
    match (crate::func_name(key).as_str(), args) {
        (LITERAL, [value, scale]) => Some(View::Literal(
            value.as_lit()?.as_integer()?,
            natural(scale)?,
        )),
        (ROUND, [value, scale, mode]) => {
            let Some(crate::Lit::Str(mode)) = mode.as_lit() else {
                normalizer_feedback::unreachable!(
                    "decimal round intrinsic must carry a literal rounding mode"
                );
            };
            Some(View::Round(
                value,
                scale,
                match mode.as_str() {
                    "HALF_UP" => Mode::HalfUp,
                    "HALF_EVEN" => Mode::HalfEven,
                    _ => normalizer_feedback::unreachable!(
                        "decimal round intrinsic must carry an admitted rounding mode"
                    ),
                },
            ))
        }
        _ => None,
    }
}

pub fn is_decimal(expr: &Expr) -> bool {
    view(expr).is_some()
}

fn apply(name: &str, args: Vec<Expr>, types: Vec<Primitive>) -> Expr {
    let key = crate::register_func(
        name,
        types,
        Some(Primitive::Composite),
        FuncSemantics::pure_function(),
    );
    b::call(key, args)
}

pub fn literal(mut value: BigInt, mut scale: u32) -> Expr {
    // Canonicalize before a value enters CASE, equality or arithmetic. There
    // is one business number, not separate integer and decimal zero/one.
    if value.sign() == Sign::NoSign {
        return b::lit_int(0);
    }
    if scale != 0 {
        let trailing = value
            .to_str_radix(10)
            .bytes()
            .rev()
            .take(scale as usize)
            .take_while(|&b| b == b'0')
            .count() as u32;
        if trailing != 0 {
            value /= BigInt::from(10).pow(trailing);
            scale -= trailing;
        }
    }
    if scale == 0 {
        return b::lit_integer(value);
    }
    apply(
        LITERAL,
        vec![b::lit_integer(value), b::lit_int(i64::from(scale))],
        vec![Primitive::Number, Primitive::Number],
    )
}

// Native Java spellings supply exact digits rather than a machine float.
pub fn from_radix_digits(digits: &str, radix: u32, power: i32) -> Option<Expr> {
    let coefficient = BigInt::parse_bytes(digits.as_bytes(), radix)?;
    let scale = power.unsigned_abs();
    check_expansion(scale);
    Some(if power >= 0 {
        let base = if radix == 16 { 2 } else { 10 };
        literal(coefficient * BigInt::from(base).pow(scale), 0)
    } else if radix == 16 {
        // 2^-n = 5^n / 10^n; no intermediate rounding.
        literal(coefficient * BigInt::from(5).pow(scale), scale)
    } else {
        literal(coefficient, scale)
    })
}

fn coefficient(expr: &Expr) -> Option<(BigInt, u32)> {
    if let Some(View::Literal(value, scale)) = view(expr) {
        Some((value, scale))
    } else {
        Some((expr.as_lit()?.as_integer()?, 0))
    }
}

/// Divide two acquired decimal literals when their exact quotient terminates.
pub fn divide_literals(left: &Expr, right: &Expr) -> Result<Expr, &'static str> {
    let (mut numerator, left_scale) =
        coefficient(left).ok_or("decimal division needs an acquired exact dividend on each path")?;
    let (divisor, right_scale) =
        coefficient(right).ok_or("decimal division needs an acquired exact divisor on each path")?;
    if divisor.sign() == Sign::NoSign { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/decimal.rs:168:39", None, None) }
    if numerator.sign() == Sign::NoSign { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/decimal.rs:171:41", None, None) }
    if divisor.sign() == Sign::Minus { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/decimal.rs:174:38", None, None) }
    let mut denominator = BigInt::from(divisor.magnitude().clone());

    fn count_factors(denominator: &mut BigInt, prime: u32) -> u32 {
        let mut count = 0;
        while (&*denominator % prime).sign() == Sign::NoSign {
            *denominator /= prime;
            count += 1;
            check_expansion(count);
        }
        count
    }

    let twos = count_factors(&mut denominator, 2);
    let fives = count_factors(&mut denominator, 5);
    // All other factors must cancel against the unscaled dividend.
    if (&numerator % &denominator).sign() != Sign::NoSign { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/decimal.rs:192:59", None, None) }
    numerator /= denominator;

    let scale = twos.max(fives);
    numerator *= BigInt::from(2).pow(scale - twos) * BigInt::from(5).pow(scale - fives);
    let scale = i64::from(scale) + i64::from(left_scale) - i64::from(right_scale);
    if scale < 0 { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/decimal.rs:200:18", None, None) }
    let scale = scale
        .try_into()
        .unwrap_or_else(|_| resource_limit("exact decimal scale exceeds its representation"));
    Ok(literal(numerator, scale))
}

pub fn to_saturated_integer_literal(expr: &Expr, min: i64, max: i64) -> Option<Expr> {
    let (value, scale) = coefficient(expr)?;
    check_expansion(scale);
    let whole = value / BigInt::from(10).pow(scale);
    Some(b::lit_integer(whole.clamp(BigInt::from(min), BigInt::from(max))))
}

/// Lower integral lattice endpoint for a literal that is actually fractional.
pub(crate) fn fractional_floor(expr: &Expr) -> Option<BigInt> {
    let View::Literal(value, scale) = view(expr)? else {
        return None;
    };
    check_expansion(scale);
    let unit = BigInt::from(10).pow(scale);
    let truncated = &value / &unit;
    // Canonical decimal literals have a nonzero fractional remainder.
    if value.sign() == Sign::Minus {
        Some(truncated - 1)
    } else {
        Some(truncated)
    }
}

pub fn negate(value: Expr) -> Expr {
    if let Some((value, scale)) = coefficient(&value) {
        literal(-value, scale)
    } else {
        b::neg(value)
    }
}

/// Operators admitted in the exact decimal domain. In particular, a generic
/// logical, bitwise or division operator cannot reach decimal folding.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Operator {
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

impl Operator {
    pub fn binop(self) -> BinOpKind {
        use Operator::*;
        match self {
            Add => BinOpKind::Add,
            Sub => BinOpKind::Sub,
            Mul => BinOpKind::Mul,
            Eq => BinOpKind::Eq,
            Ne => BinOpKind::Ne,
            Lt => BinOpKind::Lt,
            Le => BinOpKind::Le,
            Gt => BinOpKind::Gt,
            Ge => BinOpKind::Ge,
        }
    }
}

fn align_coefficients(left: &BigInt, s: u32, right: &BigInt, t: u32) -> (BigInt, BigInt) {
    let scale = s.max(t);
    check_expansion(scale - s.min(t));
    (
        left * BigInt::from(10).pow(scale - s),
        right * BigInt::from(10).pow(scale - t),
    )
}

pub(crate) fn compare_literals(left: &Expr, right: &Expr) -> Option<Ordering> {
    let (a, s) = coefficient(left)?;
    let (b, t) = coefficient(right)?;
    let (left, right) = align_coefficients(&a, s, &b, t);
    Some(left.cmp(&right))
}

pub fn binary(op: Operator, left: Expr, right: Expr) -> Expr {
    use Operator::*;
    // The simulator evaluates both operands before reaching this pure rule;
    // neither a previously recorded effect nor an exceptional path is erased.
    if op == Sub && left == right {
        return b::lit_int(0);
    }
    if let (Some((a, s)), Some((b, t))) = (coefficient(&left), coefficient(&right)) {
        let scale = s.max(t);
        let align = || align_coefficients(&a, s, &b, t);
        let compare = || {
            let (left, right) = align();
            left.cmp(&right)
        };
        return match op {
            Add => {
                let (a, b) = align();
                literal(a + b, scale)
            }
            Sub => {
                let (a, b) = align();
                literal(a - b, scale)
            }
            Mul => literal(&a * &b, combined_scale(s, t)),
            Eq => b::lit_bool(compare() == Ordering::Equal),
            Ne => b::lit_bool(compare() != Ordering::Equal),
            Lt => b::lit_bool(compare() == Ordering::Less),
            Le => b::lit_bool(compare() != Ordering::Greater),
            Gt => b::lit_bool(compare() == Ordering::Greater),
            Ge => b::lit_bool(compare() != Ordering::Less),
        };
    }
    b::binop_public(op.binop(), left, right)
}

pub fn multiply(a: Expr, b: Expr) -> Expr {
    binary(Operator::Mul, a, b)
}

/// Round a declared exact decimal with an already evaluated integer scale.
/// Negative scales round to tens, hundreds, and so on.
pub fn round_at(value: Expr, scale: Expr, mode: Mode) -> Expr {
    if let (Some((coefficient, digits)), Some(scale)) = (
        coefficient(&value),
        scale.as_lit().and_then(crate::Lit::as_integer),
    ) {
        let digits_value = BigInt::from(digits);
        if scale >= digits_value || coefficient.sign() == Sign::NoSign {
            return literal(coefficient, digits);
        }
        let removed = digits_value - &scale;
        let coefficient_digits = BigInt::from(coefficient.magnitude().to_str_radix(10).len());
        if removed > coefficient_digits {
            return b::lit_int(0);
        }
        let removed = checked_rounding_expansion(removed);
        let divisor = BigInt::from(10).pow(removed);
        let negative = coefficient.sign() == Sign::Minus;
        let absolute = if negative { -coefficient } else { coefficient };
        let (mut quotient, remainder) = (&absolute / &divisor, &absolute % &divisor);
        let midpoint = (remainder * BigInt::from(2)).cmp(&divisor);
        if midpoint == Ordering::Greater
            || midpoint == Ordering::Equal
                && (matches!(mode, Mode::HalfUp) || &quotient % 2 == BigInt::from(1))
        {
            quotient += 1;
        }
        if negative {
            quotient = -quotient;
        }
        if scale.sign() == Sign::Minus {
            let zeros = removed - digits;
            return b::lit_integer(quotient * BigInt::from(10).pow(zeros));
        }
        let scale: u32 = scale
            .try_into()
            .expect_invariant("scale is nonnegative and smaller than the literal precision");
        return literal(quotient, scale);
    }
    apply(
        ROUND,
        vec![value, scale, b::lit_str(mode.name())],
        vec![Primitive::Composite, Primitive::Number, Primitive::String],
    )
}

/// Render a canonical fractional atom returned by `view`.
/// Integral and zero values are ordinary integer expressions.
pub fn display_literal(value: BigInt, scale: u32) -> String {
    let negative = value.sign() == Sign::Minus;
    let mut digits = value.magnitude().to_string();
    let width = scale as usize;
    if digits.len() <= width {
        check_expansion(scale);
        digits.insert_str(0, &"0".repeat(width + 1 - digits.len()));
    }
    digits.insert(digits.len() - width, '.');
    if negative {
        digits.insert(0, '-');
    }
    digits
}

/// Native TypeScript notation for an exact finite decimal.
pub(crate) fn text_literal(expr: &Expr) -> Option<String> {
    let (value, scale) = coefficient(expr)?;
    let digits = value.magnitude().to_string();
    let exponent = i64::try_from(digits.len()).ok()? - i64::from(scale) - 1;
    if { normalizer_feedback::expect_condition((-6..21).contains(&exponent), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/decimal.rs:399:8"); true } {
        return Some(if scale == 0 {
            value.to_string()
        } else {
            display_literal(value, scale)
        });
    }
    let mut significand = digits.trim_end_matches('0').to_owned();
    if significand.len() > 1 { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/decimal.rs:407:30", None, None) }
    let sign = if value.sign() == Sign::Minus { "-" } else { "" };
    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/domains/decimal.rs:411:5", None, None)
}
