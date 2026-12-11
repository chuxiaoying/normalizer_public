//! An induction variable with two literal endpoints has a closed integer trip count.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_ir::carrier::{
    integer_trip_count as literal_iterations, AcquiredLoopBound, AcquiredLoopLimit,
    NarrowIntegerStorage,
};
use simulator_parser::{
    JavaBinOp as B, JavaExpr as E, JavaMethod, JavaStatement as S, JavaType, JavaUnaryOp as U,
};

pub(crate) struct FixedFor<'a> {
    pub counter: &'a str,
    pub start: i128,
    pub step: i128,
    pub count: i128,
    pub assigns_outer: bool,
    pub last_active_bound: i128,
    end: i128,
    counter_width: Option<CounterWidth>,
}

pub(super) fn literal(expr: &E) -> Option<i128> {
    if let E::UnaryOp {
        op: U::Neg,
        operand,
    } = expr
    {
        literal(operand).map(|value| -value)
    } else {
        super::integer_token(expr).map(i128::from)
    }
}

pub(crate) fn assignment_init(init: &S) -> Option<(&str, &E, &E)> {
    let S::ExprStmt(E::Assign {
        target,
        value,
        is_compound: false,
    }) = init
    else {
        return None;
    };
    let E::Ident(name) = target.as_ref() else {
        return None;
    };
    Some((name, target, value))
}

// An abrupt completion leaves the loop before its next counter update.
// Every conditional arm must preserve the counter; other body shapes need
// their own proof rather than inheriting this one.
pub(super) fn closed_assignment_counter(body: &[S], counter: &str, mutable_counter: bool) -> bool {
    body.iter().all(|statement| match statement {
        S::Assign {
            target: E::Ident(name),
            value,
            ..
        } => {
            name != counter
                || ({
                    normalizer_feedback::expect_condition(
                        (mutable_counter),
                        true,
                        "unobserved condition R35",
                    );
                    literal(value).is_some()
                })
        }
        S::Return(_) | S::Throw(_) => true,
        S::Block(body) => closed_assignment_counter(body, counter, mutable_counter),
        S::If {
            then_block,
            else_block,
            ..
        } => {
            closed_assignment_counter(then_block, counter, mutable_counter)
                && else_block
                    .as_deref()
                    .is_none_or(|body| closed_assignment_counter(body, counter, mutable_counter))
        }
        _ => raise(
            Unexpected,
            "coverage blind spot: java-frontend/src/admission/fixed_for.rs:64:1",
            None,
            None,
        ),
    })
}

#[derive(Clone, Copy)]
enum CounterWidth {
    Narrow(NarrowIntegerStorage),
    Int,
    Long,
}

impl CounterWidth {
    fn bounds(self) -> (i128, i128) {
        let (min, max) = match self {
            Self::Narrow(storage) => storage.bounds(),
            Self::Int => (i64::from(i32::MIN), i64::from(i32::MAX)),
            Self::Long => (i64::MIN, i64::MAX),
        };
        (i128::from(min), i128::from(max))
    }

    fn contains(self, value: i128) -> bool {
        let (min, max) = self.bounds();
        (min..=max).contains(&value)
    }

    fn covers(self, other: CounterWidth) -> bool {
        let (min, max) = other.bounds();
        ({
            normalizer_feedback::expect_condition(self.contains(min), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:96:9");
            true
        }) && self.contains(max)
    }
}

fn counter_type(ty: &JavaType, initial: &E) -> Option<CounterWidth> {
    if let JavaType::Primitive(name) = ty {
        return match name.as_str() {
            "int" => Some(CounterWidth::Int),
            "long" => Some(CounterWidth::Long),
            _ => None,
        };
    }
    if !ty.is_inferred_local() {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:108:32", None, None)
    }
    // The typed pass independently checks the initializer and declares
    // the lexical variable. Only integer-literal widths prove this header.
    fn native_literal_width(value: &E) -> Option<CounterWidth> {
        use simulator_parser::JavaLit;
        match value {
            E::Lit(JavaLit::Int(_)) => Some(CounterWidth::Int),
            E::Lit(JavaLit::Long(_)) => Some(CounterWidth::Long),
            E::UnaryOp {
                op: U::Neg,
                operand,
            } => native_literal_width(operand),
            _ => None,
        }
    }
    native_literal_width(initial)
}

fn declared_counter_width(ty: &JavaType) -> Option<CounterWidth> {
    use super::IntegralSource;
    Some(match super::integral_source(ty)? {
        IntegralSource::Byte => CounterWidth::Narrow(NarrowIntegerStorage::SignedByte),
        IntegralSource::Short => CounterWidth::Narrow(NarrowIntegerStorage::SignedShort),
        IntegralSource::Char => CounterWidth::Narrow(NarrowIntegerStorage::UnsignedChar),
        IntegralSource::Int => CounterWidth::Int,
        IntegralSource::Long => CounterWidth::Long,
    })
}

fn fixed_counter_type(ty: &JavaType, initial: &E) -> Option<CounterWidth> {
    declared_counter_width(ty).or_else(|| counter_type(ty, initial))
}

fn declares_counter(statement: &S) -> Option<(&str, &JavaType, &E)> {
    let S::VarDecl {
        java_type,
        name,
        initializer: Some(value),
        ..
    } = statement
    else {
        return None;
    };
    Some((name, java_type, value))
}

fn is_counter(expr: &E, name: &str) -> bool {
    matches!(expr, E::Ident(key) if key == name)
}

/// Read the constant signed stride from the native update. This only
/// certifies a header bound; the update still executes in the IR engine.
fn assignment_stride(value: &E, is_subject: &impl Fn(&E) -> bool) -> Option<i128> {
    let E::BinOp { op, left, right } = value else {
        return None;
    };
    if is_subject(left) {
        match op {
            B::Add => literal(right),
            B::Sub => Some(-literal(right)?),
            _ => None,
        }
    } else if *op == B::Add
        && ({
            normalizer_feedback::expect_condition(is_subject(right), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:172:32");
            true
        })
    {
        literal(left)
    } else {
        None
    }
}

pub(crate) fn counter_assignment_stride(value: &E, counter: &str) -> Option<i128> {
    assignment_stride(value, &|expr| is_counter(expr, counter))
}

fn checked_stride(stride: i128) -> Option<i128> {
    (stride != 0 && i64::try_from(stride).is_ok()).then_some(stride)
}

fn update_stride(update: &E, is_subject: impl Fn(&E) -> bool) -> Option<i128> {
    let stride = match update {
        E::UnaryOp { op, operand } if is_subject(operand) => match op {
            U::PostInc | U::PreInc => 1,
            U::PostDec | U::PreDec => -1,
            _ => raise(
                Unexpected,
                "coverage blind spot: java-frontend/src/admission/fixed_for.rs:146:1",
                None,
                None,
            ),
        },
        E::Assign { target, value, .. } if is_subject(target) => {
            assignment_stride(value, &is_subject)?
        }
        _ => return None,
    };
    checked_stride(stride)
}

// Return the bound, signed constant stride and whether the bound is included.
fn induction<'a>(
    name: &str,
    cond: Option<&'a E>,
    update: Option<&E>,
) -> Option<(&'a E, i128, bool)> {
    let step = update_stride(update?, |operand| is_counter(operand, name))?;
    let (bound, op) = counter_comparison(name, cond?)?;
    Some((bound, step, comparison_includes_bound(op, step)?))
}

fn counter_comparison<'a>(name: &str, cond: &'a E) -> Option<(&'a E, B)> {
    subject_comparison(cond, |expr| is_counter(expr, name))
}

