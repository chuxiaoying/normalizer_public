//! 化简入口 —— `normalize(expr) → expr` 是唯一对外 API。
//!
//! ## 设计
//!
//! - `normalize` 是单一入口
//! - 内部采用 **rebuild-with-children** 模式：先递归化简子表达式，再用原节点的身份/运算符 rebuild，再对自身做本地化简
//! - 不动点迭代：重复化简直到表达式不变；预算耗尽明确失败，不返回未完成结果
//! - 规则集私有，从 pub 面不可见
//!
//! ## 扩展规则
//!
//! 新增规则 = 修改本模块。外部无法注入规则（杜绝"散落的化简规则"）。

use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_feedback::Invariant as _;
mod arithmetic;
pub use arithmetic::fold_allocated_reference_comparison;
mod binop_casewhen;
mod boolean;
pub use boolean::compact_total_input_boolean_value;
mod boolean_casewhen;
mod boolean_domains;
mod casewhen;
pub use casewhen::factor_acquired_array_total;
mod constant;
pub(crate) mod constraint;
mod decimal_ac;
mod integer_ac;
pub use integer_ac::cancel_acquired_integer_difference;
mod integer_equations;
pub(crate) mod integer_ranges;

/// Canonicalize a terminal guard and discard a proven empty Boolean domain.
pub fn canonical_terminal_guard(value: Expr) -> Expr {
    let value = normalize(value);
    let value = run_with_budget(|| {
        Ok(boolean_domains::canonical_closed_guard(&value).unwrap_or_else(|| value.clone()))
    })
    .unwrap_or(value);
    crate::domains::completion::factor_terminal_tag_guard(&value).unwrap_or(value)
}

/// Choose the closed Boolean CASE representative in its published domain.
/// Only total inputs and already acquired values participate in the proof.
pub fn canonicalize_boolean_case_in_domain(
    value: Expr,
    domain: &Expr,
    projected_inputs: Option<&dyn crate::SortContext>,
) -> Expr {
    let full_domain = domain.as_bool() == Some(true);
    if value.as_case_when().is_none() || (full_domain && projected_inputs.is_none()) {
        return value;
    }
    let ctx = projected_inputs.unwrap_or(&crate::DefaultSortContext);
    run_with_budget(|| {
        Ok(boolean_domains::simplify(
            &value,
            ctx,
            (!full_domain).then_some(domain),
            projected_inputs.is_some(),
        ).unwrap_or(value))
    })
    .unwrap_or_else(|error| normalizer_feedback::capacity(error))
}

mod logical_chain;
mod rebuild;
pub(crate) mod relation;
use crate::expr::{Expr, ExprKind};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::time::Instant;

thread_local! {
    static DEFAULT_NORMALIZE_CACHE: RefCell<HashMap<Expr, Expr>> = RefCell::new(HashMap::new());
    static DEFAULT_SIMPLIFY_ONCE_CACHE: RefCell<HashMap<Expr, Expr>> = RefCell::new(HashMap::new());
}

/// 最大迭代轮数（不动点保护）。
const MAX_ITERATIONS: usize = 100;
const DEFAULT_MAX_PROOF_NODES: usize = 32_768;

static NORMALIZE_CACHE_HITS: AtomicU64 = AtomicU64::new(0);
static NORMALIZE_CACHE_MISSES: AtomicU64 = AtomicU64::new(0);
static NORMALIZE_MEMO_HITS: AtomicU64 = AtomicU64::new(0);
static NORMALIZE_MEMO_MISSES: AtomicU64 = AtomicU64::new(0);
static NORMALIZE_SIMPLIFY_ONCE_CACHE_HITS: AtomicU64 = AtomicU64::new(0);
static NORMALIZE_SIMPLIFY_ONCE_CACHE_MISSES: AtomicU64 = AtomicU64::new(0);

/// Exhaustion that must be reported at the root. The optional proof meter
/// cannot produce this error; skipped proofs do not make a canonical result partial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BudgetKind {
    Steps,
    CandidateNodes,
}

impl BudgetKind {
    fn label(self) -> &'static str {
        match self {
            Self::Steps => "steps",
            Self::CandidateNodes => "candidate_nodes",
        }
    }
}

#[derive(Clone, Copy)]
enum BudgetMeter {
    Steps,
    CandidateNodes,
    ProofNodes,
}

