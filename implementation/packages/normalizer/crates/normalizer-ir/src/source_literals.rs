//! Narrow literal-encoding interface for source lowering. Frontends get no
//! symbolic expression constructors, normalization or execution APIs.
use crate::{carrier::AdmittedConstant, executable::ValueType};
use math::{builder, Expr, Lit};

pub use math::domains::decimal::Mode as DecimalRounding;

pub struct LiteralOperand(Expr);

impl LiteralOperand {
    pub fn admit(self, ty: ValueType) -> AdmittedConstant {
        AdmittedConstant { ty, value: self.0 }
    }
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
