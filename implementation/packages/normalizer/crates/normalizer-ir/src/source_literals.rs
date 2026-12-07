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
            None => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:20:21", None, None),
        }
    }
}

fn exact_native_display(value: &Expr, single: bool) -> Option<String> {
    use math::domains::decimal::{display_literal, view, View};
    use num_bigint::BigInt;

    let (coefficient, scale) = if let Some(View::Literal(coefficient, scale)) = view(value) {
        (coefficient, scale)
    } else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:31:12", None, None)
    };
    let digits = coefficient.to_str_radix(10);
    if digits == "0" {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:35:22", None, None)
    }

    // For normal IEEE values the half-ULP is at most 2^-p times the
    // magnitude. With at most 6 (binary32) or 15 (binary64) significant
    // digits, even the nearest finer decimal grid at a decade boundary
    // puts any other equally short or shorter decimal outside that interval.
    let (precision, max_digits, min_exponent, max_exponent) = if single {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:43:73", None, None)
    } else {
        (53, 15, -1022, 1023)
    };
    let significant = digits.trim_end_matches('0');
    if significant.len() > max_digits {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:49:39", None, None)
    }
    let divisor = BigInt::from(5).pow(scale);
    if &coefficient % &divisor != BigInt::from(0) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:53:51", None, None)
    }
    let binary = coefficient.clone() / divisor;
    let exponent = i64::try_from(binary.bits()).ok()? - 1 - i64::from(scale);
    let width = binary.bits() - binary.trailing_zeros()?;
    if ({
        normalizer_feedback::expect_condition(width > precision, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:59:8");
        false
    }) || ({
        normalizer_feedback::expect_condition(!(min_exponent..=max_exponent).contains(&exponent), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:59:29");
        false
    }) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:59:80", None, None)
    }

    // With that proof, both a float and its exact widening use the same
    // selected decimal. Java changes notation at decimal exponents -3 and 7.
    let exponent = i64::try_from(digits.len()).ok()? - 1 - i64::from(scale);
    if !(-3..7).contains(&exponent) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:66:37", None, None)
    }
    if scale == 0 {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-ir/src/source_literals.rs:71:19", None, None)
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
