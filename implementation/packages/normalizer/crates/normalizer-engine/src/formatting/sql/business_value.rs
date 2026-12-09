use super::FormatCtx;
use math::{builder as b, BinOpKind, Expr, SymVarOrigin};
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
fn direct_input(value: &Expr, ctx: &FormatCtx) -> bool {
    let Some(SymVarOrigin::Parameter {
        name,
        primitive_type,
    }) = value.as_sym_var()
    else {
        return false;
    };
    if !matches!(primitive_type.as_str(), "integer" | "boolean" | "text")
        || name.starts_with('$')
        || name.contains(['.', '[', ']'])
    {
        return false;
    }
    // Source output is closed against these inputs before handing it to the business planner.
    let inputs = ctx
        .business_inputs
        .as_ref()
        .expect_invariant("business value needs declared inputs");
    normalizer_feedback::assert_invariant!(
        inputs.contains_key(name),
        "business value input must be declared"
    );
    true
}

fn total_value(value: &Expr, ctx: &FormatCtx, row: Option<&str>) -> bool {
    if value.as_lit().is_some() || direct_input(value, ctx) {
        return true;
    }
    if let Some(alias) = value.as_row_value() {
        return row == Some(alias);
    }
    if let Some((_, operand)) = value.as_unary_op() {
        return total_value(operand, ctx, row);
    }
    if let Some((_, left, right)) = value.as_binop() {
        return total_value(left, ctx, row) && total_value(right, ctx, row);
    }
    if let Some((arms, otherwise)) = value.as_total_case_when() {
        return arms
            .iter()
            .all(|(guard, value)| total_value(guard, ctx, row) && total_value(value, ctx, row))
            && total_value(otherwise, ctx, row);
    }
    value
        .as_array_lit()
        .is_some_and(|items| items.iter().all(|item| total_value(item, ctx, row)))
}

pub(super) fn closed_candidate(value: &Expr, ctx: &FormatCtx) -> bool {
    use math::{
        domains::relation::{BaseOrigin, RelationExpr},
        RelationAggregateKind,
    };
    if total_value(value, ctx, None) {
        return true;
    }
    // A SUM can be shared as a whole only over the exact same acquired
    // input sequence. Its row binder never participates in outer sharing.
    if let Some((
        RelationAggregateKind::Sum,
        RelationExpr::Base {
            name,
            alias,
            origin: BaseOrigin::Sequence,
        },
        Some(select),
        None,
    )) = value.as_relation_aggregate()
    {
        return ({
            normalizer_feedback::expect_condition(
                (!name.starts_with('$')),
                true,
                "unobserved condition R227",
            );
            ctx.scalar_arrays.contains(name)
        }) && total_value(select, ctx, Some(alias));
    }
    false
}

fn with_value_plan(
    value: &Expr,
    ctx: &mut FormatCtx,
    render: impl FnOnce(&Expr, &mut FormatCtx) -> String,
) -> String {
    if !value.has_case_when() && ctx.relation_scope.slots.is_empty() {
        return render(value, ctx);
    }
    let external = ctx.observation_identities().clone();
    let first = ctx.scoped_plans.is_none();
    if first {
        ctx.scoped_plans = Some(super::scoped_relation::ScopedPlans {
            external: external.clone(),
            plans: Default::default(),
        });
    }
    let domain = ctx.active_relation_domain();
    let plan =
        ctx.canonical_value_plan(value, &external, &domain, &ctx.relation_scope.member_order);
    // A CHOOSE source and fallback are not part of its YIELD domain.
    // Install LET definitions only after the pre-rewrite value has selected
    // its member bindings; simplification must not erase an acquisition.
    let result = ctx.in_relation_scope(value, |ctx| {
        let mut definitions = Vec::new();
        for (slot, expression) in plan.definitions.into_iter().enumerate() {
            let name = format!("$l_{slot}");
            definitions.push(ctx.format_let_definition(&name, &expression));
            ctx.display_business_value(expression, name);
        }
        let payload = render(&plan.payload, ctx);
        for _ in &definitions {
            ctx.forget_business_value();
        }
        if definitions.is_empty() {
            payload
        } else {
            format!("{}\nIN {payload}", definitions.join("\n"))
        }
    });
    if first {
        ctx.scoped_plans = None;
    }
    result
}

pub(crate) fn format_value(value: &Expr, ctx: &mut FormatCtx) -> String {
    let content = math::text_content(value);
    with_value_plan(&content, ctx, super::format_expr_with_ctx)
}