fn subject_comparison(cond: &E, is_subject: impl Fn(&E) -> bool) -> Option<(&E, B)> {
    let E::BinOp { op, left, right } = cond else {
        return None;
    };
    if is_subject(left) {
        Some((right, *op))
    } else if is_subject(right) {
        Some((
            left,
            match op {
                B::Lt => B::Gt,
                B::Le => B::Ge,
                B::Gt => B::Lt,
                B::Ge => B::Le,
                B::Eq => B::Eq,
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:232:22", None, None),
            },
        ))
    } else {
        None
    }
}

fn comparison_includes_bound(op: B, step: i128) -> Option<bool> {
    match (op, step.signum()) {
        (B::Lt, 1) | (B::Gt, -1) => Some(false),
        (B::Le, 1) | (B::Ge, -1) => Some(true),
        _ => None,
    }
}

fn updated_subject(update: &E) -> Option<&E> {
    match update {
        E::UnaryOp { operand, .. } => Some(operand),
        E::Assign { target, .. } => Some(target),
        _ => raise(
            Unexpected,
            "coverage blind spot: java-frontend/src/admission/fixed_for.rs:201:1",
            None,
            None,
        ),
    }
}

pub(crate) fn single_update(update: &[E]) -> Option<&E> {
    let [update] = update else {
        return None;
    };
    Some(update)
}

fn independent_update_target(expression: &E) -> Option<&str> {
    fn pure_integer_value(expression: &E) -> bool {
        literal(expression).is_some()
            || match expression {
                E::Ident(_) => true,
                E::BinOp {
                    op: B::Add | B::Sub | B::Mul,
                    left,
                    right,
                } => pure_integer_value(left) && pure_integer_value(right),
                _ => false,
            }
    }
    if let Some((name, _)) = super::source_local_update(expression) {
        return Some(name);
    }
    let E::Assign { target, value, .. } = expression else {
        return None;
    };
    let E::Ident(name) = target.as_ref() else {
        return None;
    };
    pure_integer_value(value).then_some(name)
}

impl<'a> FixedFor<'a> {
    pub fn from_updates(init: Option<&'a S>, cond: Option<&E>, updates: &[E]) -> Option<Self> {
        if updates.len() <= 1 {
            return Self::from_header(init, cond, single_update(updates));
        }
        let targets = updates
            .iter()
            .map(independent_update_target)
            .collect::<Option<Vec<_>>>()?;
        updates.iter().find_map(|update| {
            let bound = Self::from_header(init, cond, Some(update))?;
            (targets
                .iter()
                .filter(|&&name| name == bound.counter)
                .count()
                == 1)
                .then_some(bound)
        })
    }

    pub fn from_header(init: Option<&'a S>, cond: Option<&E>, update: Option<&E>) -> Option<Self> {
        let init = init?;
        let (name, value, counter_width) = if let Some((name, ty, value)) = declares_counter(init) {
            (name, value, Some(fixed_counter_type(ty, value)?))
        } else if let S::Block(declarations) = init {
            let counter = updated_subject(update?)?;
            let E::Ident(induction_name) = counter else {
                return None;
            };
            let mut induction = None;
            for declaration in declarations {
                let (name, ty, value) = declares_counter(declaration)?;
                let width = fixed_counter_type(ty, value)?;
                if name == induction_name {
                    if induction.replace((name, value, width)).is_some() {
                        return None;
                    }
                } else if !closed_integer_value(value) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:274:56", None, None)
                }
            }
            let (name, value, width) = induction?;
            (name, value, Some(width))
        } else {
            let (name, _, value) = assignment_init(init)?;
            (name, value, None)
        };
        let (bound, step, inclusive) = induction(name, cond, update)?;
        let start = literal(value)?;
        let end = literal(bound)?;
        let count = literal_iterations(start, end, step, inclusive);
        if let Some(width @ CounterWidth::Narrow(_)) = counter_width {
            // Every header increment stays in range when both ends of the
            // monotone sequence fit, including the first failing test.
            if ({
                if !width.contains(start) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN fixed_for:327:16:327:38:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            }) || !width.contains(start + count * step)
            {
                return None;
            }
        }
        Some(Self {
            counter: name,
            start,
            step,
            count,
            assigns_outer: counter_width.is_none(),
            last_active_bound: end - step.signum() * i128::from(!inclusive),
            end,
            counter_width,
        })
    }

    pub fn fits_native_decimal(&self, precision: u32) -> bool {
        let limit = 1i128 << precision;
        [
            self.start,
            self.end,
            self.step,
            self.start + self.count * self.step,
        ]
        .into_iter()
        .all(|value| (-limit..=limit).contains(&value))
    }

    pub fn completes_update_without_wrap(&self, farthest: i128) -> bool {
        self.counter_width
            .is_none_or(|width| width.contains(farthest + self.step))
    }
}

// A regular source call can observe or complete abruptly, but cannot
// assign a caller's primitive local. Its receiver and argument evaluation
// must also leave that local untouched. This is not a purity claim.
fn stride_body_value(value: &E) -> bool {
    match value {
        E::MethodCall { target, args, .. } => {
            normalizer_feedback::expect_condition(
                (target
                    .as_deref()
                    .is_none_or(|receiver| matches!(receiver, E::Ident(_)))),
                true,
                "unobserved condition R39",
            );
            args.iter().all(stride_body_value)
        }
        E::ArrayAccess { target, index } => {
            matches!(target.as_ref(), E::Ident(_)) && closed_integer_value(index)
        }
        E::BinOp {
            op: B::Add | B::Sub | B::Mul,
            left,
            right,
        } => {
            normalizer_feedback::expect_condition(
                (stride_body_value(left)),
                true,
                "unobserved condition R41",
            );
            stride_body_value(right)
        }
        other => closed_integer_value(other),
    }
}

