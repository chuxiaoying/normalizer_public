//! Registered primitive operations identify their closed signatures and supported laws.
//! A Call carries the key returned by registration, not a host method name.

use crate::expr::Lit;
use normalizer_feedback::Invariant as _;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// Func 身份凭证。字段私有，无 public 构造函数。
///
/// 只能通过 `register_func()` 获得。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FuncKey(u32);

#[derive(Clone, Default)]
pub(crate) struct FuncSemantics {
    /// If an argument at a declared trigger position is null, the
    /// registered value operation can return this known result.
    pub null_behavior: Option<NullBehavior>,

    /// Optional exact evaluator for literal operands. Returning None keeps
    /// the call for the other normalization rules.
    pub evaluator: Option<fn(&[Lit]) -> Option<Lit>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NullBehavior {
    /// 哪些参数位置触发（通常是 [0]，即第一个参数）
    pub trigger_positions: Vec<usize>,
    /// 触发时的结果（常量）
    pub result: crate::expr::Lit,
}

impl FuncSemantics {
    /// Registered math calls are value operations. Environmental reads and
    /// actions are acquired by execution and never registered as evaluators.
    pub(crate) fn pure_function() -> Self {
        Self::default()
    }

    /// 组合已有语义 + null_behavior（链式构造，保留原有语义）
    pub(crate) fn with_null_behavior(
        mut self,
        trigger_positions: Vec<usize>,
        result: crate::expr::Lit,
    ) -> Self {
        self.null_behavior = Some(NullBehavior {
            trigger_positions,
            result,
        });
        self
    }

    /// 组合已有语义 + evaluator（链式构造）
    pub(crate) fn with_evaluator(mut self, evaluator: fn(&[Lit]) -> Option<Lit>) -> Self {
        self.evaluator = Some(evaluator);
        self
    }
}

/// A registered value operation has a closed primitive signature. Java
/// classes and generic host types do not serve as operand domains here.
#[derive(Clone)]
pub(crate) struct FuncEntry {
    pub name: String,
    param_types: Vec<crate::primitive_enum::Primitive>,
    pub return_type: Option<crate::primitive_enum::Primitive>,
    pub semantics: FuncSemantics,
}

/// 全局 Func 注册表。
struct FuncRegistry {
    entries: Vec<FuncEntry>,
    /// (name, param_types) → FuncKey，用于幂等
    /// 参数类型列表参与身份（同名不同类型视为不同 Func）
    name_arity_index: HashMap<(String, Vec<crate::primitive_enum::Primitive>), FuncKey>,
}

impl FuncRegistry {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            name_arity_index: HashMap::new(),
        }
    }

    fn entry(&self, key: FuncKey) -> &FuncEntry {
        self.entries
            .get(key.0 as usize)
            .expect_invariant("primitive operation key must address its registering entry")
    }

    fn existing_key(
        &self,
        signature: &(String, Vec<crate::primitive_enum::Primitive>),
        return_type: Option<crate::Primitive>,
        semantics: &FuncSemantics,
    ) -> Option<FuncKey> {
        let &key = self.name_arity_index.get(signature)?;
        verify_repeated_contract(self.entry(key), return_type, semantics);
        Some(key)
    }
}

fn registry() -> &'static RwLock<FuncRegistry> {
    static REG: OnceLock<RwLock<FuncRegistry>> = OnceLock::new();
    REG.get_or_init(|| RwLock::new(FuncRegistry::new()))
}

fn verify_repeated_contract(
    entry: &FuncEntry,
    return_type: Option<crate::Primitive>,
    semantics: &FuncSemantics,
) {
    // Evaluator-bearing builtins each register exactly once through their own
    // OnceLock. An evaluator on either side of a repeated signature means
    // two declarations collided, not a supported dynamic registration.
    normalizer_feedback::assert_invariant!(
        (if (entry.return_type == return_type) { true } else { normalizer_feedback::unexpected("coverage blind spot: math/src/domains/primitive/registry.rs:119:9") })
            && (if (entry.semantics.null_behavior == semantics.null_behavior) { true } else { normalizer_feedback::unexpected("coverage blind spot: math/src/domains/primitive/registry.rs:120:16") })
            && (if (entry.semantics.evaluator.is_none()) { true } else { normalizer_feedback::unexpected("coverage blind spot: math/src/domains/primitive/registry.rs:121:16") })
            && (if (semantics.evaluator.is_none()) { true } else { normalizer_feedback::unexpected("coverage blind spot: math/src/domains/primitive/registry.rs:122:16") }),
        "[NORM-INVARIANT] conflicting contracts for canonical operation {}",
        entry.name
    );
}

/// 注册有明确值合同的原生运算。
///
/// A repeated name and typed signature must reuse exactly the same contract.
/// Evaluator-bearing registrations should be shared by their declaring
/// operation, not created afresh by unrelated callers.
pub(crate) fn register_func(
    name: &str,
    param_types: Vec<crate::primitive_enum::Primitive>,
    return_type: Option<crate::primitive_enum::Primitive>,
    semantics: FuncSemantics,
) -> FuncKey {
    let key_hint = (name.to_string(), param_types.clone());
    let reg = registry();
    // Lookup and insertion share one lock. Each formal CLI request owns
    // its own process; there is no distinct concurrent-first-registration path.
    let mut writer = reg.write().unwrap_invariant();
    if let Some(key) = writer.existing_key(&key_hint, return_type, &semantics) {
        return key;
    }
    let key = FuncKey(u32::try_from(writer.entries.len()).unwrap_or_else(|_| {
        normalizer_feedback::capacity("primitive contract registry exhausted")
    }));
    writer.entries.push(FuncEntry {
        name: name.to_owned(),
        param_types,
        return_type,
        semantics,
    });
    writer.name_arity_index.insert(key_hint, key);
    key
}

/// 查询 FuncKey 对应的函数名（用于 Display）。
pub fn func_name(key: FuncKey) -> String {
    let r = registry().read().unwrap_invariant();
    r.entry(key).name.clone()
}

/// 查询 FuncKey 对应的返回类型（None = Pending / Void）。
pub(crate) fn func_return_type(key: FuncKey) -> Option<crate::primitive_enum::Primitive> {
    let r = registry().read().unwrap_invariant();
    r.entry(key).return_type
}

/// 查询 FuncKey 对应的 semantics。
pub(crate) fn func_semantics(key: FuncKey) -> FuncSemantics {
    let r = registry().read().unwrap_invariant();
    r.entry(key).semantics.clone()
}

pub(crate) fn func_signature(
    key: FuncKey,
) -> (String, Vec<crate::Primitive>, Option<crate::Primitive>) {
    let registry = registry().read().unwrap_invariant();
    let entry = registry.entry(key);
    (
        entry.name.clone(),
        entry.param_types.clone(),
        entry.return_type,
    )
}