/// Expand first-match domains only for a proof. The emitted expression
/// still has to protect each observation in its original available domain.
fn proof_boolean_domain(value: &Expr, budget: &mut usize) -> Option<Expr> {
    *budget = budget.checked_sub(1)?;
    if let Some((arms, otherwise)) = value.as_total_case_when() {
        let mut remaining = b::lit_bool(true);
        let mut selected = b::lit_bool(false);
        for (test, branch) in arms {
            let test = proof_boolean_domain(test, budget)?;
            let branch = proof_boolean_domain(branch, budget)?;
            selected = b::or(
                selected,
                b::and(b::and(remaining.clone(), test.clone()), branch),
            );
            remaining = b::and(remaining, b::not(test));
        }
        return Some(b::or(
            selected,
            b::and(remaining, proof_boolean_domain(otherwise, budget)?),
        ));
    }
    if let Some((math::UnaryOpKind::Not, operand)) = value.as_unary_op() {
        return Some(b::not(proof_boolean_domain(operand, budget)?));
    }
    if let Some((op @ (BinOpKind::And | BinOpKind::Or), left, right)) = value.as_binop() {
        return Some(b::binop_public(
            op,
            proof_boolean_domain(left, budget)?,
            proof_boolean_domain(right, budget)?,
        ));
    }
    Some(value.clone())
}

