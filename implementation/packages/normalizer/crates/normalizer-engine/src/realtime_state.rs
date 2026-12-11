//! Shared primitives for the real-time symbolic execution state.
//!
//! The first slices cover value joins, the completion channel used by pure
//! return guards, path-local stack/heap fields, and guarded ordered effects.
//! It is used by both source execution and normalized action execution so the
//! earliest branch join has one implementation and one simplification boundary.

use super::{
    actions::{CheckedPort, PortDeclaration},
    port_completion::PortSpec,
};
use math::{builder as b, Expr};
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(crate) use normalizer_ir::executable::RegionExit;

/// A classless throw retains the type of the actual acquired value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DirectThrow {
    pub(crate) value: Expr,
    pub(crate) ty: super::Ty,
}

/// The completion channel carried by a real-time execution state.
///
/// A completion is either one outcome or a guarded set of outcomes. The
/// guarded form is needed when a branch has a normal continuation on one path
/// and a return or throw on another path. Keeping those alternatives in the
/// same channel prevents the executor from replacing a mixed state with an
/// invented `Continue`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Completion {
    Continue,
    RegionExit(RegionExit),
    Return(Expr),
    Throw {
        class: String,
        payload: Option<Expr>,
        object: Option<Expr>,
    },
    ThrowValue(DirectThrow),
    Guarded(Vec<CompletionAlternative>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CompletionAlternative {
    pub(crate) guard: Expr,
    pub(crate) outcome: CompletionOutcome,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CompletionOutcome {
    Continue,
    RegionExit(RegionExit),
    Return(Expr),
    Throw {
        class: String,
        payload: Option<Expr>,
        object: Option<Expr>,
    },
    ThrowValue(DirectThrow),
}

pub(crate) struct TerminalAlternative {
    pub(crate) guard: Expr,
    pub(crate) outcome: TerminalOutcome,
}

pub(crate) enum TerminalOutcome {
    Return(Expr),
    Throw {
        class: String,
        payload: Option<Expr>,
        object: Option<Expr>,
    },
    ThrowValue(DirectThrow),
}

pub(crate) struct TerminalAlternatives(Vec<TerminalAlternative>);

impl TerminalAlternatives {
    pub(crate) fn as_slice(&self) -> &[TerminalAlternative] {
        &self.0
    }
    pub(super) fn as_mut_slice(&mut self) -> &mut [TerminalAlternative] {
        &mut self.0
    }
    pub(crate) fn total_return_value(&self) -> Option<&Expr> {
        // Construction certifies that the alternatives cover the entire domain.
        match self.as_slice() {
            [TerminalAlternative {
                outcome: TerminalOutcome::Return(value),
                ..
            }] => Some(value),
            _ => None,
        }
    }

    pub(super) fn normalize_pure_return_choices(
        &mut self,
        definitions: &mut Vec<super::temporal_graph::Definition>,
    ) {
        if let Some(value) = self
            .total_return_value()
            .and_then(|value| super::temporal_graph::same_support_choice(value, definitions))
        {
            self.0[0].outcome = TerminalOutcome::Return(value);
        }
    }

    pub(super) fn project_wide_scalar_returns(&mut self) {
        fn project(value: &Expr) -> Expr {
            use math::domains::source_type_guard::{boxed_primitive_content, widened_text_content};
            if let Some(content) =
                widened_text_content(value).or_else(|| boxed_primitive_content(value))
            {
                return content.clone();
            }
            if let Some((arms, fallback)) = value.as_total_case_when() {
                let arms = arms
                    .iter()
                    .map(|(guard, selected)| (guard.clone(), project(selected)))
                    .collect();
                return b::case_when(arms, project(fallback));
            }
            value.clone()
        }

        for alternative in &mut self.0 {
            if let TerminalOutcome::Return(value) = &mut alternative.outcome {
                *value = project(value);
            }
        }
    }

    pub(super) fn normalize_settled_number_vector(
        &mut self,
        is_acquired: impl Fn(&Expr, &Expr) -> bool,
    ) {
        if let Some(value) = self.total_return_value().and_then(|value| {
            math::domains::composite::settled_number_vector_choice(value, is_acquired)
        }) {
            self.0[0].outcome = TerminalOutcome::Return(value);
        }
    }

    /// Project the normal-return part of a terminal completion. Throwing
    /// alternatives leave their domain absent from the CASE expression, which
    /// matches the PERS convention that `R` is defined only on normal return.
    pub(crate) fn normal_return_value(&self) -> Option<Expr> {
        let mut returns = self
            .0
            .iter()
            .filter_map(|alternative| match &alternative.outcome {
                TerminalOutcome::Return(value) => Some((alternative.guard.clone(), value.clone())),
                TerminalOutcome::Throw { .. } | TerminalOutcome::ThrowValue(_) => None,
            })
            .collect::<Vec<_>>();
        let last = returns.pop()?;
        if returns.iter().all(|(_, value)| value == &last.1) {
            let value = returns
                .into_iter()
                .next()
                .map_or(last.1, |(_, value)| value);
            return Some(canonicalize_realtime_case(value));
        }
        if let [first] = returns.as_slice() {
            if {
                normalizer_feedback::expect_condition(self.0.iter().any(|alternative| {
                matches!(&alternative.outcome, TerminalOutcome::Throw { .. } | TerminalOutcome::ThrowValue(_))
            }), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:159:16");
                true
            } {
                // The caller can observe this value only after the frame
                // resumes normally. For two literal Boolean exits, the
                // original true guard is sufficient in that domain. Keep
                // its acquisition tests and leave throws in the completion.
                let true_guard = match (first.1.as_bool(), last.1.as_bool()) {
                    (Some(true), Some(false)) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:167:50", None, None),
                    (Some(false), Some(true)) => Some(&last.0),
                    _ => None,
                };
                if let Some(guard) = true_guard.filter(|guard| !guard.may_observe_sql_unknown()) {
                    return Some(guard.clone());
                }
            }
            if let Some(expression) = native_text_partition(first, &last) {
                return Some(canonicalize_realtime_case(expression));
            }
        }
        Self::strip_redundant_normal_guards(&mut returns, &last.0);
        let expression = math::normalize(b::normal_return_case_when(returns, last));
        Some(canonicalize_realtime_case(expression))
    }

    /// R is observed only after normal completion. Once all exits are covered
    /// and throws are published separately, the last normal arm is exhaustive
    /// on that observation domain. Its guard need not retest a failed call.
    pub(crate) fn value_on_normal_exit(&self, effects: &EffectSequence) -> Option<Expr> {
        let mut returns: Vec<_> = self
            .0
            .iter()
            .filter_map(|alt| {
                if let TerminalOutcome::Return(value) = &alt.outcome {
                    Some((
                        alt.guard.clone(),
                        super::kernel_execution::project_normal_return(value.clone(), &alt.guard),
                    ))
                } else {
                    None
                }
            })
            .collect();
        let (last_guard, fallback) = returns.pop()?;
        if let [first] = returns.as_slice() {
            if let Some(expression) =
                native_text_partition(first, &(last_guard.clone(), fallback.clone()))
            {
                return Some(canonicalize_realtime_case(expression));
            }
        }
        Self::strip_redundant_normal_guards(&mut returns, &last_guard);
        self.strip_null_partitions_from_normal_result(&mut returns, &last_guard);
        let selected = canonicalize_realtime_case(math::normalize(b::case_when(returns, fallback)));
        let selected = simplify_escaping_completions_in_return(&self.0, effects, selected);
        // Use the original facts before stripping any shared normal guard.
        Some(normal_boolean_parameter_partition(self.as_slice(), &selected).unwrap_or(selected))
    }

    /// R is never evaluated on a separately published null-pointer exit.
    /// A non-null test common to every normal result is redundant only
    /// when its complete opposite partition is one such exit.
    fn strip_null_partitions_from_normal_result(
        &self,
        returns: &mut [(Expr, Expr)],
        last_guard: &Expr,
    ) {
        use math::BinOpKind::{Eq, Ne};

        let mut redundant = Vec::new();
        for alternative in &self.0 {
            let TerminalOutcome::Throw { class, .. } = &alternative.outcome else {
                continue;
            };
            if class != "java.lang.NullPointerException" {
                continue;
            }
            let Some((Eq, left, right)) = alternative.guard.as_binop() else {
                continue;
            };
            if !left.is_null() && !right.is_null() {
                continue;
            }
            let opposite_in = |guard: &Expr| {
                let mut found = None;
                guard.for_each_conjunct(|term| {
                    if matches!(term.as_binop(), Some((Ne, a, b))
                        if (a == left && b == right) || (a == right && b == left))
                    {
                        found = Some(term.clone());
                    }
                });
                found
            };
            if let Some(term) = opposite_in(last_guard) {
                if returns
                    .iter()
                    .all(|(guard, _)| opposite_in(guard).as_ref() == Some(&term))
                {
                    redundant.push(term);
                }
            }
        }
        if redundant.is_empty() {
            return;
        }
        for (guard, _) in returns {
            let mut remaining = Vec::new();
            guard.for_each_conjunct(|term| {
                if !redundant.contains(term) {
                    remaining.push(term.clone());
                }
            });
            *guard = remaining.into_iter().fold(b::lit_bool(true), b::and);
        }
    }

    fn strip_redundant_normal_guards(returns: &mut [(Expr, Expr)], last_guard: &Expr) {
        // On R's normal domain, reaching a later CASE branch excludes all
        // earlier normal outcomes and every throw. An occurrence tag shared
        // by all remaining normal alternatives need not be checked again.
        // Preserve it if even one remaining normal outcome does not prove it.
        let normal_guards: Vec<_> = returns
            .iter()
            .map(|(guard, _)| guard.clone())
            .chain(std::iter::once(last_guard.clone()))
            .collect();
        // A shared conjunct is unnecessary for a partition made from
        // already-acquired total Boolean inputs. Do not drop the guard of a
        // nullable field or a receipt used inside the remaining predicate.
        fn total_input_predicate(expr: &Expr) -> bool {
            use math::BinOpKind::{And, Eq, Ne, Or};
            ({
                normalizer_feedback::expect_condition(
                    (expr.as_bool().is_some()),
                    false,
                    "unobserved condition R454",
                );
                matches!(expr.as_sym_var(),
                    Some(math::SymVarOrigin::Parameter { name, primitive_type })
                    if primitive_type == "boolean" && !name.contains('.'))
            }) || matches!(expr.as_unary_op(), Some((math::UnaryOpKind::Not, value))
                    if total_input_predicate(value))
                || expr.as_binop().is_some_and(|(op, left, right)| {
                    matches!(op, And | Or | Eq | Ne)
                        && total_input_predicate(left)
                        && total_input_predicate(right)
                })
        }
        let mut common = std::collections::HashSet::new();
        last_guard.for_each_conjunct(|term| {
            common.insert(term.clone());
        });
        for guard in &normal_guards[..normal_guards.len() - 1] {
            if common.is_empty() {
                break;
            }
            let mut shared = std::collections::HashSet::new();
            guard.for_each_conjunct(|term| {
                if common.contains(term) {
                    shared.insert(term.clone());
                }
            });
            common = shared;
        }
        if !normal_guards.iter().all(|guard| {
            let mut total = true;
            guard.for_each_conjunct(|term| {
                total &= common.contains(term) || total_input_predicate(term)
            });
            total
        }) {
            common.clear();
        }
        for (i, (guard, _)) in returns.iter_mut().enumerate() {
            let mut terms = Vec::new();
            guard.for_each_conjunct(|term| {
                let scoped = (i > 0 && math::domains::completion::throw_tag(term).is_some())
                    || math::domains::source_type_guard::is_positive_text_guard(term);
                // A common conjunct is already true everywhere R is
                // defined, including when it excludes an earlier throw.
                let redundant = common.contains(term)
                    || (scoped
                        && normal_guards[i..]
                            .iter()
                            .all(|alternative| b::path_implies(alternative, term)));
                if !redundant {
                    terms.push(term.clone());
                }
            });
            *guard = terms.into_iter().fold(b::lit_bool(true), b::and);
        }
    }
}

/// R is defined only on normal exits. A tag that would propagate on this
/// exact acquisition path cannot be true there. Keep the enclosing CASE
/// tests so no completion is inferred on an unissued path.
fn simplify_escaping_completions_in_return(
    alternatives: &[TerminalAlternative],
    effects: &EffectSequence,
    value: Expr,
) -> Expr {
    use math::{domains::completion, BinOpKind};

    let mut escaping = Vec::new();
    for alternative in alternatives {
        let TerminalOutcome::Throw { class, .. } = &alternative.outcome else {
            continue;
        };
        let mut terms = Vec::new();
        alternative
            .guard
            .for_each_conjunct(|term| terms.push(term.clone()));
        for (index, term) in terms.iter().enumerate() {
            if completion::throw_tag(term).is_some_and(|(_, identity)| identity == class) {
                let prerequisite = terms
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != index)
                    .map(|(_, term)| term.clone())
                    .fold(b::lit_bool(true), b::and);
                escaping.push((term.clone(), math::normalize(prerequisite)));
            }
        }
    }
    if escaping.is_empty() {
        return value;
    }

    let closed_completions = effects
        .events()
        .iter()
        .filter_map(EffectSequence::event_failure_contract)
        .filter(|(_, classes)| classes.len() > 1)
        .map(|(binding, classes)| {
            let returned = completion::closed_return(b::external_completion(binding), &classes);
            let failed = math::normalize(b::not(returned));
            (math::normalize(b::not(failed.clone())), failed)
        })
        .collect::<Vec<_>>();

    fn all_excluded(failed: &Expr, excluded: &impl Fn(&Expr) -> bool) -> bool {
        if let Some((BinOpKind::Or, left, right)) = failed.as_binop() {
            return all_excluded(left, excluded) && all_excluded(right, excluded);
        }
        excluded(failed)
    }

    fn project(
        value: &Expr,
        path: &Expr,
        escaping: &[(Expr, Expr)],
        closed_completions: &[(Expr, Expr)],
    ) -> Expr {
        let excluded = |test: &Expr| {
            escaping.iter().any(|(tag, required)| {
                tag == test
                    && ({ normalizer_feedback::expect_condition(!Expr::any_may_observe_sql_unknown([path, required]), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:348:24"); true })
                    && b::path_implies(path, required)
            })
        };
        if excluded(value) {
            return b::lit_bool(false);
        }
        // The closed return predicate costs one operation in PERS. Retain
        // its full partition unless the domain excludes every failure tag.
        if closed_completions.iter().any(|(normal, failed)| {
            (value == normal || value == failed) && !all_excluded(failed, &excluded)
        }) {
            return value.clone();
        }
        if let Some((key, _)) = value.as_call() {
            if math::func_name(key) == "completion.is_return" {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:363:63", None, None)
            }
        }
        if let Some((arms, fallback)) = value.as_total_case_when() {
            let mut remaining = path.clone();
            let mut projected = Vec::with_capacity(arms.len());
            for (guard, result) in arms {
                if guard.may_observe_sql_unknown() {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:374:52", None, None)
                }
                let guard = project(guard, &remaining, escaping, closed_completions);
                let (selected, later) = b::first_match_domains(remaining, &guard);
                projected.push((
                    guard,
                    project(result, &selected, escaping, closed_completions),
                ));
                remaining = later;
            }
            return b::case_when(
                projected,
                project(fallback, &remaining, escaping, closed_completions),
            );
        }
        if let Some((op @ (BinOpKind::And | BinOpKind::Or), left, right)) = value.as_binop() {
            // A conjunct matters only if its peer is true. Use that fact
            // to specialize guarded alternatives without changing reads.
            if op == BinOpKind::And
                && ({
                    normalizer_feedback::expect_condition(!value.may_observe_sql_unknown(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:393:40");
                    true
                })
            {
                let left_path = b::and(path.clone(), right.clone());
                let left = project(left, &left_path, escaping, closed_completions);
                let right_path = b::and(path.clone(), left.clone());
                let right = project(right, &right_path, escaping, closed_completions);
                return b::and(left, right);
            }
            return b::binop_public(
                op,
                project(left, path, escaping, closed_completions),
                project(right, path, escaping, closed_completions),
            );
        }
        if let Some((math::UnaryOpKind::Not, operand)) = value.as_unary_op() {
            return b::not(project(operand, path, escaping, closed_completions));
        }
        value.clone()
    }

    let candidate = project(&value, &b::lit_bool(true), &escaping, &closed_completions);
    if candidate == value {
        return value;
    }
    let candidate = canonicalize_realtime_case(math::normalize(candidate));
    if math::canonical_order_compare(&candidate, &value, &math::DefaultSortContext).is_lt() {
        candidate
    } else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:419:12", None, None)
    }
}

/// On a binary normal domain, a total Boolean P may separate the two
/// complete outcomes without retesting a success tag. Prove both
/// directions on the real guarded completions, using no borrowed receipt
/// outside its acquisition; prior effects and throws are not rewritten.
fn normal_boolean_parameter_partition(
    alternatives: &[TerminalAlternative],
    existing: &Expr,
) -> Option<Expr> {
    let mut normal = alternatives.iter().filter_map(|item| match &item.outcome {
        TerminalOutcome::Return(value) => Some((&item.guard, value)),
        _ => None,
    });
    let ((first, first_value), (last, last_value)) = (normal.next()?, normal.next()?);
    if normal.next().is_some() || first_value == last_value {
        return None;
    }
    {
        normalizer_feedback::expect_condition(
            !first.may_observe_sql_unknown(),
            true,
            "unobserved condition R456",
        );
        normalizer_feedback::expect_condition(
            !last.may_observe_sql_unknown(),
            true,
            "unobserved condition R457",
        );
    };
    let mut inputs = std::collections::BTreeMap::new();
    let mut completion_guard = false;
    for test in [first, last] {
        test.walk(&mut |node| match node.as_sym_var() {
            Some(math::SymVarOrigin::Parameter {
                name,
                primitive_type,
            }) if primitive_type == "boolean" && !name.contains(['.', '[', ']']) => {
                inputs.entry(name.clone()).or_insert_with(|| node.clone());
            }
            Some(math::SymVarOrigin::External { primitive_type, .. })
                if primitive_type == "normalized.completion" =>
            {
                completion_guard = true;
            }
            _ => {}
        });
    }
    if !completion_guard {
        return None;
    }
    let mut best = existing.clone();
    for test in inputs.into_values() {
        let opposite = b::not(test.clone());
        let yes_no = if b::path_implies(first, &test) && b::path_implies(last, &opposite) {
            (first_value, last_value)
        } else if b::path_implies(first, &opposite) && b::path_implies(last, &test) {
            (last_value, first_value)
        } else {
            continue;
        };
        let candidate = canonicalize_realtime_case(math::normalize(b::case_when(
            vec![(test, yes_no.0.clone())],
            yes_no.1.clone(),
        )));
        if math::canonical_order_compare(&candidate, &best, &math::DefaultSortContext).is_lt() {
            best = candidate;
        }
    }
    (&best != existing).then_some(best)
}

/// Two different exact text members of one acquired native operand cannot
/// both match. When these are the only normal exits, either member's test
/// selects its original result on the same normal-completion domain.
fn native_text_partition(first: &(Expr, Expr), last: &(Expr, Expr)) -> Option<Expr> {
    fn tests(guard: &Expr) -> Vec<(Expr, Expr, Expr)> {
        let mut result = Vec::new();
        guard.for_each_conjunct(|term| {
            let Some((math::BinOpKind::Eq, a, z)) = term.as_binop() else {
                return;
            };
            let unknown = math::domains::source_type_guard::is_native_unknown_parameter;
            let text = |expr: &Expr| expr.as_lit().is_some_and(math::Lit::is_text);
            // Guard normalization places the acquired parameter before the literal.
            if {
                let condition = unknown(a);
                if condition {
                    normalizer_feedback::expect_condition(
                        (text(z)),
                        true,
                        "unobserved condition R458",
                    );
                }
                condition
            } {
                result.push((a.clone(), z.clone(), term.clone()));
            }
        });
        result
    }
    let last_tests = tests(&last.0);
    let mut best = None;
    for (input, literal, test) in tests(&first.0) {
        for (_, _, opposite) in last_tests
            .iter()
            .filter(|(other, value, _)| other == &input && value != &literal)
        {
            for (test, taken, fallback) in
                [(&test, &first.1, &last.1), (opposite, &last.1, &first.1)]
            {
                let candidate = b::case_when(vec![(test.clone(), taken.clone())], fallback.clone());
                let key = math::canonical_order_key(&candidate, &math::DefaultSortContext);
                if best.as_ref().is_none_or(|(best_key, _)| key < *best_key) {
                    best = Some((key, candidate));
                }
            }
        }
    }
    best.map(|(_, expression)| expression)
}

impl Completion {
    /// Domain on which the next statement still executes.
    pub(crate) fn continuing_guard(&self) -> Expr {
        match self {
            Self::Continue => b::lit_bool(true),
            Self::RegionExit(_) | Self::Throw { .. } | Self::ThrowValue(_) | Self::Return(_) => {
                b::lit_bool(false)
            }
            Self::Guarded(alternatives) => math::normalize(
                alternatives
                    .iter()
                    .filter(|a| a.outcome == CompletionOutcome::Continue)
                    .fold(b::lit_bool(false), |guard, a| b::or(guard, a.guard.clone())),
            ),
        }
    }

    /// A lexical exit leaves its locals observable at its target, unlike
    /// a method return or throw. Preserve the values on those paths.
    pub(crate) fn has_pending_region_exit(&self) -> bool {
        matches!(self, Self::RegionExit(_))
            || matches!(self, Self::Guarded(alternatives)
            if alternatives.iter().any(|item| matches!(item.outcome, CompletionOutcome::RegionExit(_))))
    }

    pub(crate) fn may_resume_with_locals(&self) -> bool {
        match self {
            Self::Continue | Self::RegionExit(_) => true,
            Self::Guarded(alternatives) => alternatives.iter().any(|item| {
                matches!(
                    item.outcome,
                    CompletionOutcome::Continue | CompletionOutcome::RegionExit(_)
                )
            }),
            _ => false,
        }
    }

    pub(crate) fn finish_region(self, target: RegionExit) -> Self {
        match self {
            Self::RegionExit(exit) if exit == target => Self::Continue,
            Self::Guarded(alternatives)
                if alternatives
                    .iter()
                    .any(|item| item.outcome == CompletionOutcome::RegionExit(target)) =>
            {
                Self::from_alternatives(
                    alternatives
                        .into_iter()
                        .map(|mut item| {
                            if item.outcome == CompletionOutcome::RegionExit(target) {
                                item.outcome = CompletionOutcome::Continue;
                            }
                            item
                        })
                        .collect(),
                )
            }
            other => other,
        }
    }

    /// Return the terminal alternatives when this completion covers the whole
    /// current domain. A guarded set with a fallthrough path is still an
    /// intermediate block state and cannot be rendered as a function result.
    pub(crate) fn terminal_alternatives(&self) -> Option<TerminalAlternatives> {
        let alternatives = self
            .clone()
            .alternatives()
            .into_iter()
            .map(|alternative| {
                let outcome = match alternative.outcome {
                    CompletionOutcome::Continue | CompletionOutcome::RegionExit(_) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:669:87", None, None),
                    CompletionOutcome::Return(value) => TerminalOutcome::Return(value),
                    CompletionOutcome::Throw { class, payload, object } => {
                        TerminalOutcome::Throw { class, payload, object }
                    }
                    CompletionOutcome::ThrowValue(value) => TerminalOutcome::ThrowValue(value),
                };
                Some(TerminalAlternative {
                    guard: alternative.guard,
                    outcome,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let guards = || alternatives.iter().map(|alternative| &alternative.guard);
        (({ normalizer_feedback::expect_condition(covers_terminal_domain(guards()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:683:10"); true })
            || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:684:16", None, None))
            .then_some(TerminalAlternatives(alternatives))
    }

    pub(crate) fn alternatives(self) -> Vec<CompletionAlternative> {
        match self {
            Self::Continue => vec![CompletionAlternative {
                guard: b::lit_bool(true),
                outcome: CompletionOutcome::Continue,
            }],
            Self::RegionExit(exit) => vec![CompletionAlternative {
                guard: b::lit_bool(true),
                outcome: CompletionOutcome::RegionExit(exit),
            }],
            Self::Return(value) => vec![CompletionAlternative {
                guard: b::lit_bool(true),
                outcome: CompletionOutcome::Return(value),
            }],
            Self::Throw {
                class,
                payload,
                object,
            } => vec![CompletionAlternative {
                guard: b::lit_bool(true),
                outcome: CompletionOutcome::Throw {
                    class,
                    payload,
                    object,
                },
            }],
            Self::ThrowValue(value) => vec![CompletionAlternative {
                guard: b::lit_bool(true),
                outcome: CompletionOutcome::ThrowValue(value),
            }],
            Self::Guarded(alternatives) => alternatives,
        }
    }

    pub(crate) fn from_alternatives(alternatives: Vec<CompletionAlternative>) -> Self {
        let alternatives = alternatives
            .into_iter()
            .filter_map(|mut alternative| {
                alternative.guard = math::normalize(alternative.guard);
                if alternative.guard.as_bool() == Some(false) {
                    return None;
                }
                alternative.outcome = normalize_outcome(alternative.outcome);
                Some(alternative)
            })
            .collect::<Vec<_>>();
        if alternatives.len() == 1 && alternatives[0].guard.as_bool() == Some(true) {
            return outcome_to_completion(
                alternatives.into_iter().next().unwrap_invariant().outcome,
            );
        }
        let covered =
            covers_terminal_domain(alternatives.iter().map(|alternative| &alternative.guard));
        if covered
            && alternatives
                .iter()
                .all(|alternative| matches!(alternative.outcome, CompletionOutcome::Continue))
        {
            return Self::Continue;
        }
        if covered {
            // Certify and extract in one pass. Non-return alternatives never
            // enter the return-only collapse, even on a covered domain.
            let returns = alternatives
                .iter()
                .map(|alternative| match &alternative.outcome {
                    CompletionOutcome::Return(value) => Some((&alternative.guard, value)),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>();
            if let Some(value) =
                returns.and_then(|returns| collapse_return_values(returns.into_iter()))
            {
                return Self::Return(value);
            }
        }
        Self::Guarded(alternatives)
    }

    /// Continue the current execution only on alternatives that still fall
    /// through. Existing returns and throws remain terminal.
    pub(crate) fn replace_continue(&self, replacement: Completion) -> Self {
        self.replace_continue_with_alternatives(replacement.alternatives())
    }

    /// Join a region's separate outcomes into the caller before folding
    /// returns. An outcome on the caller's already-abrupt paths must not
    /// survive as a dead arm hidden inside the caller's normal result.
    pub(crate) fn replace_continue_with_alternatives(
        &self,
        replacement: Vec<CompletionAlternative>,
    ) -> Self {
        let mut alternatives = Vec::new();
        for current in self.clone().alternatives() {
            if matches!(current.outcome, CompletionOutcome::Continue) {
                for next in &replacement {
                    alternatives.push(CompletionAlternative {
                        guard: math::normalize(b::and(current.guard.clone(), next.guard.clone())),
                        outcome: next.outcome.clone(),
                    });
                }
            } else {
                alternatives.push(current);
            }
        }
        Self::from_alternatives(alternatives)
    }

    /// Apply a resumed call only inside the domain in which the caller
    /// actually evaluated it. The unselected domain continues unchanged.
    pub(crate) fn on_call_domain(self, guard: Expr) -> Self {
        if guard.as_bool() == Some(true) || matches!(self, Self::Continue) {
            return self;
        }
        if guard.as_bool() == Some(false) {
            raise(
                Unexpected,
                "coverage blind spot: normalizer-engine/src/realtime_state.rs:540:12",
                None,
                None,
            )
        }
        let mut outcomes = self.alternatives();
        for item in &mut outcomes {
            item.guard = math::normalize(b::and(guard.clone(), item.guard.clone()));
        }
        outcomes.push(CompletionAlternative {
            guard: math::normalize(b::not(guard)),
            outcome: CompletionOutcome::Continue,
        });
        Self::from_alternatives(outcomes)
    }

    /// Resume the caller after a normal return from this frame. Exceptional
    /// alternatives remain terminal and keep their guards. This is the frame
    /// boundary operation that lets a nested call contribute a value without
    /// terminating the caller's own completion channel.
    pub(crate) fn resume_after_normal_return(&self) -> Self {
        let alternatives = self
            .clone()
            .alternatives()
            .into_iter()
            .map(|alternative| CompletionAlternative {
                guard: alternative.guard,
                outcome: match alternative.outcome {
                    CompletionOutcome::Return(_) => CompletionOutcome::Continue,
                    outcome => outcome,
                },
            })
            .collect();
        Self::from_alternatives(alternatives)
    }

    /// Turn a nullable operation into two realtime outcomes. The null domain
    /// terminates with the supplied exception and only the non-null domain may
    /// continue to the next statement.
    pub(crate) fn replace_continue_with_throw(
        &self,
        guard: Expr,
        class: impl Into<String>,
    ) -> Self {
        let guard = math::normalize(guard);
        let replacement = Self::from_alternatives(vec![
            CompletionAlternative {
                guard: guard.clone(),
                outcome: CompletionOutcome::Throw {
                    class: class.into(),
                    payload: None,
                    object: None,
                },
            },
            CompletionAlternative {
                guard: math::normalize(b::not(guard)),
                outcome: CompletionOutcome::Continue,
            },
        ]);
        self.replace_continue(replacement)
    }
}

fn normalize_outcome(outcome: CompletionOutcome) -> CompletionOutcome {
    match outcome {
        CompletionOutcome::Continue => CompletionOutcome::Continue,
        CompletionOutcome::RegionExit(exit) => CompletionOutcome::RegionExit(exit),
        CompletionOutcome::Return(value) => CompletionOutcome::Return(math::normalize(value)),
        CompletionOutcome::ThrowValue(value) => CompletionOutcome::ThrowValue(value),
        CompletionOutcome::Throw {
            class,
            payload,
            object,
        } => CompletionOutcome::Throw {
            class,
            payload: payload.map(math::normalize),
            object,
        },
    }
}

fn outcome_to_completion(outcome: CompletionOutcome) -> Completion {
    match outcome {
        CompletionOutcome::Continue => Completion::Continue,
        CompletionOutcome::RegionExit(exit) => Completion::RegionExit(exit),
        CompletionOutcome::Return(value) => Completion::Return(value),
        CompletionOutcome::ThrowValue(value) => Completion::ThrowValue(value),
        CompletionOutcome::Throw {
            class,
            payload,
            object,
        } => Completion::Throw {
            class,
            payload,
            object,
        },
    }
}

fn coverage<'a>(guards: impl Iterator<Item = &'a Expr>) -> Expr {
    math::normalize(guards.cloned().fold(b::lit_bool(false), b::or))
}

fn covers_terminal_domain<'a>(guards: impl Iterator<Item = &'a Expr> + Clone) -> bool {
    use math::BinOpKind::{And, Or};

    // A short-circuit Boolean CASE is an acquired predicate's truth
    // partition. Expand it exclusively for this coverage certificate,
    // never for execution, publication, or observation ordering.
    fn proof_guard(value: &Expr, budget: &mut usize) -> Expr {
        if !value.has_case_when() {
            return value.clone();
        }
        if *budget == 0 {
            normalizer_feedback::capacity(
                "terminal domain proof exhausted its CASE expansion budget",
            );
        }
        *budget -= 1;
        // Start at the true fallback and rebuild first-match semantics
        // from the last arm backwards. The input is a checked host Boolean.
        if let Some((arms, fallback)) = value.as_total_case_when() {
            if arms.len() > *budget {
                {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN realtime_state:894:17:894:37:L",
                        None,
                        None,
                    )
                };
            }
            *budget -= arms.len();
            let mut suffix = proof_guard(fallback, budget);
            for (condition, selected) in arms.iter().rev() {
                let condition = proof_guard(condition, budget);
                let selected = proof_guard(selected, budget);
                suffix = match (selected.as_bool(), suffix.as_bool()) {
                    (Some(true), _) => b::or(condition, suffix),
                    (Some(false), _) => b::and(b::not(condition), suffix),
                    (_, Some(true)) => b::or(b::not(condition), selected),
                    (_, Some(false)) => b::and(condition, selected),
                    _ => b::or(
                        b::and(condition.clone(), selected),
                        b::and(b::not(condition), suffix),
                    ),
                };
            }
            return suffix;
        }
        if let Some((math::UnaryOpKind::Not, operand)) = value.as_unary_op() {
            return b::not(proof_guard(operand, budget));
        }
        if let Some((op @ (And | Or), left, right)) = value.as_binop() {
            return b::binop_public(op, proof_guard(left, budget), proof_guard(right, budget));
        } else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFB realtime_state:917:16:917:52:F",
                None,
                None,
            )
        }
        value.clone()
    }

    if coverage(guards.clone()).as_bool() == Some(true) {
        return true;
    }
    if b::conditions_cover_all(&guards.clone().cloned().collect::<Vec<_>>()) {
        return true;
    }
    let guards = guards.collect::<Vec<_>>();
    if !guards.iter().any(|guard| guard.has_case_when()) {
        return false;
    }
    normalizer_feedback::assert_invariant!(
        !guards.iter().any(|guard| guard.may_observe_sql_unknown()),
        "source completion coverage uses host Boolean guards"
    );
    let mut budget = 32;
    let proof = guards
        .iter()
        .map(|guard| proof_guard(guard, &mut budget))
        .collect::<Vec<_>>();
    ({
        if proof
            .iter()
            .zip(guards)
            .any(|(candidate, original)| candidate != original)
        {
            true
        } else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN realtime_state:956:5:959:60:F",
                None,
                None,
            )
        }
    }) && (coverage(proof.iter()).as_bool() == Some(true) || b::conditions_cover_all(&proof))
}

fn collapse_return_values<'a>(
    mut returns: impl DoubleEndedIterator<Item = (&'a Expr, &'a Expr)>,
) -> Option<Expr> {
    let (last_guard, last_value) = returns.next_back()?;
    // Coverage was proved for the whole ordered set. Normalize one CASE
    // in that scope, not a right-fold of artificial binary domains whose
    // fallback would also run on a previously matched path.
    let branches: Vec<_> = returns
        .map(|(guard, value)| (guard.clone(), value.clone()))
        .collect();
    // With exactly two covered outcomes the first guard and its fallback
    // really are a complete binary choice, so CF-04 applies directly.
    if let [(condition, value)] = branches.as_slice() {
        let joined = join_value(condition.clone(), value.clone(), last_value.clone());
        let value = split_selected_text_return(&joined).unwrap_or(joined);
        return Some(math::normalize::factor_acquired_array_total(&value).unwrap_or(value));
    }
    // All covered outcomes are returns. After the preceding arms miss,
    // their complement is exactly the last outcome's first-match domain.
    // Do not recheck its guard or move any earlier receipt observation.
    let factored = math::normalize::covered_return_selector_candidate(
        &branches,
        &(last_guard.clone(), last_value.clone()),
    );
    let complete = math::normalize(b::case_when(branches, last_value.clone()));
    let Some(factored) = factored.map(math::normalize) else {
        return Some(complete);
    };
    Some(
        if math::canonical_order_compare(&factored, &complete, &math::DefaultSortContext).is_lt() {
            factored
        } else {
            complete
        },
    )
}

#[derive(Clone, Debug, PartialEq)]
enum StoreSlot {
    Field(String),
    Index(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StoreEntry {
    pub(crate) guard: Expr,
    pub(crate) reference: Expr,
    slot: StoreSlot,
    pub(crate) value: Expr,
}

impl StoreEntry {
    pub(crate) fn has_field(&self, field: &str) -> bool {
        matches!(&self.slot, StoreSlot::Field(name) if name == field)
    }

    pub(crate) fn index(&self) -> &Expr {
        let StoreSlot::Index(index) = &self.slot else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1012:55", None, None)
        };
        index
    }
}

/// Path-local symbolic storage for stack slots and heap fields.
///
/// A branch owns a cloned store while it executes. `join` then prefixes each
/// branch entry with its path guard. Reads fold the latest guarded assignment
/// first and keep an uncovered read unresolved instead of inventing a default.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SymbolicStore {
    entries: Vec<StoreEntry>,
}

/// A fresh external value and the identity used to publish that occurrence.
/// Keep arbitrary symbolic expressions out of effect receipt slots.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EffectReceipt {
    binding_id: u64,
    response: Expr,
}

impl EffectReceipt {
    pub(super) fn tagged(binding_id: u64) -> Self {
        Self {
            binding_id,
            response: b::external_completion(binding_id),
        }
    }

    pub(super) fn binding_id(&self) -> u64 {
        self.binding_id
    }
    pub(super) fn response(&self) -> &Expr {
        &self.response
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Acquisition {
    Clock,
    Sql {
        sources: BTreeSet<String>,
        after: Vec<(u64, Expr)>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FieldWriteTarget {
    EntryState(Vec<String>),
    Parameter(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum EffectOperation {
    Acquire {
        acquisition: Acquisition,
        binding_id: u64,
    },
    Port {
        id: String,
        receipt: EffectReceipt,
        completion: Arc<PortSpec>,
        declaration: Arc<PortDeclaration>,
        source_identity: Option<String>,
    },
    Sql {
        statement: super::business_sql::SqlEffect,
        receipt: EffectReceipt,
    },
    StateWrite {
        target: FieldWriteTarget,
        value: Expr,
    },
    ParameterRecordWrite {
        target: String,
        fields: Vec<String>,
    },
    ArrayWrite {
        root: String,
        index: i64,
        value: Expr,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EffectEvent {
    pub(crate) guard: Expr,
    pub(crate) sequence: usize,
    pub(crate) operation: EffectOperation,
    pub(crate) callsite: String,
    args: Vec<Expr>,
}

impl EffectEvent {
    pub(crate) fn arguments(&self) -> &[Expr] {
        match &self.operation {
            EffectOperation::StateWrite { value, .. }
            | EffectOperation::ArrayWrite { value, .. } => std::slice::from_ref(value),
            EffectOperation::Port { .. }
            | EffectOperation::Sql { .. }
            | EffectOperation::ParameterRecordWrite { .. }
            | EffectOperation::Acquire { .. } => &self.args,
        }
    }
}

/// Ordered, guarded observations and S events at their execution point.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EffectSequence {
    events: Vec<EffectEvent>,
}

impl EffectSequence {
    fn push_live(&mut self, mut event: EffectEvent) {
        event.guard = math::normalize(event.guard);
        if event.guard.as_bool() != Some(false) {
            self.events.push(event);
        }
    }

    pub(super) fn acquire(&mut self, guard: Expr, acquisition: Acquisition, binding_id: u64) {
        self.push_live(EffectEvent {
            sequence: self.events.len(),
            guard,
            operation: EffectOperation::Acquire {
                acquisition,
                binding_id,
            },
            callsite: String::new(),
            args: vec![],
        });
    }

    pub(super) fn record_port(
        &mut self,
        guard: Expr,
        operation: impl Into<String>,
        callsite: impl Into<String>,
        args: Vec<Expr>,
        receipt: EffectReceipt,
        contract: &CheckedPort,
    ) {
        self.record_port_occurrence(
            guard,
            operation.into(),
            callsite.into(),
            args,
            receipt,
            contract,
            None,
        );
    }

    pub(super) fn record_port_occurrence(
        &mut self,
        guard: Expr,
        id: String,
        callsite: String,
        args: Vec<Expr>,
        receipt: EffectReceipt,
        contract: &CheckedPort,
        source_identity: Option<String>,
    ) {
        self.push_live(EffectEvent {
            guard,
            sequence: self.events.len(),
            operation: EffectOperation::Port {
                id,
                receipt,
                completion: contract.completion.clone(),
                declaration: contract.declaration.clone(),
                source_identity,
            },
            callsite,
            args,
        });
    }

    pub(super) fn record_sql(
        &mut self,
        guard: Expr,
        statement: super::business_sql::SqlEffect,
        args: Vec<Expr>,
        receipt: EffectReceipt,
    ) {
        self.push_live(EffectEvent {
            sequence: self.events.len(),
            guard,
            operation: EffectOperation::Sql { statement, receipt },
            callsite: String::new(),
            args,
        });
    }

    pub(super) fn write_state(&mut self, guard: Expr, target: &[String], value: Expr) {
        self.write_field(guard, FieldWriteTarget::EntryState(target.to_vec()), value);
    }

    pub(super) fn write_parameter_field(&mut self, guard: Expr, target: String, value: Expr) {
        self.write_field(guard, FieldWriteTarget::Parameter(target), value);
    }

    pub(super) fn write_parameter_record(
        &mut self,
        guard: Expr,
        target: String,
        snapshot: Vec<(String, Expr)>,
    ) {
        let (fields, args) = snapshot.into_iter().unzip();
        self.push_live(EffectEvent {
            sequence: self.events.len(),
            operation: EffectOperation::ParameterRecordWrite { target, fields },
            guard,
            args,
            callsite: String::new(),
        });
    }

    fn write_field(&mut self, guard: Expr, target: FieldWriteTarget, value: Expr) {
        self.push_live(EffectEvent {
            sequence: self.events.len(),
            operation: EffectOperation::StateWrite { target, value },
            guard,
            args: Vec::new(),
            callsite: String::new(),
        });
    }

    pub(super) fn write_array(&mut self, guard: Expr, root: String, index: i64, value: Expr) {
        self.push_live(EffectEvent {
            sequence: self.events.len(),
            operation: EffectOperation::ArrayWrite { root, index, value },
            guard,
            args: Vec::new(),
            callsite: String::new(),
        });
    }

    /// Simplify the new effects at a control-flow join. Previously observed
    /// events remain an immutable prefix shared by other live paths.
    pub(super) fn merge_writes_since(&mut self, start: usize) {
        if !self
            .events
            .get(start..)
            .expect_invariant("effect join starts at a recorded ledger boundary")
            .iter()
            .any(|event| matches!(event.operation, EffectOperation::StateWrite { .. }))
        {
            return;
        }
        let mut previous_writes = std::collections::BTreeMap::<FieldWriteTarget, usize>::new();
        let suffix = self.events.split_off(start);
        for mut event in suffix {
            if let EffectOperation::StateWrite { target, .. } = &event.operation {
                if let Some(&previous) = previous_writes.get(target) {
                    let prior = self
                        .events
                        .get(previous)
                        .expect_invariant("a write index identifies an existing effect");
                    // Moving this write earlier is valid only when every
                    // intervening event is absent on this write's path.
                    if prior.arguments() == event.arguments()
                        && self
                            .events
                            .get(previous..)
                            .expect_invariant("a write index starts an existing effect suffix")
                            .iter()
                            .all(|other| {
                                math::normalize(b::and(other.guard.clone(), event.guard.clone()))
                                    .as_bool()
                                    == Some(false)
                            })
                    {
                        let guard = math::normalize(b::or(prior.guard.clone(), event.guard));
                        self.events
                            .get_mut(previous)
                            .expect_invariant("a write index identifies an existing effect")
                            .guard = guard;
                        continue;
                    }
                }
                previous_writes.insert(target.clone(), self.events.len());
            } else {
                // Calls can observe the state at their original position.
                previous_writes.clear();
            }
            event.sequence = self.events.len();
            self.events.push(event);
        }
    }

    /// Slots count acquired observations of either kind, not writes that
    /// may be coalesced at joins. Extending the ledger preserves its prefix.
    pub(super) fn observation_identities(
        &self,
    ) -> impl Iterator<Item = (u64, math::ObservationIdentity)> + '_ {
        self.events
            .iter()
            .filter_map(|event| match &event.operation {
                EffectOperation::Acquire { binding_id, .. } => Some((*binding_id, false)),
                EffectOperation::Port { receipt, .. } | EffectOperation::Sql { receipt, .. } => {
                    Some((receipt.binding_id(), true))
                }
                EffectOperation::StateWrite { .. }
                | EffectOperation::ParameterRecordWrite { .. }
                | EffectOperation::ArrayWrite { .. } => None,
            })
            .enumerate()
            .map(|(slot, (id, receipt))| {
                let identity = if receipt {
                    math::ObservationIdentity::Receipt(slot)
                } else {
                    math::ObservationIdentity::RuntimeObservation(slot)
                };
                (id, identity)
            })
    }

    fn event_failure_contract(event: &EffectEvent) -> Option<(u64, Vec<&str>)> {
        match &event.operation {
            EffectOperation::Port {
                receipt,
                completion,
                ..
            } if !completion.exceptions.is_empty() => Some((
                receipt.binding_id(),
                completion.exceptions.iter().map(String::as_str).collect(),
            )),
            EffectOperation::Sql { statement, receipt } => {
                Some((receipt.binding_id(), vec![statement.exception()]))
            }
            _ => None,
        }
    }

    pub(crate) fn total_failure_contracts(&self) -> impl Iterator<Item = (u64, Vec<&str>)> + '_ {
        self.events
            .iter()
            .filter(|event| event.guard.as_bool() == Some(true))
            .filter_map(Self::event_failure_contract)
    }

    pub(crate) fn failure_classes_on_path(
        &self,
        binding: u64,
        domain: Option<&Expr>,
    ) -> Option<Vec<&str>> {
        self.events.iter().find_map(|event| {
            let receipt = match &event.operation {
                EffectOperation::Port { receipt, .. } | EffectOperation::Sql { receipt, .. } => {
                    receipt
                }
                _ => return None,
            };
            if receipt.binding_id() != binding {
                return None;
            }
            let acquired = event.guard.as_bool() == Some(true)
                || domain.is_some_and(|domain| {
                    normalizer_feedback::assert_invariant!(
                        !domain.may_observe_sql_unknown(),
                        "source receipt acquisition uses host Boolean guards"
                    );
                    {
                        normalizer_feedback::expect_condition(
                            (domain.as_bool() != Some(false)),
                            true,
                            "unobserved condition R461",
                        );
                        b::path_implies(domain, &event.guard)
                    }
                });
            if !acquired {
                raise(
                    Unexpected,
                    "coverage blind spot: normalizer-engine/src/realtime_state.rs:1096:16",
                    None,
                    None,
                )
            }
            let (_, mut classes) = Self::event_failure_contract(event)?;
            if let Some(domain) = domain.filter(|domain| !domain.may_observe_sql_unknown()) {
                // A declared failure still exists on the original call. It
                // is excluded only from this later observation's live domain.
                classes.retain(|class| {
                    let failed =
                        math::domains::completion::is_throw(receipt.response().clone(), class);
                    !b::path_implies(domain, &b::not(failed))
                });
            }
            Some(classes)
        })
    }

    pub(crate) fn events(&self) -> &[EffectEvent] {
        &self.events
    }
}

impl SymbolicStore {
    pub(crate) fn store_guarded(
        &mut self,
        guard: Expr,
        reference: Expr,
        field: impl Into<String>,
        value: Expr,
    ) {
        self.store_slot(guard, reference, StoreSlot::Field(field.into()), value);
    }

    pub(crate) fn store_index(&mut self, guard: Expr, reference: Expr, index: Expr, value: Expr) {
        self.store_slot(guard, reference, StoreSlot::Index(index), value);
    }

    fn store_slot(&mut self, guard: Expr, reference: Expr, slot: StoreSlot, value: Expr) {
        self.entries.push(StoreEntry {
            guard: math::normalize(guard),
            reference,
            slot,
            value,
        });
    }

    // A declared initial value exists even when no write reaches the read.
    pub(crate) fn read_with_initial(
        &self,
        reference: &Expr,
        field: &str,
        path: &Expr,
        initial: Expr,
    ) -> Expr {
        self.read_matching_with_initial(field, path, initial, |candidate| {
            (candidate == reference).then(|| b::lit_bool(true))
        })
    }

    pub(crate) fn read_matching_with_initial(
        &self,
        field: &str,
        path: &Expr,
        initial: Expr,
        mut aliases: impl FnMut(&Expr) -> Option<Expr>,
    ) -> Expr {
        Self::read_slot(&self.entries, path, initial, |entry| {
            if !entry.has_field(field) {
                return None;
            }
            aliases(&entry.reference).map(|identity| {
                if b::path_implies(path, &entry.guard) {
                    identity
                } else {
                    b::and(entry.guard.clone(), identity)
                }
            })
        })
    }

    pub(crate) fn read_index(
        &self,
        reference: &Expr,
        index: &Expr,
        path: &Expr,
        initial: Expr,
    ) -> Expr {
        self.read_index_before(self.entries.len(), reference, index, path, initial)
    }

    pub(crate) fn read_index_before(
        &self,
        before: usize,
        reference: &Expr,
        index: &Expr,
        path: &Expr,
        initial: Expr,
    ) -> Expr {
        Self::read_slot(&self.entries[..before], path, initial, |entry| {
            if &entry.reference != reference {
                return None;
            }
            let written = entry.index();
            if written == index {
                return Some(entry.guard.clone());
            }
            // A symbolic write index may depend on an acquisition that
            // only happened on the write's path.
            let equal = b::eq(written.clone(), index.clone());
            Some(if b::path_implies(path, &entry.guard) {
                equal
            } else {
                b::case_when(vec![(entry.guard.clone(), equal)], b::lit_bool(false))
            })
        })
    }

    // Newest matching writes take priority over earlier ones.
    fn read_slot(
        entries: &[StoreEntry],
        path: &Expr,
        initial: Expr,
        mut matches: impl FnMut(&StoreEntry) -> Option<Expr>,
    ) -> Expr {
        let mut branches = Vec::new();
        for entry in entries.iter().rev() {
            let Some(guard) = matches(entry).map(math::normalize) else {
                continue;
            };
            if guard.as_bool() == Some(false) || b::path_implies(path, &b::not(guard.clone())) {
                continue;
            }
            if guard.as_bool() == Some(true) || b::path_implies(path, &guard) {
                return Self::apply_writes(branches, math::normalize(entry.value.clone()));
            }
            branches.push((guard, entry.value.clone()));
        }
        Self::apply_writes(branches, initial)
    }

    fn apply_writes(branches: Vec<(Expr, Expr)>, initial: Expr) -> Expr {
        branches
            .into_iter()
            .rev()
            .fold(initial, |old, (guard, value)| join_value(guard, value, old))
    }

    pub(crate) fn entries(&self) -> &[StoreEntry] {
        &self.entries
    }
}

/// Join two values at the first common continuation of a branch.
///
/// The result is normalized immediately.  Callers pass expressions whose
/// local bindings have already been substituted, so a source local name can
/// never become an atom in the merged value.
pub(crate) fn join_value(condition: Expr, then_value: Expr, else_value: Expr) -> Expr {
    math::normalize(b::case_when(vec![(condition, then_value)], else_value))
}

fn canonicalize_realtime_case(expression: Expr) -> Expr {
    let Some((last, earlier)) = expression.as_case_when().and_then(|arms| arms.split_last()) else {
        return expression;
    };
    // Finish the whole CASE under the shared rules. The last two arms of
    // a multi-arm chain are not a free-standing binary decision: the
    // earlier arms delimit their remaining domain and priority.
    let expression = math::normalize(b::normal_return_case_when(earlier.to_vec(), last.clone()));
    math::normalize::factor_acquired_array_total(&expression).unwrap_or(expression)
}

// A type test and a text result can share the selector of an already
// acquired reference. Flatten the selected text arms only as a cheaper
// presentation of that same guarded result.
fn split_selected_text_return(expression: &Expr) -> Option<Expr> {
    let ([(guard, value)], fallback) = expression.as_total_case_when()? else {
        return None;
    };
    let ([(selector, yes)], no) = guard.as_total_case_when()? else {
        return None;
    };
    let text_gate = |guard: &Expr| {
        let Some((math::BinOpKind::Eq, a, z)) = guard.as_binop() else {
            return false;
        };
        [(a, z), (z, a)].into_iter().any(|(tag, test)| {
            matches!(tag.as_lit(), Some(math::Lit::Str(name)) if ({ normalizer_feedback::expect_condition(name == "string", true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1553:66"); true }))
                && test.as_call().is_some_and(|(key, args)| {
                    ({ normalizer_feedback::expect_condition(math::func_name(key) == math::domains::source_type_guard::TYPEOF, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1574:21"); true })
                        && matches!(args, [value] if matches!(value.as_sym_var(),
                            Some(math::SymVarOrigin::Parameter { .. })))
                })
        })
    };
    if !matches!(selector.as_sym_var(),
        Some(math::SymVarOrigin::Parameter { primitive_type, .. }) if ({ normalizer_feedback::expect_condition(primitive_type == "boolean", true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1562:71"); true }))
        || !text_gate(yes)
        || ({
            normalizer_feedback::expect_condition(!text_gate(no), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1583:12");
            false
        })
    {
        return None;
    }
    let (math::BinOpKind::Add, prefix, selected) = value.as_binop()? else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1587:75", None, None)
    };
    let ([(value_selector, first)], second) = selected.as_total_case_when()? else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1590:83", None, None)
    };
    if ({
        normalizer_feedback::expect_condition(value_selector != selector, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1593:8");
        false
    }) || ({
        normalizer_feedback::expect_condition(!prefix.as_lit().is_some_and(math::Lit::is_text), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1593:38");
        false
    }) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/realtime_state.rs:1593:87", None, None)
    }
    let candidate = math::normalize(b::case_when(
        vec![
            (
                b::and(selector.clone(), yes.clone()),
                b::add(prefix.clone(), first.clone()),
            ),
            (
                b::and(b::not(selector.clone()), no.clone()),
                b::add(prefix.clone(), second.clone()),
            ),
        ],
        fallback.clone(),
    ));
    math::canonical_order_compare(&candidate, expression, &math::DefaultSortContext)
        .is_lt()
        .then_some(candidate)
}

/// Join two completion outcomes at their earliest common continuation.
///
/// Outcomes with the same completion kind can be merged symbolically. Mixed
/// terminal kinds stay in one guarded completion instead of being discarded.
/// The guard is the branch condition that led to the outcome, so later catch
/// dispatch can consume only the alternatives it accepts.
pub(crate) fn join_completion(
    condition: Expr,
    then_completion: Completion,
    else_completion: Completion,
) -> Completion {
    match (then_completion, else_completion) {
        (Completion::Continue, Completion::Continue) => Completion::Continue,
        (Completion::Return(then_value), Completion::Return(else_value)) => {
            Completion::Return(join_value(condition, then_value, else_value))
        }
        (then_completion, else_completion) => {
            let condition = math::normalize(condition);
            let inverse = math::normalize(b::not(condition.clone()));
            let alternatives = then_completion
                .alternatives()
                .into_iter()
                .map(|alternative| CompletionAlternative {
                    guard: math::normalize(b::and(condition.clone(), alternative.guard)),
                    outcome: alternative.outcome,
                })
                .chain(
                    else_completion
                        .alternatives()
                        .into_iter()
                        .map(|alternative| CompletionAlternative {
                            guard: math::normalize(b::and(inverse.clone(), alternative.guard)),
                            outcome: alternative.outcome,
                        }),
                )
                .collect();
            Completion::from_alternatives(alternatives)
        }
    }
}