/// One terminal state per root. A deferred nested failure has reporting priority
/// but retains any metered exhaustion for later steps in the same root.
#[derive(Debug)]
enum BudgetFailure {
    Exhausted(BudgetKind),
    Deferred {
        error: NormalizationLimit,
        exhausted_kind: Option<BudgetKind>,
    },
}

/// Per-root workload accounting. The defaults preserve the existing iteration
/// and proof guards while making the aggregate work visible and configurable.
#[derive(Debug)]
struct NormalizeBudget {
    pub max_steps: usize,
    pub max_candidate_nodes: usize,
    pub max_proof_nodes: usize,
    pub steps: usize,
    pub candidate_nodes: usize,
    pub proof_nodes: usize,
    pub peak_nodes: usize,
    failure: Option<BudgetFailure>,
}

impl Default for NormalizeBudget {
    fn default() -> Self {
        Self {
            max_steps: env_budget("NORMALIZER_MATH_MAX_STEPS", MAX_ITERATIONS * 100_000),
            max_candidate_nodes: env_budget("NORMALIZER_MATH_MAX_CANDIDATE_NODES", 4_000_000),
            max_proof_nodes: env_budget("NORMALIZER_MATH_MAX_PROOF_NODES", DEFAULT_MAX_PROOF_NODES),
            steps: 0,
            candidate_nodes: 0,
            proof_nodes: 0,
            peak_nodes: 0,
            failure: None,
        }
    }
}

impl NormalizeBudget {
    fn exhausted_kind(&self) -> Option<BudgetKind> {
        match &self.failure {
            None => None,
            Some(BudgetFailure::Exhausted(kind)) => Some(*kind),
            Some(BudgetFailure::Deferred { exhausted_kind, .. }) => *exhausted_kind,
        }
    }

    fn exhaust(&mut self, kind: BudgetKind) {
        if let Some(BudgetFailure::Deferred { exhausted_kind, .. }) = &mut self.failure {
            *exhausted_kind = Some(kind);
        } else {
            self.failure = Some(BudgetFailure::Exhausted(kind));
        }
    }

    fn defer(&mut self, error: NormalizationLimit) {
        if !self.has_deferred_failure() {
            self.failure = Some(BudgetFailure::Deferred {
                error,
                exhausted_kind: self.exhausted_kind(),
            });
        } else { raise(Unexpected, "coverage blind spot: math/src/normalize/mod.rs:143:12", None, None) }
    }

    fn has_deferred_failure(&self) -> bool {
        matches!(self.failure, Some(BudgetFailure::Deferred { .. }))
    }

    fn consume(&mut self, kind: BudgetMeter, amount: usize, observed_nodes: usize) -> bool {
        self.peak_nodes = self.peak_nodes.max(observed_nodes);
        let (used, limit) = match kind {
            BudgetMeter::Steps => (&mut self.steps, self.max_steps),
            BudgetMeter::CandidateNodes => (&mut self.candidate_nodes, self.max_candidate_nodes),
            BudgetMeter::ProofNodes => (&mut self.proof_nodes, self.max_proof_nodes),
        };
        if amount > limit.saturating_sub(*used) {
            if matches!(kind, BudgetMeter::Steps) {
                self.exhaust(BudgetKind::Steps);
            }
            return false;
        }
        *used += amount;
        true
    }
}

const BUDGET_VARIABLES: [&str; 3] = [
    "NORMALIZER_MATH_MAX_STEPS",
    "NORMALIZER_MATH_MAX_CANDIDATE_NODES",
    "NORMALIZER_MATH_MAX_PROOF_NODES",
];

fn configured_budget(name: &str) -> Result<Option<usize>, String> {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => Ok(None),
        Ok(value) => value
            .parse::<usize>()
            .map(Some)
            .map_err(|_| budget_error(name)),
        Err(std::env::VarError::NotUnicode(_)) => Err(budget_error(name)),
    }
}

fn budget_error(name: &str) -> String {
    format!(
        "{name} must be a nonnegative integer in the supported range; unset it to use the default"
    )
}

pub fn validate_budget_environment() -> Result<(), String> {
    for name in BUDGET_VARIABLES {
        configured_budget(name)?;
    }
    Ok(())
}

