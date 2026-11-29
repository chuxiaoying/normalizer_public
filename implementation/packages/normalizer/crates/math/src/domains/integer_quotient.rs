//! BF-02: truncating integer quotient on the normal completion domain.
use crate::domains::primitive::registry::{FuncKey, FuncSemantics};
use crate::{builder as b, BinOpKind, Expr, Lit, Primitive, UnaryOpKind};
use num_bigint::Sign;
use std::sync::{Arc, OnceLock};

pub const OUTPUT_NAME: &str = "QUOTIENT";

fn key() -> FuncKey {
    static KEY: OnceLock<FuncKey> = OnceLock::new();
    *KEY.get_or_init(|| {
        crate::register_func(
            "integer_quotient",
            vec![Primitive::Number, Primitive::Number],
            Some(Primitive::Number),
            FuncSemantics::pure_function().with_evaluator(Arc::new(|args| {
                let [dividend, divisor] = args else {
                    return None;
                };
                let divisor = divisor.as_integer()?;
                if divisor.sign() == Sign::NoSign {
                    return None;
                }
                let quotient = dividend.as_integer()? / divisor;
                b::lit_integer(quotient).as_lit().cloned()
            })),
        )
    })
}

pub fn is_quotient(expr: &Expr) -> bool {
    expr.as_call()
        .is_some_and(|(candidate, args)| args.len() == 2 && candidate == key())
}

/// Both operands are already evaluated integers. The language executor
/// separates division by zero before constructing this value.
pub fn on_nonzero_path(dividend: Expr, divisor: Expr) -> Expr {
    if is_exact_zero(&dividend) {
        return dividend;
    }
    if divisor
        .as_lit()
        .and_then(Lit::as_integer)
        .is_some_and(|value| value == 1.into())
    {
        return dividend;
    }
    if let Some(over) = cancel_exact_factor(&dividend, &divisor) {
        return crate::normalize(over);
    }
    quotient_call(dividend, divisor)
}

fn quotient_call(dividend: Expr, divisor: Expr) -> Expr {
    crate::normalize(b::call(key(), vec![dividend, divisor]))
}

fn is_exact_zero(expr: &Expr) -> bool {
    expr.as_lit()
        .and_then(Lit::as_integer)
        .is_some_and(|n| n.sign() == Sign::NoSign)
}

/// Recover the BF-02 value only when both acquired operands match the
/// quotient's actual operands, including the divisor used by the product.
pub(crate) fn remainder_parts(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let (BinOpKind::Sub, dividend, product) = expr.as_binop()? else {
        return None;
    };
    let (BinOpKind::Mul, a, b) = product.as_binop()? else {
        return None;
    };
    for (divisor, quotient) in [(a, b), (b, a)] {
        if is_quotient(quotient) {
            let (_, args) = quotient.as_call()?;
            if &args[0] == dividend && &args[1] == divisor {
                return Some((dividend, divisor));
            }
        }
    }
    None
}

fn unsigned_divisor_form(divisor: Expr) -> Expr {
    if let Some((UnaryOpKind::Neg, v)) = divisor.as_unary_op() {
        return unsigned_divisor_form(v.clone());
    }
    if let Some((BinOpKind::Sub, zero, v)) = divisor.as_binop() {
        if is_exact_zero(zero) {
            return unsigned_divisor_form(v.clone());
        }
    }
    if let Some(n) = divisor.as_lit().and_then(Lit::as_integer) {
        if n.sign() == Sign::Minus {
            return b::lit_integer(-n);
        }
    }
    divisor
}

// The caller establishes that both divisors are nonzero and integral.
fn multiple_of(value: &Expr, divisor: &Expr) -> bool {
    if let (Some(a), Some(d)) = (
        value.as_lit().and_then(Lit::as_integer),
        divisor.as_lit().and_then(Lit::as_integer),
    ) {
        return d.sign() != Sign::NoSign && (a % d).sign() == Sign::NoSign;
    }
    value == divisor || cancel_exact_factor(value, divisor).is_some()
}

// Reuse the defined quotient domain. This is a value identity over
// already observed operands; it does not execute either operand twice.
pub fn remainder_on_nonzero_path(dividend: Expr, divisor: Expr) -> Expr {
    // Truncation gives the same remainder under either sign of the divisor.
    let divisor = unsigned_divisor_form(divisor);
    if let (Some(a), Some(d)) = (
        dividend.as_lit().and_then(Lit::as_integer),
        divisor.as_lit().and_then(Lit::as_integer),
    ) {
        return b::lit_integer(a % d);
    }
    if is_exact_zero(&dividend)
        || divisor
            .as_lit()
            .and_then(Lit::as_integer)
            .is_some_and(|d| d == 1.into() || d == (-1).into())
    {
        return b::lit_int(0);
    }
    if multiple_of(&dividend, &divisor) {
        return b::lit_int(0);
    }
    if let Some((input, inner)) = remainder_parts(&dividend) {
        // The first remainder has magnitude below |inner|. A larger
        // outer divisor leaves it alone; a divisor of inner sees exactly
        // the original residue, with the same native sign.
        let literals = inner
            .as_lit()
            .and_then(Lit::as_integer)
            .zip(divisor.as_lit().and_then(Lit::as_integer));
        if literals.is_some_and(|(i, d)| i.magnitude() <= d.magnitude())
            || multiple_of(&divisor, inner)
        {
            return dividend;
        }
        if multiple_of(inner, &divisor) {
            return remainder_on_nonzero_path(input.clone(), divisor);
        }
    }
    let quotient = quotient_call(dividend.clone(), divisor.clone());
    crate::normalize(b::sub(dividend, b::mul(divisor, quotient)))
}

// Match an already acquired factor, never an algebraically similar
// expression or a word multiplication with its own wrap contract.
fn cancel_exact_factor(product: &Expr, divisor: &Expr) -> Option<Expr> {
    let (BinOpKind::Mul, left, right) = product.as_binop()? else {
        return None;
    };
    if left == divisor {
        return Some(right.clone());
    }
    if right == divisor {
        return Some(left.clone());
    }
    cancel_exact_factor(left, divisor)
        .map(|rest| b::mul(rest, right.clone()))
        .or_else(|| cancel_exact_factor(right, divisor).map(|rest| b::mul(left.clone(), rest)))
}
