//! 预处理缺口诊断。内核遇到未闭合输入时必须明确拒绝。

pub use normalizer_ir::diagnostic::{required, SKILL};

/// Expected analysis abort; it is not a Rust engine fault or a source-language throw.
#[derive(Debug)]
pub struct AnalysisAbort {
    pub location: String,
    pub target: String,
}

/// A reachable execution target has neither a source/semantic definition
/// nor a legal external boundary contract. Never return a symbolic substitute.
#[cold]
#[track_caller]
pub(crate) fn out_of_source(at: &str, target: &str) -> ! {
    std::panic::panic_any(AnalysisAbort {
        location: at.to_owned(),
        target: target.to_owned(),
    })
}