pub(crate) fn env_budget(name: &str, default: usize) -> usize {
    configured_budget(name)
        .unwrap_or_else(|error| {
            normalizer_feedback::unreachable!("analysis starts with validated budgets: {error}")
        })
        .unwrap_or(default)
}

thread_local! {
    static ACTIVE_BUDGET: RefCell<Option<NormalizeBudget>> = RefCell::new(None);
}

struct BudgetScope;

impl BudgetScope {
    fn install(budget: NormalizeBudget) -> Self {
        ACTIVE_BUDGET.with(|slot| slot.replace(Some(budget)));
        Self
    }
}

impl Drop for BudgetScope {
    fn drop(&mut self) {
        ACTIVE_BUDGET.with(|slot| {
            slot.replace(None);
        });
    }
}

fn consume_budget(
    kind: BudgetMeter,
    amount: usize,
    observed_nodes: impl FnOnce() -> usize,
) -> bool {
    ACTIVE_BUDGET.with(|slot| {
        slot.borrow_mut()
            .as_mut()
            .is_none_or(|budget| budget.consume(kind, amount, observed_nodes()))
    })
}

pub(crate) fn consume_proof_budget(amount: usize, input_nodes: usize) -> bool {
    consume_budget(BudgetMeter::ProofNodes, amount, || input_nodes)
}

pub(crate) fn consume_candidate_budget(amount: usize, output_nodes: usize) -> bool {
    consume_budget(BudgetMeter::CandidateNodes, amount, || output_nodes)
}

fn stop_candidate_search(observed_nodes: usize) {
    ACTIVE_BUDGET.with(|active| {
        let mut active = active.borrow_mut();
        let Some(budget) = active.as_mut() else {
            // Canonical candidate search runs inside the budgeted normalization scope.
            normalizer_feedback::unreachable!(
                "canonical candidate search without an active normalization budget"
            );
        };
        budget.peak_nodes = budget.peak_nodes.max(observed_nodes);
        if budget.exhausted_kind().is_none() {
            budget.exhaust(BudgetKind::CandidateNodes);
        }
    });
}

/// A required canonical search must not publish a merely available shape.
fn require_candidate_budget(amount: usize, observed_nodes: usize) -> bool {
    let admitted = consume_candidate_budget(amount, observed_nodes);
    if !admitted {
        stop_candidate_search(observed_nodes);
    }
    admitted
}

fn fixed_point_limit(
    iterations: usize,
    current: &Expr,
    budget_kind: impl FnOnce(&NormalizeBudget) -> Option<BudgetKind>,
) -> NormalizationLimit {
    ACTIVE_BUDGET.with(|slot| {
        let slot = slot.borrow();
        let budget = slot.as_ref().unwrap_or_else(|| {
            normalizer_feedback::unreachable!("fixed-point normalization requires an active budget")
        });
        NormalizationLimit {
            iterations,
            remaining_size: current.size(),
            budget_kind: budget_kind(budget),
            peak_intermediate_size: budget.peak_nodes,
        }
    })
}

pub(crate) fn remaining_steps() -> usize {
    ACTIVE_BUDGET.with(|budget| {
        budget
            .borrow()
            .as_ref()
            .map_or(0, |budget| budget.max_steps.saturating_sub(budget.steps))
    })
}

fn run_with_budget<F>(run: F) -> Result<Expr, NormalizationLimit>
where
    F: FnOnce() -> Result<Expr, NormalizationLimit>,
{
    ACTIVE_BUDGET.with(|slot| {
        if slot.borrow().is_some() {
            return run();
        }
        let scope = BudgetScope::install(NormalizeBudget::default());
        let result = run();
        let budget = slot
            .take()
            .expect_invariant("normalization budget scope missing");
        drop(scope);
        match budget.failure {
            Some(BudgetFailure::Deferred { error, .. }) => Err(error),
            Some(BudgetFailure::Exhausted(kind)) => {
                let remaining_size = result
                    .as_ref()
                    .map_or_else(|error| error.remaining_size, Expr::size);
                Err(NormalizationLimit {
                    iterations: budget.steps.min(MAX_ITERATIONS),
                    remaining_size,
                    budget_kind: Some(kind),
                    peak_intermediate_size: budget.peak_nodes,
                })
            }
            None => result,
        }
    })
}

