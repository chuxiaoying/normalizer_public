//! Narrow literal-encoding interface for source lowering. Frontends get no
//! symbolic expression constructors, normalization or execution APIs.
use crate::{
    carrier::{AdmittedConstant, Node},
    executable::ValueType,
};
use math::{builder, Expr, Lit};

pub use math::domains::decimal::Mode as DecimalRounding;

pub struct LiteralOperand(Expr);

impl LiteralOperand {
    pub fn admit(self, ty: ValueType) -> AdmittedConstant {
        AdmittedConstant { ty, value: self.0 }
    }

    pub fn admit_native_decimal(self, single: bool) -> Node {
        let display = exact_native_display(&self.0, single);
        let exact = self.admit(ValueType::Decimal);
        match display {
            Some(display) => Node::DisplayedDecimalLiteral { exact, display },
            None => Node::Const(exact),
        }
    }
}

fn exact_native_display(value: &Expr, single: bool) -> Option<String> {
    use math::domains::decimal::{display_literal, view, View};
    use num_bigint::{BigInt, Sign};

    let (coefficient, scale) = if let Some(View::Literal(coefficient, scale)) = view(value) {
        (coefficient, scale)
    } else {
        // Exact business arithmetic may have reduced a whole native
        // decimal to an integer; its source display still has a .0.
        (value.as_lit()?.as_integer()?, 0)
    };
    normalizer_feedback::assert_invariant!(
        coefficient.sign() != Sign::Minus,
        "the native decimal token is unsigned; negation is an executable node"
    );
    let digits = coefficient.to_str_radix(10);
    if digits == "0" {
        return Some("0.0".into());
    }

    // For normal IEEE values the half-ULP is at most 2^-p times the
    // magnitude. With at most 6 (binary32) or 15 (binary64) significant
    // digits, even the nearest finer decimal grid at a decade boundary
    // puts any other equally short or shorter decimal outside that interval.
    let (precision, max_digits) = if single { (24, 6) } else { (53, 15) };
    let significant = digits.trim_end_matches('0');
    if significant.len() > max_digits {
        return None;
    }
    let divisor = BigInt::from(5).pow(scale);
    if &coefficient % &divisor != BigInt::from(0) {
        return None;
    }
    let binary = coefficient.clone() / divisor;
    let width = binary.bits() - binary.trailing_zeros()?;
    if width > precision {
        return None;
    }
    // The accepted subset is normal without a second exponent check.
    // After discarding decimal trailing zeroes, a fractional value's
    // coefficient is divisible by 5^scale. At 6 or 15 decimal digits that
    // bounds the remaining scale to 8 or 21. For integral values, each
    // trailing zero adds a factor of five to the odd part. The width check
    // bounds their count to 10 or 22, far below the host exponent limit.

    // With that proof, both a float and its exact widening use the same
    // selected decimal. Java changes notation at decimal exponents -3 and 7.
    let exponent = i64::try_from(digits.len()).ok()? - 1 - i64::from(scale);
    if !(-3..7).contains(&exponent) {
        let (head, rest) = significant.split_at(1);
        let fraction = if rest.is_empty() { "0" } else { rest };
        return Some(format!("{head}.{fraction}E{exponent}"));
    }
    if scale == 0 {
        return Some(format!("{coefficient}.0"));
    }
    Some(display_literal(coefficient, scale))
}

pub fn lit_int(value: i64) -> LiteralOperand {
    LiteralOperand(builder::lit_int(value))
}
pub fn lit_bool(value: bool) -> LiteralOperand {
    LiteralOperand(builder::lit_bool(value))
}
pub fn lit_str(value: &str) -> LiteralOperand {
    LiteralOperand(builder::lit_str(value))
}
pub fn interned_text(units: Vec<u16>) -> LiteralOperand {
    LiteralOperand(builder::lit(Lit::InternedText(units)))
}
pub fn lit_null() -> LiteralOperand {
    LiteralOperand(builder::lit_null())
}
pub fn text_units(value: Vec<u16>) -> LiteralOperand {
    LiteralOperand(builder::lit(Lit::from_text_units(value)))
}
pub fn from_radix_digits(digits: &str, radix: u32, power: i32) -> Option<LiteralOperand> {
    math::domains::decimal::from_radix_digits(digits, radix, power).map(LiteralOperand)
}

pub fn integral_from_radix_digits(digits: &str, radix: u32, power: i32) -> Option<LiteralOperand> {
    from_radix_digits(digits, radix, power)
        .filter(|operand| matches!(operand.0.as_lit(), Some(Lit::Int(_) | Lit::BigInt(_))))
}
