//! Typed normal and exceptional views of the same external occurrence.
use super::{values, Ty};
use math::{builder as b, domains::completion, Expr};
use normalizer_feedback::Invariant as _;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PortSpec {
    pub returns: Ty,
    pub exceptions: BTreeSet<String>,
}
impl PortSpec {
    pub fn throwing(&self) -> bool {
        !self.exceptions.is_empty()
    }
    pub fn normal_condition(&self, response: &Expr) -> Expr {
        math::normalize(b::not(
            self.exceptions
                .iter()
                .fold(b::lit_bool(false), |condition, class| {
                    b::or(condition, completion::is_throw(response.clone(), class))
                }),
        ))
    }
    /// A settled await and a possibly throwing source call share the tagged
    /// completion projection. Unit has no value to extract.
    pub(super) fn tagged_value(&self, response: &Expr) -> super::Result<Expr> {
        if self.returns == Ty::Unit {
            return Ok(b::lit_null());
        }
        if self.returns == Ty::Decimal {
            return Ok(completion::decimal_value(response.clone()));
        }
        Ok(completion::value(
            response.clone(),
            values::primitive_value(&self.returns)?,
        ))
    }
    pub fn normal_value(&self, response: &Expr) -> Expr {
        if self.returns != Ty::Unit && !self.throwing() {
            return response.clone();
        }
        self.tagged_value(response)
            .expect_invariant("certified closed response type")
    }
    pub(super) fn is_normal_value(&self, value: &Expr, response: &Expr) -> bool {
        value == &self.normal_value(response)
            || self
                .tagged_value(response)
                .as_ref()
                .is_ok_and(|v| v == value)
    }
    pub fn throw_variants(&self, response: &Expr) -> Vec<(String, Expr)> {
        self.exceptions
            .iter()
            .map(|class| (class.clone(), completion::is_throw(response.clone(), class)))
            .collect()
    }
}