/// Resource exhaustion is not a normal form or a proof of false.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizationLimit {
    pub iterations: usize,
    pub remaining_size: usize,
    budget_kind: Option<BudgetKind>,
    pub peak_intermediate_size: usize,
}

impl std::fmt::Display for NormalizationLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (label, peak) = match self.budget_kind {
            Some(kind) => (kind.label(), Some(self.peak_intermediate_size)),
            None => { raise(Unexpected, "coverage blind spot: math/src/normalize/mod.rs:350:1", None, None) },
        };
        (write!(
            f,
            "normalization {label} budget exhausted after {} steps (remaining expression size {}",
            self.iterations, self.remaining_size
        )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: math/src/normalize/mod.rs:356:1", None, None));
        if let Some(peak) = peak {
            write!(f, ", peak intermediate size {peak}")?;
        } else { raise(Unexpected, "coverage blind spot: math/src/normalize/mod.rs:357:16", None, None) }
        f.write_str("); no canonical result was produced")
    }
}
impl std::error::Error for NormalizationLimit {}

/// 归一化 / 化简（带 SortContext，IoC）。
///
/// 反复应用化简规则直到不动点（最多 MAX_ITERATIONS 轮）。
pub fn normalize_with(expr: Expr, ctx: &dyn crate::sort_context::SortContext) -> Expr {
    try_normalize_with(expr, ctx).unwrap_or_else(|error| normalizer_feedback::capacity(error))
}

