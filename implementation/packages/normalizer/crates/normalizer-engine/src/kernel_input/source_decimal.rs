//! Typed lowering of explicitly declared exact decimal source operations.
use super::*;
use math::domains::decimal as number;
use normalizer_ir::local::decimal::{Assignment, Decimal, Mode, Scale};

fn decimal(expr: &Decimal, env: &Env) -> Result<Expr> {
    match expr {
        Decimal::Local(name) => {
            let value = env
                .get(name)
                .ok_or_else(|| fail("decimal operand is not bound"))?;
            need(
                value.ty() == Ty::Decimal,
                "decimal operand must have the exact decimal carrier",
            )?;
            value.scalar()
        }
        Decimal::Literal { coefficient, scale } => {
            let scale = u32::try_from(*scale).unwrap_or_else(|_| {
                normalizer_feedback::capacity(
                    "exact decimal literal exceeds the scale representation",
                )
            });
            Ok(number::literal(coefficient.clone(), scale))
        }
        Decimal::Product(factors) => {
            if factors.len() > 32 {
                normalizer_feedback::capacity("decimal product exceeds its factor budget");
            }
            let mut factors = factors.iter().map(|value| decimal(value, env));
            let initial = factors
                .next()
                .ok_or_else(|| fail("decimal product requires at least one factor"))??;
            factors.try_fold(initial, |product, value| {
                Ok(number::multiply(product, value?))
            })
        }
    }
}

impl Engine<'_> {
    pub(super) fn execute_exact_decimal(&mut self, op: &Assignment, env: &mut Env) -> Result<()> {
        let value = decimal(&op.value, env)?;
        let value = match &op.round {
            None => value,
            Some((scale, source)) => {
                let mode = match source {
                    Mode::HalfUp => number::Mode::HalfUp,
                    Mode::HalfEven => number::Mode::HalfEven,
                };
                let scale = match scale {
                    Scale::Literal(number) => b::lit_integer(number.clone()),
                    Scale::Local(name) => {
                        let bound = env
                            .get(name)
                            .ok_or_else(|| fail("N.round scale has no acquired binding"))?;
                        need(
                            bound.ty() == Ty::Integer,
                            "N.round scale requires an integer binding",
                        )?;
                        bound.scalar()?
                    }
                };
                number::round_at(value, scale, mode)
            }
        };
        let value = Value::Term(Ty::Decimal, value);
        if ({ normalizer_feedback::expect_condition(self.preserve_exited_slots(&self.realtime_completion), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_decimal.rs:55:12"); false }) && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_decimal.rs:55:69", None, None) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_decimal.rs:55:99", None, None) }
        env.insert(op.binding.clone(), value);
        Ok(())
    }
}