/// A short-circuit candidate must be safe to observe, not merely algebraically
/// equivalent on total Boolean values.
pub(super) fn receipts_available(value: &Expr, domain: Option<&Expr>, ctx: &FormatCtx) -> bool {
    use math::domains::completion;
    let proves = |requirement: &Expr| {
        domain.is_some_and(|active| {
            if b::path_implies(active, requirement) {
                return true;
            }
            if !active.has_case_when() && !requirement.has_case_when() {
                return false;
            }
            normalizer_feedback::expect_condition(
                !active.may_observe_sql_unknown(), true, "unobserved condition R229",
            );
            // The acquisition predicate and the observed path may encode
            // the same first-match domains with different CASE shapes.
            let mut budget = 32;
            let proof = proof_boolean_domain(active, &mut budget)
                .zip(proof_boolean_domain(requirement, &mut budget));
            proof.is_some_and(|(premise, conclusion)| {
                (premise != *active || ({ normalizer_feedback::expect_condition(conclusion != *requirement, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/business_value.rs:193:40"); true }))
                    && b::path_implies(&math::normalize(premise), &math::normalize(conclusion))
            })
        })
    };
    let mut available = true;
    value.walk_pruned(&mut |node| {
        if !available {
            return false;
        }
        if let Some((arms, otherwise)) = node.as_total_case_when() {
            let mut remaining = domain.cloned().unwrap_or_else(|| b::lit_bool(true));
            for (test, selected) in arms {
                if !receipts_available(test, Some(&remaining), ctx) { raise(Unexpected, "coverage blind spot: normalizer-engine/src/formatting/sql/business_value.rs:176:20", None, None) }
                let (arm_domain, next) = super::observation_arm_domains(&remaining, test);
                if !receipts_available(selected, Some(&arm_domain), ctx) { raise(Unexpected, "coverage blind spot: normalizer-engine/src/formatting/sql/business_value.rs:181:20", None, None) }
                remaining = next;
            }
            available = receipts_available(otherwise, Some(&remaining), ctx);
            return false;
        }
        if let Some(SymVarOrigin::External { binding_id, .. }) = node.as_sym_var() {
            if let Some(issued) = ctx.business_receipt_guards.get(binding_id) {
                available &= proves(issued);
            }
        }
        if let Some((key, args)) = node.as_call() {
            let registered = math::func_name(key);
            match (completion::output_name(&registered), args) {
                ("completion.value", [response]) => {
                    let Some(SymVarOrigin::External { binding_id, .. }) = response.as_sym_var()
                    else {
                        normalizer_feedback::unreachable!(
                            "a completion value keeps its external receipt operand"
                        );
                    };
                    if let Some(normal) = ctx.business_normal_completions.get(binding_id) {
                        available &= proves(normal);
                    }
                }
                _ => {}
            }
        }
        available
    });
    available
}

#[derive(Clone, Copy)]
enum ShortCircuit {
    And,
    Or,
}

impl ShortCircuit {
    fn from_op(op: BinOpKind) -> Option<Self> {
        match op {
            BinOpKind::And => Some(Self::And),
            BinOpKind::Or => Some(Self::Or),
            _ => None,
        }
    }
}

fn selected_domain(op: ShortCircuit, guard: &Expr, domain: Option<&Expr>) -> Expr {
    let selected = match op {
        ShortCircuit::And => guard.clone(),
        ShortCircuit::Or => math::normalize(b::not(guard.clone())),
    };
    match domain {
        Some(domain) => math::normalize(b::and(domain.clone(), selected)),
        None => selected,
    }
}

fn is_safe(value: &Expr, domain: Option<&Expr>, ctx: &FormatCtx) -> bool {
    if receipts_available(value, domain, ctx) {
        return true;
    }
    value.as_binop().is_some_and(|(op, left, right)| {
        ShortCircuit::from_op(op).is_some_and(|short| {
            lazy_operands(short, left, right, domain, ctx).is_some()
                || plan_short_circuit(op, left, right, domain, ctx).is_some()
        })
    })
}

fn lazy_operands<'a>(
    op: ShortCircuit,
    left: &'a Expr,
    right: &'a Expr,
    domain: Option<&Expr>,
    ctx: &FormatCtx,
) -> Option<(&'a Expr, &'a Expr, Expr)> {
    for (guard, value) in [(left, right), (right, left)] {
        if is_safe(guard, domain, ctx) {
            let selected = selected_domain(op, guard, domain);
            if is_safe(value, Some(&selected), ctx) {
                return Some((guard, value, selected));
            }
        }
    }
    None
}

/// Select a safe first-match order when the syntax tree separates a read
/// from its prerequisite. Only host Boolean operators admit this rewrite.
fn plan_short_circuit(
    op: BinOpKind,
    left: &Expr,
    right: &Expr,
    domain: Option<&Expr>,
    ctx: &FormatCtx,
) -> Option<Expr> {
    fn collect<'a>(op: BinOpKind, value: &'a Expr, terms: &mut Vec<&'a Expr>) {
        if let Some((inner, left, right)) = value.as_binop() {
            if inner == op {
                collect(op, left, terms);
                collect(op, right, terms);
                return;
            }
        }
        terms.push(value);
    }
    let mut terms = Vec::new();
    collect(op, left, &mut terms);
    collect(op, right, &mut terms);
    if terms.iter().any(|expr| expr.may_observe_sql_unknown()) {
        raise(
            Unexpected,
            "coverage blind spot: normalizer-engine/src/formatting/sql/business_value.rs:296:8",
            None,
            None,
        )
    }
    let and = op == BinOpKind::And;
    let stop = b::lit_bool(!and);
    let mut remaining = domain.cloned().unwrap_or_else(|| b::lit_bool(true));
    let mut guards = Vec::new();
    let order = ctx.bound_order();
    terms.sort_by(|a, z| math::canonical_order_compare(a, z, &order));
    while !terms.is_empty() {
        let index = terms
            .iter()
            .position(|term| receipts_available(term, Some(&remaining), ctx))?;
        let term = terms.remove(index);
        let (yes, no) = super::observation_arm_domains(&remaining, term);
        remaining = if and { yes } else { no };
        guards.push(term.clone());
    }
    let fallback = guards.pop()?;
    Some(guards.into_iter().rev().fold(fallback, |next, test| {
        let (yes, no) = if and {
            (next, stop.clone())
        } else {
            (stop.clone(), next)
        };
        b::case_when(vec![(test, yes)], no)
    }))
}

/// Decompose a positive failure conjunction in acquisition order. Each
/// proposed early exit is the exact complement of an acquired singleton
/// failure, not a catch predicate or the negation of an unissued receipt.
fn protected_failure_prefix(
    test: &Expr,
    domain: Option<&Expr>,
    ctx: &FormatCtx,
) -> Option<Vec<Expr>> {
    if let Some((BinOpKind::And, left, right)) = test.as_binop() {
        let (test, rest, selected) = lazy_operands(ShortCircuit::And, left, right, domain, ctx)?;
        let mut prefix = protected_failure_prefix(test, domain, ctx)?;
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/business_value.rs:358:9", None, None)
        };
    }
    if let Some((arms, tail)) = test.as_total_case_when() {
        let mut remaining = domain.cloned().unwrap_or_else(|| b::lit_bool(true));
        let mut prefix = Vec::new();
        for (test, stopped) in arms {
            if stopped.as_bool() != Some(false) {
                return None;
            }
            // These CASE tests come from business guards; physical SQL
            // predicates stay inside their relation or fail Boolean projection.
            normalizer_feedback::assert_invariant!(
                !test.may_observe_sql_unknown(),
                "failure prefix CASE tests are two-valued"
            );
            // The caller admitted this CASE as safe in the same first-match
            // domain; recursive AND decomposition makes the same guarantee.
            normalizer_feedback::assert_invariant!(
                receipts_available(test, Some(&remaining), ctx),
                "failure prefix tests must have acquired receipts"
            );
            remaining = b::first_match_domains(remaining, test).1;
            prefix.push(test.clone());
        }
        prefix.extend(protected_failure_prefix(tail, Some(&remaining), ctx)?);
        return Some(prefix);
    }
    let binding_id = math::domains::completion::throw_tag_binding(test)?;
    let normal = ctx.business_normal_completions.get(&binding_id)?;
    (({ normalizer_feedback::expect_condition(math::normalize(b::not(test.clone())) == *normal, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/business_value.rs:388:6"); true }) && receipts_available(test, domain, ctx))
        .then(|| vec![normal.clone()])
}

/// Flatten an already proved conjunction plan. Each early exit is the
/// complement of a guard in its original domain, so later reads stay lazy.
fn protected_conjunction_prefix(mut guard: &Expr) -> (Vec<(Expr, Expr)>, &Expr) {
    let stopped = b::lit_bool(false);
    let stop = |test: &Expr| (math::normalize(b::not(test.clone())), stopped.clone());
    let mut arms = Vec::new();
    while let Some(([(test, selected)], _)) = guard
        .as_total_case_when()
        .filter(|(_, fallback)| *fallback == &stopped)
    {
        arms.push(stop(test));
        guard = selected;
    }
    (arms, guard)
}

fn flatten_protected_conjunction(guard: &Expr, value: &Expr) -> Expr {
    let (mut arms, last) = protected_conjunction_prefix(guard);
    arms.push((last.clone(), value.clone()));
    b::case_when(arms, b::lit_bool(false))
}

/// A first-match list can expose a new two-way tail after the shared
/// normalizer flattens its guards. Compare that tail in its remaining domain.
fn canonical_acquired_failure_tail(
    value: &Expr,
    domain: Option<&Expr>,
    ctx: &FormatCtx,
) -> Option<Expr> {
    use math::domains::completion;
    let (arms, fallback) = value.as_total_case_when()?;
    let ((guard, selected), prefix) = arms.split_last()?;
    let (receipt, class) = completion::throw_tag(guard)?;
    let binding_id = completion::throw_tag_binding(guard)?;
    let normal = ctx.business_normal_completions.get(&binding_id)?;
    (math::normalize(b::not(guard.clone())) == *normal).then_some(())?;
    let remaining = prefix.iter().fold(
        domain.cloned().unwrap_or_else(|| b::lit_bool(true)),
        |remaining, (test, _)| super::observation_arm_domains(&remaining, test).1,
    );
    receipts_available(guard, Some(&remaining), ctx).then_some(())?;
    let mut alternate = prefix.to_vec();
    alternate.push((
        completion::closed_return(receipt.clone(), &[class]),
        fallback.clone(),
    ));
    let alternate = b::case_when(alternate, selected.clone());
    math::canonical_order_compare(&alternate, value, &ctx.bound_order())
        .is_lt()
        .then_some(alternate)
}

/// The shared math tree has no operation ledger: a Boolean expression can
/// have been flattened into AND/OR without knowledge of receipt existence.
/// Restore lazy evaluation wherever a named receipt depends on that guard.
/// A dominating operation guard can already establish receipt availability.
pub(crate) fn format_guarded_boolean(
    op: BinOpKind,
    left: &Expr,
    right: &Expr,
    ctx: &mut FormatCtx,
) -> Option<String> {
    if ctx.business_receipt_guards.is_empty() && ctx.business_normal_completions.is_empty() {
        return None;
    }
    let op = ShortCircuit::from_op(op)?;
    let domain = ctx.business_evaluation_guard.as_ref();
    // Issuance is not the same as successful completion. If both operands
    // are already available, no extra CASE is necessary.
    if receipts_available(left, domain, ctx) && receipts_available(right, domain, ctx) {
        return None;
    }
    let Some((guard, value, _)) = lazy_operands(op, left, right, domain, ctx) else {
        let operation = match op {
            ShortCircuit::And => BinOpKind::And,
            ShortCircuit::Or => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/business_value.rs:462:33", None, None),
        };
        let plan = plan_short_circuit(operation, left, right, domain, ctx)?;
        // The plan has already proved the availability of each successive
        // test. A first-match list keeps those same domains without repeating
        // the stopping value in a nested ELSE for each prerequisite.
        let (prefix, tail) = protected_conjunction_prefix(&plan);
        let flat = b::case_when(prefix, tail.clone());
        if ({
            if math::canonical_order_compare(&flat, &plan, &ctx.bound_order()).is_lt() {
                true
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB business_value:479:12:479:83:F",
                    None,
                    None,
                )
            }
        }) {
            let canonical = canonical_acquired_failure_tail(&flat, domain, ctx);
            return Some(super::format_expr_with_ctx(
                canonical.as_ref().unwrap_or(&flat),
                ctx,
            ));
        }
        {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN business_value:497:9:497:61:L",
                None,
                None,
            )
        };
    };
    let (yes, no) = match op {
        ShortCircuit::And => (value.clone(), b::lit_bool(false)),
        ShortCircuit::Or => (b::lit_bool(true), value.clone()),
    };
    // Expose the guard's own acquisition order before comparing complete
    // CASE shapes. Formatting the inner guard later would hide its arms.
    let planned_guard = guard.as_binop().and_then(|(operation, left, right)| {
        ShortCircuit::from_op(operation)?;
        if receipts_available(guard, domain, ctx) {
            return None;
        }
        plan_short_circuit(operation, left, right, domain, ctx)
    });
    let guard = planned_guard.as_ref().unwrap_or(guard);
    let lazy = b::case_when(vec![(guard.clone(), yes)], no);
    if matches!(op, ShortCircuit::And) {
        if let Some(guard_plan) = planned_guard.as_ref() {
            let flat = flatten_protected_conjunction(guard_plan, value);
            if {
                normalizer_feedback::expect_condition(math::canonical_order_compare(&flat, &lazy, &ctx.bound_order()).is_lt(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/business_value.rs:485:16");
                true
            } {
                let canonical = canonical_acquired_failure_tail(&flat, domain, ctx);
                return Some(super::format_expr_with_ctx(
                    canonical.as_ref().unwrap_or(&flat),
                    ctx,
                ));
            }
        }
        if !receipts_available(guard, domain, ctx) || guard.as_case_when().is_some() {
            if let Some(tests) =
                protected_failure_prefix(guard, domain, ctx).filter(|tests| tests.len() > 1)
            {
                // The legal nested form repeats an ELSE across protected
                // CASEs. The first-match list uses fewer arms, with exactly
                // the same next acquisition on each continuing path.
                let flat = b::case_when(
                    tests
                        .into_iter()
                        .map(|test| (test, b::lit_bool(false)))
                        .collect(),
                    value.clone(),
                );
                return Some(super::format_expr_with_ctx(&flat, ctx));
            }
        }
    }
    let ready = {
        // The guard proof above determines the lazy region. Let the same
        // CASE selector used by the kernel choose its representation, not a
        // second polarity rule tied to the rendered truth token.
        let completions = ctx
            .business_normal_completions
            .iter()
            .filter_map(|(&id, normal)| {
                if ctx.business_receipt_guards.contains_key(&id) {
                    return None;
                }
                let (math::UnaryOpKind::Not, failure) = normal.as_unary_op()? else {
                    normalizer_feedback::unreachable!(
                        "a normal-completion predicate cannot be a numeric negation"
                    );
                };
                let (_, class) = math::domains::completion::throw_tag(failure)?;
                Some((id, vec![class]))
            })
            .collect();
        let mut order = ctx.bound_order();
        order.completion_classes = Some(&completions);
        math::normalize_with(lazy.clone(), &order)
    };
    // A non-CASE rewrite would lose the acquisition guard. Render the
    // original CASE through the same arm-domain and layout rules.
    let protected = if ready.as_case_when().is_some() {
        &ready
    } else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/formatting/sql/business_value.rs:539:12", None, None)
    };
    let canonical = canonical_acquired_failure_tail(protected, domain, ctx);
    Some(super::format_expr_with_ctx(
        canonical.as_ref().unwrap_or(protected),
        ctx,
    ))
}

pub(crate) fn format_record(
    expression: &Expr,
    fields: &[(String, Expr)],
    ctx: &mut FormatCtx,
) -> String {
    with_value_plan(expression, ctx, |value, ctx| {
        let values = value
            .as_array_lit()
            .expect_invariant("declared record projection");
        if ctx.relation_scope.member_order.len() > 1 {
            let pairs = fields
                .iter()
                .zip(values)
                .map(|((name, _), value)| {
                    format!("{name}: {}", super::format_expr_with_ctx(value, ctx))
                })
                .collect::<Vec<_>>();
            return format!("{{{}}}", pairs.join(", "));
        }
        let lines: Vec<_> = fields
            .iter()
            .zip(values)
            .map(|((name, _), value)| {
                let value = super::format_expr_with_ctx(value, ctx);
                format!("  {name}: {}", value.replace('\n', "\n  "))
            })
            .collect();
        format!("{{\n{}\n}}", lines.join(",\n"))
    })
}