/// A native while/do header and its executed literal declaration prove a
/// finite count when later initializers leave the counter untouched and
/// the body ends with the same closed update on every continuing path.
pub(crate) fn fixed_while_count(
    preceding: &[S],
    cond: &E,
    body: &[S],
    post: bool,
    guard_call: Option<(&str, &JavaMethod)>,
) -> Option<usize> {
    let (update, prefix) = body.split_last()?;
    let target = match update {
        S::Assign { target, .. } => target,
        S::ExprStmt(
            E::Assign { target, .. }
            | E::UnaryOp {
                operand: target, ..
            },
        ) => target,
        _ => return None,
    };
    let E::Ident(counter) = target else {
        return None;
    };
    let mut preceding = preceding.iter().rev();
    let initial = loop {
        let (name, ty, value) = declares_counter(preceding.next()?)?;
        if name == counter {
            counter_type(ty, value)?;
            break literal(value)?;
        }
        if !closed_integer_value(value) {
            return None;
        }
    };
    if !prefix.iter().all(|statement| {
        matches!(statement,
            S::Assign { target: E::Ident(name), value, .. }
                if ({ normalizer_feedback::expect_condition(name != counter, true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:370:20"); true }) && stride_body_value(value)
        )
    }) {
        return None;
    }
    let subject = |expression: &E| is_counter(expression, counter);
    let step = match update {
        S::Assign { target, value, .. } if ({ normalizer_feedback::expect_condition(subject(target), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:389:44"); true }) => {
            checked_stride(assignment_stride(value, &subject)?)?
        }
        S::ExprStmt(update) => update_stride(update, subject)?,
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:393:14", None, None),
    };
    let (end, op) = if let Some((argument, method)) = guard_call {
        if ({
            normalizer_feedback::expect_condition(argument != counter, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:396:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(!method.is_static(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:396:35");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:396:55", None, None)
        }
        let [(ty, formal)] = method.params() else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:399:51", None, None)
        };
        if !super::integral(ty) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:402:33", None, None)
        }
        let [S::Return(Some(comparison))] = method.body()? else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:405:65", None, None)
        };
        counter_comparison(formal, comparison)?
    } else {
        counter_comparison(counter, cond)?
    };
    let inclusive = comparison_includes_bound(op, step)?;
    // A post-test loop takes its first real body/update before it looks
    // at the condition. The remaining proof starts at that updated value.
    let start = initial + if post { step } else { 0 };
    usize::try_from(literal_iterations(start, literal(end)?, step, inclusive)).ok()
}

/// A short-circuit pre-test cannot enter unless its counter comparison
/// succeeds. A method call can fail or have effects, but this receiver and
/// argument subset cannot update the caller's primitive counter.
pub(crate) fn fixed_polling_count(preceding: &[S], cond: &E, body: &[S]) -> Option<usize> {
    fn probe(expression: &E) -> bool {
        match expression {
            E::UnaryOp {
                op: U::Not,
                operand,
            } => probe(operand),
            E::MethodCall { target, args, .. } => {
                target.as_deref().is_none_or(|receiver| match receiver {
                    E::Ident(_) => true,
                    E::FieldAccess { target, .. } => matches!(target.as_ref(), E::Ident(_)),
                    _ => false,
                }) && args
                    .iter()
                    .all(|arg| matches!(arg, E::Ident(_) | E::Lit(_)))
            }
            _ => false,
        }
    }

    let E::BinOp {
        op: B::And,
        left,
        right,
    } = cond
    else {
        return None;
    };
    [(left, right), (right, left)]
        .into_iter()
        .find_map(|(bound, companion)| {
            if !probe(companion) {
                return None;
            }
            // Do not feed other operator families into the fixed comparison
            // helper; the bound must be a literal comparison in either orientation.
            let E::BinOp {
                op: B::Lt | B::Le | B::Gt | B::Ge,
                ..
            } = bound.as_ref()
            else {
                return None;
            };
            fixed_while_count(preceding, bound, body, false, None)
        })
}

/// A field read from the same local receiver and one exact update per trip
/// prove a count from the value in the heap when the loop begins.
pub(super) fn acquired_field_while<'a>(
    cond: &E,
    body: &[S],
    field_type: impl Fn(&str, &str) -> Option<&'a JavaType>,
    is_local: impl Fn(&str) -> bool,
) -> Option<AcquiredLoopBound> {
    let E::BinOp { left, right, .. } = cond else {
        return None;
    };
    fn field(expr: &E) -> Option<(&str, &str)> {
        let E::FieldAccess { target, field } = expr else {
            return None;
        };
        let E::Ident(receiver) = target.as_ref() else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:430:55", None, None)
        };
        Some((receiver, field))
    }
    let (receiver, member) = field(left.as_ref()).or_else(|| field(right.as_ref()))?;
    let is_counter_field = |operand: &E| field(operand) == Some((receiver, member));
    let (end, operator) = subject_comparison(cond, is_counter_field)?;
    let end = i64::try_from(literal(end)?).ok()?;
    let width = declared_counter_width(field_type(receiver, member)?)?;
    let mut step = None;
    for statement in body {
        let S::Assign { target, value, .. } = statement else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:440:62", None, None)
        };
        if is_counter_field(target) {
            if step
                .replace(checked_stride(assignment_stride(
                    value,
                    &is_counter_field,
                )?)?)
                .is_some()
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:442:102", None, None)
            }
        } else if ({
            normalizer_feedback::expect_condition(!matches!(target, E::Ident(name) if ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(name != receiver, true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:423:96"); true }), true, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:423:96"); true }), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:423:96"); true }) && ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(is_local(name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:423:116"); true }), true, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:423:282"); true }), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:423:448"); true })), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:445:19");
            false
        }) || ({
            normalizer_feedback::expect_condition(!read_only_field_loop_operand(value), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:446:16");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:447:9", None, None)
        }
    }
    let step = step?;
    let inclusive = comparison_includes_bound(operator, step)?;
    let (min, max) = width.bounds();
    Some(AcquiredLoopBound {
        counter: receiver.into(),
        step: i64::try_from(step).ok()?,
        limit: AcquiredLoopLimit::FixedFieldEnd {
            field: member.into(),
            end,
            inclusive,
            limits: (i64::try_from(min).ok()?, i64::try_from(max).ok()?),
        },
    })
}

/// A bounded scalar induction candidate. Validation checks the shape of both
/// source arms; only the IR engine determines whether and when a break runs.
pub(crate) struct BoundedControlFor<'a> {
    pub initial_declaration: &'a S,
    pub counter: &'a str,
    pub candidate_limit: usize,
    pub max_updates: usize,
    pub step: i128,
    pub inactive_tail: Option<(&'a str, &'a E)>,
    pub moving_bound: Option<(&'a str, i128)>,
    host: CounterWidth,
}

const PREFIX_LIMIT: usize = 256;

