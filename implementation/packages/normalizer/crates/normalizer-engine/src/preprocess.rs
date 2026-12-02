//! 预处理缺口诊断。内核遇到未闭合输入时必须明确拒绝。

pub use normalizer_ir::diagnostic::{required, SKILL};

/// A reachable execution target has neither a source/semantic definition
/// nor a legal external boundary contract. Never return a symbolic substitute.
#[cold]
#[track_caller]
pub(crate) fn out_of_source(at: &str, target: &str) -> ! {
    normalizer_feedback::raise(
        normalizer_feedback::PanicKind::NotSupport,
        "Panic: not-support; unsupported non-external call without source",
        Some(at),
        Some(target),
    )
}