/// Strict dense arithmetic must preserve SQL UNKNOWN observation.
fn admits_strict_dense_arithmetic(value: &Expr) -> bool {
    value.has_dense_number_type()
        && ({ normalizer_feedback::expect_condition(value.has_exact_numeric_order(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/math/src/normalize/mod.rs:405:12"); true })
        && !value.may_observe_sql_unknown()
}

pub(crate) fn exact_acquired_arithmetic(value: &Expr, ctx: &dyn crate::SortContext) -> bool {
    (integer_ac::exact_business_integer(value, ctx) || admits_strict_dense_arithmetic(value))
        && crate::canonical_order::comparison_operands_are_bound(value, ctx)
}

/// Reapply exact integer laws after lexical member binding. Branches and
/// relation rows are separate scopes; their callers supply their own domains.
pub fn canonicalize_bound_integer_ops(value: &Expr, ctx: &dyn crate::SortContext) -> Expr {
    if ctx.choice_slots().is_none() {
        return value.clone();
    }
    match value.kind() {
        ExprKind::CaseWhen { .. } => {
            // The terminal comparison can use the enclosing member slot
            // without moving a guard or entering an earlier arm's domain.
            return crate::case_orientation::canonicalize_terminal_extremum(value, ctx)
                .unwrap_or_else(|| value.clone());
        }
        ExprKind::RelationAggregate { .. } | ExprKind::Relation(_) => return value.clone(),
        _ => {}
    }
    let rebuilt = rebuild::rebuild_with_children_simplified(value, &|child| {
        canonicalize_bound_integer_ops(child, ctx)
    });
    integer_ac::simplify(&rebuilt, ctx)
}

/// Order a strict integer sum after its execution owner has established
/// the operand types and acquired the entire value. No operand is dropped.
pub fn order_acquired_integer_sum(value: Expr, ctx: &dyn crate::SortContext) -> Expr {
    use crate::BinOpKind;
    if !matches!(value.as_binop(), Some((BinOpKind::Add, ..)))
        || !crate::canonical_order::comparison_operands_are_bound(&value, ctx)
    {
        return value;
    }
    let mut work = vec![&value];
    let mut terms = Vec::new();
    while let Some(term) = work.pop() {
        if let Some((BinOpKind::Add, left, right)) = term.as_binop() {
            work.push(right);
            work.push(left);
        } else {
            terms.push(term.clone());
        }
    }
    terms.sort_by_cached_key(|term| crate::canonical_order_key(term, ctx));
    terms
        .into_iter()
        .reduce(crate::builder::add)
        .expect_invariant("an addition has operands")
}

/// Checked normalization for callers that need to report resource failure.
pub fn try_normalize_with(
    expr: Expr,
    ctx: &dyn crate::sort_context::SortContext,
) -> Result<Expr, NormalizationLimit> {
    run_with_budget(|| normalize_with_impl(expr, ctx, false, MAX_ITERATIONS))
}

fn normalize_with_impl(
    expr: Expr,
    ctx: &dyn crate::sort_context::SortContext,
    use_default_simplify_once_cache: bool,
    iteration_limit: usize,
) -> Result<Expr, NormalizationLimit> {
    if is_normalize_atom(&expr) {
        return Ok(expr);
    }

    let profile = crate::profile::enabled().then(|| (Instant::now(), expr.size(), expr.depth()));
    let record_outcome = |value: &Expr, iterations: Option<usize>| {
        if let Some((start, input_size, input_depth)) = profile {
            crate::profile::event_elapsed_if_slow("math.normalize", start, || {
                let iterations = iterations.map_or_else(|| "max".to_owned(), |n| n.to_string());
                format!(
                    "iterations={iterations} input_size={input_size} input_depth={input_depth} output_size={} output_depth={}",
                    value.size(),
                    value.depth()
                )
            });
        }
    };

    // Expr is immutable and simplify_once is pure for a fixed SortContext.
    // Reuse one memo across the whole fixed-point run so stable subtrees seen in
    // earlier iterations are not rebuilt/re-simplified again in later iterations.
    let memo = RefCell::new(HashMap::new());
    let mut current = expr;
    for iteration in 0..iteration_limit {
        if !consume_budget(BudgetMeter::Steps, 1, || current.size()) {
            return Err(fixed_point_limit(
                iteration,
                &current,
                NormalizeBudget::exhausted_kind,
            ));
        }
        let next = simplify_once_memo(&current, ctx, None, &memo, use_default_simplify_once_cache);
        if next == current {
            record_outcome(&current, Some(iteration + 1));
            return Ok(current);
        }
        current = next;
    }
    raise(Unexpected, "coverage blind spot: math/src/normalize/mod.rs:484:1", None, None);
    raise(Unexpected, "coverage blind spot: math/src/normalize/mod.rs:485:1", None, None)
}

/// Select the CASE arm proved by the already acquired facts of a read path.
pub fn specialize_case_guards_in_path(path: Expr, selected: &Expr, taken: bool) -> Expr {
    boolean::specialize_case_guards_in_path(path, selected, taken)
}

/// 归一化 / 化简（便捷版，使用 DefaultSortContext）。
pub fn normalize(expr: Expr) -> Expr {
    if ACTIVE_BUDGET.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(NormalizeBudget::has_deferred_failure)
    }) {
        return expr;
    }
    if is_normalize_atom(&expr) {
        return expr;
    }

    let key = expr.clone();
    if let Some(cached) = DEFAULT_NORMALIZE_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        crate::profile::count(&NORMALIZE_CACHE_HITS, "math.normalize.cache_hit", |_| {
            format!("size={} depth={}", expr.size(), expr.depth())
        });
        return cached;
    }
    crate::profile::count(&NORMALIZE_CACHE_MISSES, "math.normalize.cache_miss", |_| {
        format!("size={} depth={}", expr.size(), expr.depth())
    });

    let out = match run_with_budget(|| {
        normalize_with_impl(
            expr,
            &crate::sort_context::DefaultSortContext,
            true,
            MAX_ITERATIONS,
        )
    }) {
        Ok(out) => out,
        Err(error) => {
            // Keep the first nested failure. The root reports it with its
            // original size and step count, ahead of later exhaustion.
            let root_error = ACTIVE_BUDGET.with(|slot| {
                if let Some(budget) = slot.borrow_mut().as_mut() {
                    budget.defer(error);
                    None
                } else {
                    Some(error)
                }
            });
            if let Some(error) = root_error {
                normalizer_feedback::capacity(error);
            }
            return key;
        }
    };
    admit_cache(&DEFAULT_NORMALIZE_CACHE, "normalize", key, &out);
    out
}

/// 单次完整化简：rebuild-with-children + simplify_self。
fn simplify_once_memo(
    expr: &Expr,
    ctx: &dyn crate::sort_context::SortContext,
    parent: Option<&Expr>,
    memo: &RefCell<HashMap<(Expr, Option<Expr>), Expr>>,
    use_default_simplify_once_cache: bool,
) -> Expr {
    if is_normalize_atom(expr) {
        return expr.clone();
    }

    let key = (expr.clone(), parent.cloned());
    if let Some(cached) = memo.borrow().get(&key).cloned() {
        crate::profile::count(&NORMALIZE_MEMO_HITS, "math.normalize.memo_hit", |_| {
            format!("size={} depth={}", expr.size(), expr.depth())
        });
        return cached;
    }

    if use_default_simplify_once_cache && parent.is_none() {
        if let Some(cached) = default_simplify_once_cache_get(expr) {
            crate::profile::count(
                &NORMALIZE_SIMPLIFY_ONCE_CACHE_HITS,
                "math.normalize.simplify_once_cache_hit",
                |_| format!("size={} depth={}", expr.size(), expr.depth()),
            );
            memo.borrow_mut().insert(key, cached.clone());
            return cached;
        }
        crate::profile::count(
            &NORMALIZE_SIMPLIFY_ONCE_CACHE_MISSES,
            "math.normalize.simplify_once_cache_miss",
            |_| format!("size={} depth={}", expr.size(), expr.depth()),
        );
    }

    crate::profile::count(&NORMALIZE_MEMO_MISSES, "math.normalize.memo_miss", |_| {
        format!("size={} depth={}", expr.size(), expr.depth())
    });

    let recurse = |e: &Expr, domain: Option<&Expr>| {
        simplify_once_memo(e, ctx, domain, memo, use_default_simplify_once_cache)
    };
    let with_simplified_children = if let Some(arms) = expr.as_case_when() {
        use crate::builder as b;
        let mut remaining = parent.cloned();
        let mut rewritten = Vec::with_capacity(arms.len());
        for (guard, value) in arms {
            if !rewritten.is_empty() && remaining.as_ref().and_then(Expr::as_bool) == Some(false) {
                break;
            }
            let guard = recurse(guard, remaining.as_ref());
            let (selected, later) = if boolean_domains::is_closed_boolean(&guard)
                || integer_ranges::is_closed_integer_guard(&guard)
                || crate::case_orientation::is_exact_input_equality(&guard)
            {
                if guard.as_bool() == Some(true) {
                    (remaining.clone(), Some(b::lit_bool(false)))
                } else if guard.as_bool() == Some(false) {
                    (Some(b::lit_bool(false)), remaining.clone())
                } else {
                    let inverted = b::not(guard.clone());
                    (
                        Some(remaining.as_ref().map_or_else(
                            || guard.clone(),
                            |domain| b::and(domain.clone(), guard.clone()),
                        )),
                        Some(remaining.as_ref().map_or_else(
                            || inverted.clone(),
                            |domain| b::and(domain.clone(), inverted.clone()),
                        )),
                    )
                }
            } else {
                // A non-Boolean-domain observation is not a new proof
                // atom. Keeping the parent premise alone is conservative.
                (remaining.clone(), remaining.clone())
            };
            let value = if selected.as_ref().and_then(Expr::as_bool) == Some(false) {
                value.clone()
            } else {
                recurse(value, selected.as_ref())
            };
            rewritten.push((guard, value));
            remaining = later;
        }
        if rewritten == arms {
            expr.clone()
        } else {
            Expr::new(ExprKind::CaseWhen {
                branches: rewritten,
            })
        }
    } else {
        rebuild::rebuild_with_children_simplified(expr, &|child| recurse(child, parent))
    };
    let out = simplify_self(&with_simplified_children, ctx, parent);
    let _ = consume_candidate_budget(out.size(), out.size());
    memo.borrow_mut().insert(key.clone(), out.clone());
    if use_default_simplify_once_cache && parent.is_none() {
        admit_cache(&DEFAULT_SIMPLIFY_ONCE_CACHE, "simplify_once", key.0, &out);
    }
    out
}

fn default_simplify_once_cache_get(key: &Expr) -> Option<Expr> {
    DEFAULT_SIMPLIFY_ONCE_CACHE.with(|cache| cache.borrow().get(key).cloned())
}

pub(crate) fn active_budget_failed() -> bool {
    ACTIVE_BUDGET.with(|budget| {
        budget
            .borrow()
            .as_ref()
            .is_some_and(|budget| budget.failure.is_some())
    })
}

fn admit_cache(
    cache: &'static std::thread::LocalKey<RefCell<HashMap<Expr, Expr>>>,
    kind: &'static str,
    key: Expr,
    output: &Expr,
) {
    let weight = key.size().saturating_add(output.size());
    crate::cache::with_entry_budget(weight, || {
        cache.with(|slot| {
            crate::cache::insert_bounded(
                &mut slot.borrow_mut(),
                key,
                output.clone(),
                crate::cache::DEFAULT_KEY_LIMIT,
                kind,
            );
        });
    });
}

fn is_normalize_atom(expr: &Expr) -> bool {
    matches!(
        expr.kind(),
        ExprKind::Lit(_) | ExprKind::SymVar { .. } | ExprKind::HeapRef(_)
    )
}

/// 本地化简：只对顶层节点应用规则，不递归。
fn simplify_self(
    expr: &Expr,
    ctx: &dyn crate::sort_context::SortContext,
    parent: Option<&Expr>,
) -> Expr {
    // 顺序：常量折叠 → 算术代数 → 布尔代数 → CaseWhen 化简
    //
    // 常量折叠必须先于 arithmetic：例如 `(3 - 2) > 0` 应先折叠为 `true`，
    // 而不是先做 `(x - y) > 0 → x > y` 的符号形变。
    let e = constant::fold(expr);
    let e = arithmetic::simplify(&e, ctx);
    let e = integer_ac::simplify(&e, ctx);
    let e = decimal_ac::simplify(&e, ctx);
    let e = integer_ranges::strict_endpoint(&e).unwrap_or(e);
    let e = crate::canonical_order::orient_ordered_expression(&e, ctx);
    let e = integer_equations::isolate_affine_subject(&e).unwrap_or(e);
    let e = integer_equations::isolate_offset(&e, ctx).unwrap_or(e);
    let e = integer_equations::isolate_remainder(&e, ctx).unwrap_or(e);
    let e = boolean::simplify(&e, ctx);
    let e = integer_ranges::canonical_guard(&e, parent, ctx).unwrap_or(e);
    let e = binop_casewhen::simplify(&e, ctx);
    let e = boolean_domains::simplify_integer_arithmetic(&e, ctx).unwrap_or(e);
    // A total Boolean value can have a cheaper scalar expression with
    // no conditional arms. Try this simplification before choosing among
    // CASE layouts; guarded or partial values remain in their CASE domain.
    if let Some(canonical) = boolean_domains::simplify_boolean_result(&e, ctx, parent, None) {
        return canonical;
    }
    let e = boolean_casewhen::simplify(&e, ctx);
    if let Some(canonical) = boolean_domains::simplify(&e, ctx, parent, false) {
        return canonical;
    }
    let e = relation::simplify(&e);
    let e = casewhen::simplify(&e, ctx, parent);
    e
}

#[cfg(test)]
mod cache_budget_tests {
    use super::*;
    use crate::builder as b;

    thread_local! {
        static TEST_CACHE: RefCell<HashMap<Expr, Expr>> = RefCell::new(HashMap::new());
    }

    #[test]
    fn deferred_limit_and_exhausted_budget_never_publish_cache_entries() {
        let _scope = BudgetScope::install(NormalizeBudget::default());
        let output = b::lit_int(7);
        let normal = b::lit_int(1);
        let deferred = b::lit_int(2);
        let exhausted = b::lit_int(3);

        admit_cache(&TEST_CACHE, "test", normal.clone(), &output);
        ACTIVE_BUDGET.with(|slot| {
            slot.borrow_mut()
                .as_mut()
                .unwrap()
                .defer(NormalizationLimit {
                    iterations: MAX_ITERATIONS,
                    remaining_size: 1,
                    budget_kind: None,
                    peak_intermediate_size: 1,
                });
        });
        admit_cache(&TEST_CACHE, "test", deferred.clone(), &output);
        ACTIVE_BUDGET.with(|slot| {
            let mut slot = slot.borrow_mut();
            let budget = slot.as_mut().unwrap();
            budget.failure = None;
            budget.exhaust(BudgetKind::Steps);
        });
        admit_cache(&TEST_CACHE, "test", exhausted.clone(), &output);

        TEST_CACHE.with(|slot| {
            let cache = slot.borrow();
            assert_eq!(cache.get(&normal), Some(&output));
            assert!(!cache.contains_key(&deferred));
            assert!(!cache.contains_key(&exhausted));
            assert_eq!(cache.len(), 1);
        });
    }
}