fn is_induction_guard(expr: &E) -> bool {
    use simulator_parser::JavaLit;
    match expr {
        E::Ident(_) | E::Lit(JavaLit::Bool(_)) => true,
        E::UnaryOp {
            op: U::Not,
            operand,
        } => is_induction_guard(operand),
        E::BinOp {
            op: B::And | B::Or,
            left,
            right,
        } => ({ normalizer_feedback::expect_condition(is_induction_guard(left), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:493:14"); true }) && is_induction_guard(right),
        E::BinOp {
            op: B::Eq | B::Ne | B::Lt | B::Le | B::Gt | B::Ge,
            left,
            right,
        } => ({ normalizer_feedback::expect_condition(closed_integer_value(left), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:498:14"); true }) && closed_integer_value(right),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:499:14", None, None),
    }
}

fn closed_integer_value(expr: &E) -> bool {
    literal(expr).is_some()
        || match expr {
            E::Ident(_) => true,
            E::BinOp {
                op: B::Add | B::Sub | B::Mul,
                left,
                right,
            } => {
                ({
                    normalizer_feedback::expect_condition(closed_integer_value(left), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:511:18");
                    true
                }) && closed_integer_value(right)
            }
            _ => false,
        }
}

// A call has its own frame. Only evaluating its primary or arguments
// could write the calling loop's local counter.
fn induction_value(expr: &E) -> bool {
    match expr {
        E::MethodCall { target, args, .. } => {
            ({
                normalizer_feedback::expect_condition(target.as_deref().is_none_or(|primary| matches!(primary, E::Ident(_))), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:521:13");
                true
            }) && args.iter().all(induction_value)
        }
        E::BinOp {
            op: B::Add | B::Sub | B::Mul,
            left,
            right,
        } => induction_value(left) && induction_value(right),
        _ => closed_integer_value(expr),
    }
}

/// Check the full source shape without evaluating a branch, transfer or write.
fn closed_loop_control(
    body: &[S],
    counter: &str,
    bound: Option<&str>,
    value_is_safe: fn(&E) -> bool,
) -> Option<bool> {
    let mut has_transfer = false;
    for statement in body {
        has_transfer |= match statement {
            S::ScopedLoopBreak | S::ScopedLoopContinue => true,
            S::Block(body) => closed_loop_control(body, counter, bound, value_is_safe)?,
            S::If {
                cond,
                then_block,
                else_block,
            } => {
                if !is_induction_guard(cond) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:545:46", None, None)
                }
                let yes = closed_loop_control(then_block, counter, bound, value_is_safe)?;
                let no = closed_loop_control(
                    else_block.as_deref().unwrap_or_default(),
                    counter,
                    bound,
                    value_is_safe,
                )?;
                yes || no
            }
            S::Assign {
                target: E::Ident(name),
                value,
                ..
            } if name != counter && bound != Some(name.as_str()) && value_is_safe(value) => false,
            _ => return None,
        };
    }
    Some(has_transfer)
}

/// A native ordered induction with an initializer evaluated in its loop frame.
pub(super) struct AcquiredStartFor<'a> {
    pub counter: &'a str,
    end: i64,
    step: i64,
    inclusive: bool,
}

impl<'a> AcquiredStartFor<'a> {
    pub fn from_source(
        init: Option<&'a S>,
        cond: Option<&E>,
        update: Option<&E>,
        body: &[S],
    ) -> Option<Self> {
        let (counter, _, initial) = declares_counter(init?)?;
        if literal(initial).is_some()
            || ({
                normalizer_feedback::expect_condition(closed_loop_control(body, counter, None, closed_integer_value)?, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:583:42");
                false
            })
        {
            return None;
        }
        let (end, step, inclusive) = induction(counter, cond, update)?;
        Some(Self {
            counter,
            end: literal(end)?.try_into().ok()?,
            step: step.try_into().ok()?,
            inclusive,
        })
    }

    pub fn bound(&self, ty: &JavaType, declaration: &S) -> Option<AcquiredLoopBound> {
        let (_, _, initial) = declares_counter(declaration)?;
        let (min, max) = fixed_counter_type(ty, initial)?.bounds();
        Some(AcquiredLoopBound {
            counter: self.counter.into(),
            step: self.step,
            limit: AcquiredLoopLimit::FixedEnd {
                end: self.end,
                inclusive: self.inclusive,
                limits: (min.try_into().ok()?, max.try_into().ok()?),
            },
        })
    }
}

/// Ordered induction against an acquired local. The typed pass protects
/// both slots while checking the body, including any nested loops.
pub(super) struct AcquiredEndFor<'a> {
    pub counter: &'a str,
    pub end: &'a str,
    start: i64,
    step: i64,
    inclusive: bool,
    width: CounterWidth,
}

impl<'a> AcquiredEndFor<'a> {
    pub fn from_for(statement: &'a S) -> Option<Self> {
        let S::For {
            init,
            cond,
            update,
            body,
            ..
        } = statement
        else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:623:66", None, None)
        };
        let (counter, ty, initial) = declares_counter(init.as_deref()?)?;
        let (E::Ident(end), step, inclusive) =
            induction(counter, cond.as_ref(), single_update(update))?
        else {
            return None;
        };
        let start = i64::try_from(literal(initial)?).ok()?;
        let width = fixed_counter_type(ty, initial)?;
        if counter == end
            || !width.contains(start.into())
            || RectangularCounter::from_for(statement).is_some()
            || RepeatedLocalWrite::from_for(statement).is_some()
            || BoundedControlFor::from_header(
                init.as_deref(),
                cond.as_ref(),
                single_update(update),
                body,
            )
            .is_some()
            || IntegerSumFor::from_source(
                init.as_deref(),
                cond.as_ref(),
                single_update(update),
                body,
            )
            .is_some()
        {
            return None;
        }
        Some(Self {
            counter,
            end,
            start,
            step: step.try_into().ok()?,
            inclusive,
            width,
        })
    }

    pub fn bound(&self, end_type: &JavaType) -> Option<AcquiredLoopBound> {
        declared_counter_width(end_type)?;
        let (min, max) = self.width.bounds();
        Some(AcquiredLoopBound {
            counter: self.counter.into(),
            step: self.step,
            limit: AcquiredLoopLimit::LocalEnd {
                start: self.start,
                end: self.end.into(),
                inclusive: self.inclusive,
                limits: (min.try_into().ok()?, max.try_into().ok()?),
            },
        })
    }
}

/// A native interval sum has a private counter and one additive local
/// write. There are no calls, abrupt completions or changing endpoints.
pub(super) struct IntegerSumFor<'a> {
    pub counter: &'a str,
    pub upper: &'a str,
    pub accumulator: &'a str,
}

impl<'a> IntegerSumFor<'a> {
    pub fn from_source(
        init: Option<&'a S>,
        cond: Option<&'a E>,
        update: Option<&E>,
        body: &'a [S],
    ) -> Option<Self> {
        let (counter, ty, initial) = declares_counter(init?)?;
        if !super::java_int(ty) || i32::try_from(literal(initial)?).is_err() {
            return None;
        }
        let (E::Ident(upper), 1, false) = induction(counter, cond, update)? else {
            return None;
        };
        let [S::Assign {
            target: E::Ident(accumulator),
            value,
            ..
        }] = body
        else {
            return None;
        };
        let E::BinOp {
            op: B::Add,
            left,
            right,
        } = value
        else {
            return None;
        };
        if !is_counter(left, accumulator) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:684:29", None, None);
        }
        let adds_counter = is_counter(right, counter);
        if !adds_counter {
            if is_counter(right, accumulator) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:685:17", None, None);
            }
        }
        (adds_counter && ({ normalizer_feedback::expect_condition(counter != upper, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:686:26"); true }) && ({ normalizer_feedback::expect_condition(accumulator != upper, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:686:46"); true }) && accumulator != counter)
            .then_some(Self { counter, upper, accumulator })
    }

    pub fn bound(&self) -> AcquiredLoopBound {
        AcquiredLoopBound {
            counter: self.counter.into(),
            step: 1,
            limit: AcquiredLoopLimit::IntegerSum {
                upper: self.upper.into(),
                accumulator: self.accumulator.into(),
            },
        }
    }
}

fn total_local_value(expr: &E, readable: &impl Fn(&str) -> bool) -> bool {
    match expr {
        E::Ident(name) => readable(name),
        E::Lit(simulator_parser::JavaLit::Int(_) | simulator_parser::JavaLit::Long(_)
            | simulator_parser::JavaLit::Char(_) | simulator_parser::JavaLit::Bool(_)) => true,
        E::UnaryOp { op: U::Neg | U::Not, operand } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:707:56", None, None),
        E::BinOp {
            op: B::Add | B::Sub | B::Mul | B::Lt | B::Le | B::Gt | B::Ge | B::Eq | B::Ne
                | B::And | B::Or,
            left, right,
        } => ({ normalizer_feedback::expect_condition(total_local_value(left, readable), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:712:14"); true }) && total_local_value(right, readable),
        E::Ternary { cond, then_expr, else_expr } => [cond, then_expr, else_expr]
            .into_iter().all(|part| total_local_value(part, readable)),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:715:14", None, None),
    }
}

pub(super) fn last_while_iteration(
    cond: &E,
    body: &[S],
    is_int: impl Fn(&str) -> bool,
    is_total_local: impl Fn(&str) -> bool,
) -> Option<AcquiredLoopBound> {
    let (
        S::Assign {
            target: E::Ident(counter),
            value,
            ..
        },
        prefix,
    ) = body.split_last()?
    else {
        return None;
    };
    let (E::Ident(upper), B::Lt) = counter_comparison(counter, cond)? else {
        return None;
    };
    if ({
        normalizer_feedback::expect_condition(counter == upper, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:731:8");
        false
    }) || ({
        normalizer_feedback::expect_condition(counter_assignment_stride(value, counter) != Some(1), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:731:28");
        false
    }) || ({
        normalizer_feedback::expect_condition(!is_int(counter), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:732:12");
        false
    }) || ({
        normalizer_feedback::expect_condition(!is_int(upper), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:732:32");
        false
    }) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:733:5", None, None)
    }
    let writes = prefix.iter().map(|statement| {
        let S::Assign { target: E::Ident(name), value, .. } = statement else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:737:78", None, None) };
        (({ normalizer_feedback::expect_condition(name != counter, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:740:10"); true }) && ({ normalizer_feedback::expect_condition(name != upper, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:740:29"); true }) && is_total_local(name))
            .then_some((name.as_str(), value))
    }).collect::<Option<Vec<_>>>()?;
    let mut assigned_here = std::collections::BTreeSet::new();
    for (name, value) in &writes {
        // A previous value of a written slot must never escape the previous
        // iteration into the one we keep.
        let readable = |read: &str| {
            ({
                normalizer_feedback::expect_condition(is_total_local(read), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:747:37");
                true
            }) && (({
                normalizer_feedback::expect_condition(assigned_here.contains(read), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:748:13");
                false
            }) || writes.iter().all(|(written, _)| *written != read))
        };
        if !total_local_value(value, &readable) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:750:49", None, None)
        }
        assigned_here.insert(*name);
    }
    Some(AcquiredLoopBound {
        counter: counter.clone(),
        step: 1,
        limit: AcquiredLoopLimit::LastIteration {
            upper: upper.clone(),
        },
    })
}

// Every leading test here reads only the private counter and a constant.
// Once a monotone test always continues, no remaining body action can run.
fn inactive_tail<'a>(
    body: &'a [S],
    counter: &str,
    start: i128,
    step: i128,
) -> Option<(i128, &'a E)> {
    for statement in body {
        let S::If {
            cond,
            then_block,
            else_block: None,
        } = statement
        else {
            return None;
        };
        if !matches!(then_block.as_slice(), [S::ScopedLoopContinue]) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:767:70", None, None)
        }
        let (edge, op) = counter_comparison(counter, cond)?;
        let edge = literal(edge)?;
        match (step, op) {
            (1, B::Ge) | (-1, B::Le) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:773:41", None, None),
            (1, B::Gt) | (-1, B::Lt) => return Some((literal_iterations(start, edge, step, true), cond)),
            _ => {}
        }
    }
    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:778:5", None, None)
}

impl<'a> BoundedControlFor<'a> {
    pub fn from_header(
        init: Option<&'a S>,
        cond: Option<&'a E>,
        update: Option<&'a E>,
        body: &'a [S],
    ) -> Option<Self> {
        let initial_declaration = init?;
        let (counter, ty, initial) = declares_counter(initial_declaration)?;
        let host = counter_type(ty, initial)?;
        let fits = |value| host.contains(value);
        let start = literal(initial)?;
        if !fits(start) {
            return None;
        }
        let step = update_stride(update?, |operand| is_counter(operand, counter))?;
        let (bound, literal_end, inclusive, comparison_limit) = if let Some(cond) = cond {
            let (end, op) = counter_comparison(counter, cond)?;
            if matches!(op, B::Lt | B::Gt) && is_counter(end, counter) {
                (None, None, false, Some(0))
            } else if op == B::Eq
                && ({
                    normalizer_feedback::expect_condition(literal(end).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:801:38");
                    true
                })
            {
                // The first update changes an equal integer. The engine
                // still evaluates both the entry test and the next comparison.
                (None, None, false, Some(1))
            } else {
                let inclusive = comparison_includes_bound(op, step)?;
                let (bound, literal_end) = match end {
                    E::Ident(name)
                        if ({
                            normalizer_feedback::expect_condition(name != counter, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:808:39");
                            true
                        }) =>
                    {
                        (Some(name.as_str()), None)
                    }
                    value => (None, Some(literal(value)?)),
                };
                (bound, literal_end, inclusive, None)
            }
        } else {
            (None, None, false, None)
        };
        // An exclusive comparison with opposing unit steps closes its gap
        // by two on every trip. The bound write must occur on every trip.
        let moving_bound = bound.filter(|name| {
            !inclusive
                && step.abs() == 1
                && matches!(body, [S::Assign { target: E::Ident(target), value, .. }]
                    if target == name && counter_assignment_stride(value, name) == Some(-step))
        });
        if moving_bound.is_none() {
            let has_transfer = closed_loop_control(body, counter, bound, induction_value)?;
            if comparison_limit.is_none() && !has_transfer {
                return None;
            }
        }
        fn mentions_break(body: &[S]) -> bool {
            body.iter().any(|statement| match statement {
                S::ScopedLoopBreak => true,
                S::Block(body) => mentions_break(body),
                S::If {
                    then_block,
                    else_block,
                    ..
                } => {
                    mentions_break(then_block)
                        || mentions_break(else_block.as_deref().unwrap_or_default())
                }
                _ => false,
            })
        }
        let has_break = mentions_break(body);
        let tail = if !has_break
            && ({
                normalizer_feedback::expect_condition(!inclusive, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:845:37");
                true
            }) {
            bound.and_then(|name| {
                let (iterations, guard) = inactive_tail(body, counter, start, step)?;
                host.contains(start + iterations * step)
                    .then_some((iterations, name, guard))
            })
        } else {
            None
        };
        // A non-unit prefix can still stop at an independent, leading
        // counter comparison. Otherwise the acquired endpoint must establish
        // the bound and exclude native wrap before execution.
        let leading_constant_stop = matches!(
            body.first(),
            Some(S::If { cond, then_block, .. })
                if matches!(then_block.as_slice(), [S::ScopedLoopBreak])
                    && counter_comparison(counter, cond).is_some_and(|(end, _)| literal(end).is_some())
        );
        let prefix_has_break =
            has_break && (bound.is_none() || step.abs() == 1 || leading_constant_stop);
        if comparison_limit.is_none()
            && literal_end.is_none()
            && !prefix_has_break
            && tail.is_none()
            && moving_bound.is_none()
        {
            return None;
        }
        let (host_min, host_max) = host.bounds();
        let host_end = if step.is_positive() {
            host_max
        } else {
            host_min
        };
        let host_limit = literal_iterations(start, host_end, step, true);
        let candidate_count = if let Some(limit) = comparison_limit {
            limit
        } else if let Some((iterations, _, _)) = tail {
            iterations
        } else if moving_bound.is_some() {
            host_limit / 2
        } else {
            literal_end.map_or(PREFIX_LIMIT as i128, |end| {
                literal_iterations(start, end, step, inclusive)
            })
        };
        let candidate_limit = usize::try_from(candidate_count.min(host_limit)).ok()?;
        let max_updates = usize::try_from(host_limit - 1).unwrap_or(usize::MAX);
        Some(Self {
            initial_declaration,
            counter,
            candidate_limit,
            max_updates,
            step,
            inactive_tail: tail.map(|(_, bound, guard)| (bound, guard)),
            moving_bound: moving_bound.map(|name| (name, start)),
            host,
        })
    }

    pub fn covers_bound_width(&self, ty: &JavaType) -> bool {
        declared_counter_width(ty).is_some_and(|width| self.host.covers(width))
    }

    pub fn moving_bound_fits(&self, ty: &JavaType, start: i128) -> bool {
        // An active exclusive test keeps both unit steps between the
        // current endpoints. Each endpoint must fit in both native widths.
        declared_counter_width(ty).is_some_and(|width| ({ normalizer_feedback::expect_condition(self.host.covers(width), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:904:56"); true }) && width.contains(start))
    }
}

// Structural admission already classified these statements, including
// transfers consumed by the induction. Discover calls in the ordinary
// expressions without treating a loop-local break as an orphan transfer.
pub(super) fn visit_induction_operands<E1>(
    body: &[S],
    visit: &mut impl FnMut(&E) -> Result<(), E1>,
) -> Result<(), E1> {
    for statement in body {
        match statement {
            S::Block(body) => visit_induction_operands(body, visit)?,
            S::If {
                cond,
                then_block,
                else_block,
            } => {
                visit(cond)?;
                visit_induction_operands(then_block, visit)?;
                visit_induction_operands(else_block.as_deref().unwrap_or_default(), visit)?;
            }
            S::Assign { value, .. } => visit(value)?,
            _ => {}
        }
    }
    Ok(())
}

/// Induction on a stable field. The header may step its tested field
/// directly, or the body may step it while the header moves a cursor.
pub(crate) struct FixedFieldFor<'a> {
    pub initial_target: &'a E,
    pub initial_value: &'a E,
    pub receivers: [&'a E; 3],
    pub field: &'a str,
    pub step: i128,
    pub count: Option<i128>,
    progress: Option<(&'a E, i128, i128, &'a E)>,
}

fn field_loop_root(expr: &E) -> Option<&str> {
    match expr {
        E::Ident(name) => Some(name),
        E::FieldAccess { target, .. } => field_loop_root(target),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:945:14", None, None),
    }
}

fn read_only_field_loop_operand(expr: &E) -> bool {
    match expr {
        E::Ident(_) => true,
        E::FieldAccess { target, .. } => field_loop_root(target).is_some(),
        E::BinOp {
            op: B::Add | B::Sub | B::Mul | B::Div | B::Mod,
            left,
            right,
        } => {
            ({
                normalizer_feedback::expect_condition(read_only_field_loop_operand(left), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:954:13");
                true
            }) && read_only_field_loop_operand(right)
        }
        _ => literal(expr).is_some(),
    }
}

fn same_field_loop_path(left: &E, right: &E) -> bool {
    match (left, right) {
        (E::Ident(left), E::Ident(right)) => left == right,
        (
            E::FieldAccess { target: left, field: left_field },
            E::FieldAccess { target: right, field: right_field },
        ) => ({ normalizer_feedback::expect_condition(left_field == right_field, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:966:14"); true }) && same_field_loop_path(left, right),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:967:14", None, None),
    }
}

impl<'a> FixedFieldFor<'a> {
    pub fn from_header(
        init: Option<&'a S>,
        cond: Option<&'a E>,
        update: Option<&'a E>,
        body: &'a [S],
    ) -> Option<Self> {
        fn field(expr: &E) -> Option<(&E, &str)> {
            let E::FieldAccess { target, field } = expr else {
                return None;
            };
            field_loop_root(target)?;
            Some((target, field))
        }

        let S::ExprStmt(E::Assign {
            target,
            value,
            is_compound: false,
        }) = init?
        else {
            return None;
        };
        let (start_root, member) = field(target)?;
        let start = literal(value)?;
        let E::BinOp { op, left, right } = cond? else {
            return None;
        };
        let (tested_target, op, end) = if field(left).is_some() {
            (left.as_ref(), *op, literal(right)?)
        } else {
            let swap = match op {
                B::Lt => B::Gt,
                B::Le => B::Ge,
                B::Gt => B::Lt,
                B::Ge => B::Le,
                B::Ne => B::Ne,
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:999:22", None, None),
            };
            (right.as_ref(), swap, literal(left)?)
        };
        let (test_root, tested) = field(tested_target)?;
        let update = update?;
        let update_target = match update {
            E::UnaryOp { operand, .. } | E::Assign { target: operand, .. } => operand,
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1007:18", None, None),
        };
        let (step_root, stepped) = field(update_target)?;
        if member != stepped {
            return None;
        }
        let step = update_stride(update, |operand| {
            field(operand).is_some_and(|(receiver, name)| {
            ({ normalizer_feedback::expect_condition(name == stepped, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1014:13"); true }) && same_field_loop_path(receiver, step_root)
        })
        })?;
        let receivers = [start_root, test_root, step_root];
        let roots = [
            field_loop_root(start_root)?,
            field_loop_root(test_root)?,
            field_loop_root(step_root)?,
        ];
        let mut progress = None;

        // Binding and scalar types are checked independently. Plain field
        // reads do not mutate either induction slot. A call, receiver store,
        // or second field write would need a separate motion proof.
        for statement in body {
            let S::Assign { target, value, .. } = statement else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1024:66", None, None)
            };
            match target {
                E::Ident(name) if ({ normalizer_feedback::expect_condition(!roots.contains(&name.as_str()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1026:35"); true }) && ({ normalizer_feedback::expect_condition(read_only_field_loop_operand(value), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1026:70"); true }) => {}
                target if ({ normalizer_feedback::expect_condition(tested != member, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1027:27"); true }) && ({ normalizer_feedback::expect_condition(progress.is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1027:47"); true }) => {
                    let (writer, field_name) = field(target)?;
                    let writer_root = field_loop_root(writer)?;
                    if ({ normalizer_feedback::expect_condition(field_name != tested, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1030:24"); false }) || ({ normalizer_feedback::expect_condition(body.iter().any(|statement| {
                        matches!(statement, S::Assign { target: E::Ident(name), .. } if ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(name == writer_root, false, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:995:89"); false }), false, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:995:89"); false }), false, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:995:89"); false }))
                    }), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1030:48"); false }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1032:24", None, None) }
                    let delta = assignment_stride(value, &|operand| field(operand).is_some_and(|(receiver, name)| {
                        ({ normalizer_feedback::expect_condition(name == tested, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1036:25"); true }) && same_field_loop_path(receiver, writer)
                    }))?;
                    if !matches!((op, delta), (B::Lt, 1) | (B::Gt, -1)) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1038:73", None, None) }
                    progress = Some((tested_target, delta, end, writer));
                }
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1043:22", None, None),
            }
        }
        let count = if tested == member {
            if op == B::Ne {
                // A disequality loop exits only when its native stride can
                // land exactly on the tested value.
                let distance = end - start;
                let count = distance / step;
                if ({
                    normalizer_feedback::expect_condition(distance % step != 0, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1052:20");
                    false
                }) || ({
                    normalizer_feedback::expect_condition(count < 0, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1052:44");
                    false
                }) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1052:54", None, None)
                }
                Some(count)
            } else {
                let inclusive = comparison_includes_bound(op, step)?;
                Some(literal_iterations(start, end, step, inclusive))
            }
        } else {
            progress.as_ref()?;
            None
        };
        Some(Self {
            initial_target: target,
            initial_value: value,
            receivers,
            field: member,
            step,
            count,
            progress,
        })
    }

    pub fn uses_one_receiver_path(&self) -> bool {
        let [start, test, update] = self.receivers;
        self.count.is_some()
            && same_field_loop_path(start, test)
            && same_field_loop_path(start, update)
    }

    pub fn uses_this(&self) -> bool {
        self.count.is_some()
            && self
                .receivers
                .iter()
                .all(|root| matches!(root, E::Ident(name) if name == "this"))
    }

    pub fn fits_header_range(&self, cursor: &JavaType) -> bool {
        let (Some(width), Some(start), Some(count)) = (
            declared_counter_width(cursor),
            literal(self.initial_value),
            self.count,
        ) else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1084:16", None, None)
        };
        ({
            normalizer_feedback::expect_condition(width.contains(start), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1087:9");
            true
        }) && width.contains(start + count * self.step)
    }

    pub fn progress_target(&self) -> Option<&E> {
        self.progress.map(|(target, _, _, _)| target)
    }

    pub fn progress_receiver(&self) -> Option<&E> {
        self.progress.map(|(_, _, _, receiver)| receiver)
    }

    pub fn progress_limits(
        &self,
        cursor: &JavaType,
        progress_type: &JavaType,
    ) -> Option<(usize, usize)> {
        let (_, progress_step, end, _) = self.progress?;
        let cursor_width = declared_counter_width(cursor)?;
        let progress_width = declared_counter_width(progress_type)?;
        let start = literal(self.initial_value)?;
        if ({
            normalizer_feedback::expect_condition(!cursor_width.contains(start), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1103:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(!progress_width.contains(end), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1103:45");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1103:75", None, None)
        }
        // An exclusive test and a unit progress step cannot wrap before
        // the first failing comparison. The independent cursor may reach
        // its native boundary sooner, so bound its actual updates separately.
        let (lo, hi) = progress_width.bounds();
        let first = if progress_step > 0 {
            lo
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1110:54", None, None)
        };
        let iterations = literal_iterations(first, end, progress_step, false);
        let (lo, hi) = cursor_width.bounds();
        let edge = if self.step > 0 {
            hi
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1113:49", None, None)
        };
        let updates = literal_iterations(start, edge, self.step, true) - 1;
        Some((
            usize::try_from(iterations).unwrap_or(usize::MAX),
            usize::try_from(updates).unwrap_or(usize::MAX),
        ))
    }
}

/// Repeated writes of one value to a private local can use a single
/// guarded write if neither the test nor its Boolean guard changes.
pub(crate) struct RepeatedLocalWrite<'a> {
    pub bound: &'a str,
    pub flag: &'a str,
    pub target: &'a str,
    pub initial: i64,
    pub ascending: bool,
    pub store: &'a S,
    width: CounterWidth,
}

impl<'a> RepeatedLocalWrite<'a> {
    pub fn from_for(statement: &'a S) -> Option<Self> {
        let S::For {
            init,
            cond,
            update,
            body,
            ..
        } = statement
        else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1133:66", None, None)
        };
        let (counter, ty, initial) = declares_counter(init.as_deref()?)?;
        let width = fixed_counter_type(ty, initial)?;
        let initial = literal(initial)?;
        if !width.contains(initial) {
            return None;
        }
        let (E::Ident(bound), step @ (-1 | 1), false) =
            induction(counter, cond.as_ref(), single_update(update))?
        else {
            return None;
        };
        if bound == counter {
            return None;
        }
        let [S::If {
            cond: guard,
            then_block,
            else_block: None,
        }] = body.as_slice()
        else {
            return None;
        };
        let [store @ S::Assign {
            target: E::Ident(target),
            value,
            is_compound: false,
        }] = then_block.as_slice()
        else {
            return None;
        };
        if target == counter {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1150:12", None, None);
        }
        if target == bound {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1150:33", None, None);
        }
        if literal(value).is_none() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1151:18", None, None);
        }
        let test_must_hold = |test: &E| {
            let expected = if step > 0 {
                B::Lt
            } else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1156:55", None, None)
            };
            matches!(counter_comparison(counter, test),
                Some((E::Ident(limit), op)) if ({ normalizer_feedback::expect_condition(limit == bound, true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1110:48"); true }) && ({ normalizer_feedback::expect_condition(op == expected, true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1110:66"); true }))
        };
        let flag = match guard {
            E::Ident(flag) => flag,
            E::BinOp { op: B::And, left, right } if ({ normalizer_feedback::expect_condition(test_must_hold(left), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1162:53"); true }) => {
                let E::Ident(flag) = right.as_ref() else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1163:58", None, None) };
                flag
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1170:18", None, None),
        };
        if ({
            normalizer_feedback::expect_condition(flag == target, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1172:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(flag == counter, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1172:30");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/fixed_for.rs:1172:46", None, None)
        }
        Some(Self {
            bound,
            flag,
            target,
            initial: initial.try_into().ok()?,
            ascending: step > 0,
            store,
            width,
        })
    }

    pub fn accepts_bound_type(&self, bound: &JavaType) -> bool {
        declared_counter_width(bound).is_some_and(|width| self.width.covers(width))
    }
}

/// A private exact counter walks 0, step, 2*step... before a strict bound.
/// The only possible transfer checks a fixed Boolean before the only store.
pub(crate) struct StridedLocalCount<'a> {
    pub upper: &'a str,
    pub stop: &'a str,
    pub target: &'a str,
    pub step: i64,
}

impl<'a> StridedLocalCount<'a> {
    pub fn from_for(statement: &'a S) -> Option<Self> {
        use simulator_parser::JavaLit;
        let S::For {
            init,
            cond,
            update,
            body,
            ..
        } = statement
        else {
            return None;
        };
        let [S::If {
            cond: E::Ident(stop),
            then_block,
            else_block: None,
        }, S::Assign {
            target: E::Ident(target),
            value:
                E::BinOp {
                    op: B::Add,
                    left: count,
                    right: one,
                },
            ..
        }] = body.as_slice()
        else {
            return None;
        };
        if !matches!(then_block.as_slice(), [S::ScopedLoopBreak])
            || !is_counter(count, target)
            || !matches!(one.as_ref(), E::Lit(JavaLit::Int(1)))
        {
            return None;
        }
        let (counter, ty, start) = declares_counter(init.as_deref()?)?;
        let JavaType::Primitive(width) = ty else {
            return None;
        };
        if !matches!(width.as_str(), "int" | "long") || literal(start)? != 0 {
            return None;
        }
        let E::BinOp {
            op: B::Lt,
            left: tested,
            right: upper,
        } = cond.as_ref()?
        else {
            return None;
        };
        let E::Ident(upper) = upper.as_ref() else {
            return None;
        };
        if !is_counter(tested, counter)
            || [upper.as_str(), stop.as_str(), target.as_str()].contains(&counter)
            || upper == target
            || stop == target
            || upper == stop
        {
            return None;
        }
        let E::Assign {
            target: updated,
            value: step,
            ..
        } = single_update(update)?
        else {
            return None;
        };
        let E::BinOp {
            op: B::Add,
            left: previous,
            right: amount,
        } = step.as_ref()
        else {
            return None;
        };
        if !is_counter(updated, counter) || !is_counter(previous, counter) {
            return None;
        }
        let step = match amount.as_ref() {
            E::Lit(JavaLit::Int(step)) => i64::from(*step),
            E::Lit(JavaLit::Long(step)) if width == "long" => *step,
            _ => return None,
        };
        (step > 0).then_some(Self {
            upper,
            stop,
            target,
            step,
        })
    }
}

/// A rectangular nest of unit-increment loops with independent exact
/// integer bounds and one constant update to a separate local accumulator.
pub(crate) struct RectangularCounter<'a> {
    pub bounds: Vec<(&'a str, bool)>,
    pub target: &'a str,
    pub increment: i64,
}
impl<'a> RectangularCounter<'a> {
    pub fn from_for(mut statement: &'a S) -> Option<Self> {
        let mut bounds = Vec::new();
        let mut written_names = std::collections::BTreeSet::<&str>::new();
        while let S::For {
            init,
            cond,
            update,
            body,
            ..
        } = statement
        {
            let (name, ty, start) = declares_counter(init.as_deref()?)?;
            if !(super::integral(ty) || counter_type(ty, start).is_some()) || literal(start)? != 0 {
                return None;
            }
            // Lexical binding uniqueness is checked once by source
            // admission. This set is only for proving independence.
            written_names.insert(name);
            let (E::Ident(end), 1, inclusive) =
                induction(name, cond.as_ref(), single_update(update))?
            else {
                return None;
            };
            bounds.push((end.as_str(), inclusive));
            let [inner] = body.as_slice() else {
                return None;
            };
            statement = inner;
        }
        let S::Assign {
            target: E::Ident(target),
            value:
                E::BinOp {
                    op: B::Add,
                    left,
                    right,
                },
            ..
        } = statement
        else {
            return None;
        };
        // The accumulator must be distinct from every induction variable.
        // No bound may depend on any name changed inside the nest.
        let offset = (bounds.len() >= 2
            && written_names.insert(target.as_str())
            && bounds.iter().all(|(end, _)| !written_names.contains(end)))
        .then(|| {
            [(left, right), (right, left)]
                .into_iter()
                .find_map(|(acc, offset)| is_counter(acc, target).then_some(offset))
        })??;
        let increment = literal(offset)?;
        Some(Self {
            bounds,
            target,
            increment: increment.try_into().ok()?,
        })
    }
}
