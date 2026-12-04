//! Declarative finite integer domains. Bounds are evaluated in the enclosing
//! scope, and the index exists only in the relation's predicates and projection.
use super::*;
use math::domains::relation::positional::{
    count_with_acquired_length, integer_polynomial, interval_sum, sum_polynomial,
};
use normalizer_ir::local::relation::{
    IntegerBound, IntegerRange, Op, RangeOperation, RangeScope, Scalar,
};

fn integer(value: Value) -> Result<Expr> {
    need(
        value.ty() == Ty::Integer,
        "integer range requires an exact integer",
    )?;
    value.scalar()
}

fn expression(
    scalar: &Scalar,
    env: &Env,
    position: Option<&Position<'_, '_>>,
    active: &Expr,
) -> Result<Value> {
    let (ty, value) = match scalar {
        Scalar::Integer(n) => (Ty::Integer, b::lit_integer(n.clone())),
        Scalar::Bool(value) => (Ty::Bool, b::lit_bool(*value)),
        Scalar::Text(value) => (Ty::Text, b::lit_str(value)),
        Scalar::Path(names) => {
            if let Some(value) = env.get(&names.join(".")) {
                return Ok(value.clone());
            }
            // `Scalar::Path` is built as `vec![n]` and only grows, so an
            // empty path cannot come from any producer; keep this as an
            // unreachable marker rather than a reachable rejection.
            let (root, rest) = names
                .split_first()
                .unwrap_or_else(|| normalizer_feedback::unreachable!("empty range operand"));
            let value = env
                .get(root)
                .cloned()
                .ok_or_else(|| fail(format!("unknown integer range operand {root}")))?;
            return rest
                .iter()
                .try_fold(value, |owner, field| values::field(owner, field));
        }
        Scalar::Indexed {
            source,
            index,
            fields,
        } => {
            return position
                .ok_or_else(|| fail("index projection requires a proved integer relation domain"))?
                .read(source, index, fields, env)
        }
        Scalar::IntegerBound(IntegerBound::Length, args) => {
            let value = expression(&args[0], env, position, active)?;
            let length = if let Some(length) = value.materialized_array_length() {
                length
            } else if let Value::Sequence { name, null, .. } = value {
                need(
                    b::path_implies(active, &math::normalize(b::not(null))),
                    "length requires an acquired non-null sequence",
                )?;
                super::source_arrays::borrowed_array_length(&name)
            } else {
                return Err(fail("length requires an acquired non-null sequence"));
            };
            (Ty::Integer, length)
        }
        Scalar::IntegerBound(bound, args) => {
            let left = integer(expression(&args[0], env, position, active)?)?;
            let right = integer(expression(&args[1], env, position, active)?)?;
            if *bound == IntegerBound::Min
                && is_sequence_length(&left)
                && is_sequence_length(&right)
            {
                return Ok(Value::Term(
                    Ty::Integer,
                    math::domains::relation::positional::minimum(left, right),
                ));
            }
            (
                Ty::Integer,
                math::case_orientation::integer_extremum(left, right, *bound == IntegerBound::Min),
            )
        }
        Scalar::Binary(op, lhs, rhs) => {
            let left = expression(lhs, env, position, active)?;
            let right = expression(rhs, env, position, active)?;
            need(
                left.ty() == right.ty(),
                "range operands have different domains",
            )?;
            if !matches!(op, Op::Eq | Op::Ne) {
                need(
                    left.ty() == Ty::Integer,
                    "range arithmetic or order requires integers",
                )?;
            }
            let (ty, make): (Ty, fn(Expr, Expr) -> Expr) = match op {
                Op::Add => (Ty::Integer, b::add),
                Op::Sub => (Ty::Integer, b::sub),
                Op::Mul => (Ty::Integer, b::mul),
                Op::Eq => (Ty::Bool, b::eq),
                Op::Ne => (Ty::Bool, b::ne),
                Op::Lt => (Ty::Bool, b::lt),
                Op::Le => (Ty::Bool, b::le),
                Op::Gt => (Ty::Bool, b::gt),
                Op::Ge => (Ty::Bool, b::ge),
            };
            // Arithmetic on a range binder has already acquired an exact integer.
            let arithmetic_position = position.filter(|_| ty == Ty::Integer);
            let operand = |value: Value| -> Result<Expr> {
                let value = value.scalar()?;
                if let Some(position) = arithmetic_position {
                    if value.as_row_value() == Some(&position.index) {
                        return Ok(b::acquired_integer_row(&position.index));
                    }
                }
                Ok(value)
            };
            (ty, make(operand(left)?, operand(right)?))
        }
        Scalar::NullPredicate { .. } => {
            return Err(fail("SQL NULL test does not belong to an integer range"))
        }
    };
    Ok(Value::Term(ty, math::normalize(value)))
}

fn is_sequence_length(value: &Expr) -> bool {
    matches!(
        value.as_relation_aggregate(),
        Some((
            math::RelationAggregateKind::Count,
            RelationExpr::Base {
                origin: math::domains::relation::BaseOrigin::Sequence,
                ..
            },
            None,
            None
        ))
    )
}

struct Position<'a, 'p> {
    engine: &'a Engine<'p>,
    alias: &'a str,
    index: String,
    lower: &'a Expr,
    upper: &'a Expr,
    path: &'a Expr,
}

impl Position<'_, '_> {
    fn read(&self, source: &str, index: &Scalar, fields: &[String], env: &Env) -> Result<Value> {
        let (item, name, null, projected_field) = match env.get(source) {
            Some(Value::Sequence {
                item, name, null, ..
            }) => (item, name, null.clone(), None),
            Some(Value::LocalIntArray(super::source_arrays::LocalIntArray::Concrete(
                super::source_arrays::ConcreteLocalArray::Projection { source, field, identity },
            ))) => {
                let reference = b::heap_ref(*identity);
                { if !(!self.engine.realtime_store.entries().iter().any(|entry| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:164:78", None, None) })) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:163:17", "index projection needs its acquired sequence without potentially overlapping writes"), None, None); } };
                (&Ty::Integer, source, b::lit_bool(false), Some(field))
            }
            _ => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:172:18", None, None) }
        };
        let length = super::source_arrays::borrowed_array_length(name);
        let mut endpoints = env.clone();
        let substitute = |env: &mut Env, index: Expr| {
            env.insert(self.alias.into(), Value::Term(Ty::Integer, index));
        };
        substitute(&mut endpoints, self.lower.clone());
        let first = integer(expression(index, &endpoints, None, self.path)?)?;
        substitute(
            &mut endpoints,
            math::normalize(b::sub(self.upper.clone(), b::lit_int(1))),
        );
        let last = integer(expression(index, &endpoints, None, self.path)?)?;
        let nonempty = math::normalize(b::and(
            self.path.clone(),
            b::lt(self.lower.clone(), self.upper.clone()),
        ));
        let mut probe = env.clone();
        let row = b::acquired_integer_row(&self.index);
        substitute(&mut probe, row.clone());
        let subscript = integer(expression(index, &probe, None, &nonempty)?)?;
        // A constant slope determines which endpoint has the smallest subscript.
        let coefficient = integer_polynomial(&subscript, &self.index)
            .filter(|[_, _, quadratic]| quadratic == &b::lit_int(0))
            .and_then(|[_, linear, _]| linear.as_lit()?.as_integer())
            .ok_or_else(|| fail("indexed projection needs a provable affine subscript"))?;
        let (low, high) = if coefficient < 0.into() {
            (last, first)
        } else {
            (first, last)
        };
        let high_exclusive = math::normalize(b::add(high, b::lit_int(1)));
        let reverse = math::normalize(b::sub(b::sub(length.clone(), b::lit_int(1)), row.clone()));
        let direct_or_reversed_from_zero = self
            .lower
            .as_lit()
            .and_then(math::Lit::as_integer)
            .is_some_and(|n| n == 0.into())
            && (subscript == row || subscript == reverse);
        need(
            b::path_implies(&nonempty, &math::normalize(b::not(null.clone()))),
            "index projection cannot prove a non-null sequence",
        )?;
        {
            if !(projected_field.is_some()
                || ({
                    normalizer_feedback::expect_condition(!self.engine.source_array_may_have_writes(name, &nonempty), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:206:45");
                    true
                }))
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:209:9", "index projection requires an unchanged acquired sequence"), None, None);
            }
        };
        let active = self.engine.normalize_execution_value(self.path.clone());
        let active_nonempty = self.engine.normalize_execution_value(nonempty.clone());
        need(
            (direct_or_reversed_from_zero && upper_bounded_by(self.upper, &length, &active))
                || b::path_implies(
                    &active_nonempty,
                    &math::normalize(b::ge(low, b::lit_int(0))),
                ) && upper_bounded_by(&high_exclusive, &length, &active_nonempty),
            "index projection cannot prove its subscript stays within the sequence",
        )?;
        if fields.is_empty() && *item == Ty::Integer {
            let array = match projected_field {
                Some(field) => RelationExpr::RecordProjection {
                    source: name.clone(),
                    field: field.clone(),
                },
                None => RelationExpr::base(name, "value"),
            };
            return Ok(Value::Term(
                Ty::Integer,
                r::relation_nth_value(array, subscript),
            ));
        }
        let [field] = fields else {
            return Err(fail("index projection needs a declared scalar field"));
        };
        let context = self.engine.entry_context;
        if *item != Ty::Ref {
            return Err(fail("indexed record field requires a record sequence"));
        }
        let (ty, primitive) = if context.has_record_array_field(name, field, "number") {
            (Ty::Integer, math::Primitive::Number)
        } else if context.has_record_array_field(name, field, "bool") {
            (Ty::Bool, math::Primitive::Boolean)
        } else {
            return Err(fail(format!("undeclared indexed field {field}")));
        };
        Ok(Value::Term(
            ty,
            math::domains::relation::positional::field_at(name, subscript, field, primitive),
        ))
    }
}

fn upper_bounded_by(value: &Expr, limit: &Expr, active: &Expr) -> bool {
    use math::domains::relation::positional::{integer_domain, minimum_bounds};
    if value == limit
        || b::path_implies(
            active,
            &math::normalize(b::le(value.clone(), limit.clone())),
        )
    {
        return true;
    }
    if let Some((a, b)) = minimum_bounds(value) {
        return upper_bounded_by(a, limit, active) || upper_bounded_by(b, limit, active);
    }
    if let Some((
        math::RelationAggregateKind::FirstValue,
        relation,
        Some(selected),
        Some(fallback),
    )) = value.as_relation_aggregate()
    {
        if let Some(domain) = integer_domain(relation) {
            if selected.as_row_value() == Some(domain.alias)
                || is_successor_of(selected, domain.alias)
            {
                return upper_bounded_by(domain.upper, limit, active)
                    && upper_bounded_by(fallback, limit, active);
            }
        }
    }
    false
}

fn is_successor_of(value: &Expr, alias: &str) -> bool {
    let Some((BinOpKind::Add, left, right)) = value.as_binop() else {
        return false;
    };
    let is_one = |candidate: &Expr| {
        candidate
            .as_lit()
            .and_then(math::Lit::as_integer)
            .is_some_and(|number| number == 1.into())
    };
    if left.as_row_value() != Some(alias) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:306:6", None, None);
    }
    if is_one(right) {
        return true;
    }
    if right.as_row_value() == Some(alias) {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:307:13", None, None);
    }
    false
}

fn indexed_domain<'a, 'program>(
    engine: &'a Engine<'program>,
    scope: &'a RangeScope,
    env: &Env,
    lower: &'a Expr,
    upper: &'a Expr,
    path: &'a Expr,
) -> Result<(RelationExpr, Env, Position<'a, 'program>)> {
    let alias = &scope.alias;
    let mut index = "i".to_owned();
    while engine.entry_context.parameter_type(&index).is_some() {
        index.push('_');
    }
    let mut local = env.clone();
    local.insert(
        alias.clone(),
        Value::Term(Ty::Integer, b::row_value(&index)),
    );
    let mut domain = if math::normalize(b::ge(lower.clone(), upper.clone())).as_bool() == Some(true)
    {
        RelationExpr::Empty
    } else {
        RelationExpr::vector(
            math::domains::relation::positional::range(lower.clone(), upper.clone()),
            &index,
        )
    };
    let position = Position {
        engine,
        alias,
        index,
        lower,
        upper,
        path,
    };
    for filter in &scope.filters {
        let predicate = expression(filter, &local, Some(&position), path)?;
        need(
            predicate.ty() == Ty::Bool,
            "integer range filter requires a boolean",
        )?;
        domain = RelationExpr::select(predicate.scalar()?, domain);
    }
    Ok((domain, local, position))
}

impl Engine<'_> {
    pub(super) fn assign_numeric_range(
        &mut self,
        range: &IntegerRange,
        slots: &BTreeMap<String, String>,
        env: &mut Env,
        path: &Expr,
    ) -> Result<()> {
        let binding = &slots[&range.binding];
        let local: Env = slots
            .iter()
            .map(|(source, slot)| {
                // A TypeScript number uses the decimal carrier. A proved
                // integral literal may enter the integer domain unchanged.
                let value = &env[slot];
                let acquired = match value {
                    Value::Term(Ty::Decimal, expr)
                        if expr.as_lit().and_then::<i64, _>(|n| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:373:55", None, None)).is_some() =>
                    { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:374:21", None, None) }
                    _ => value.clone(),
                };
                (source.clone(), acquired)
            })
            .collect();
        let result = self.integer_range_value(range, &local, path)?;
        let result = if range.accumulate {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:383:42", None, None)
        } else {
            result
        };
        let value = Value::Term(Ty::Decimal, self.normalize_execution_value(result));
        self.assign_local_value(env, binding, value)
    }

    pub(super) fn source_integer_range(
        &mut self,
        range: &IntegerRange,
        env: &mut Env,
        path: &Expr,
    ) -> Result<()> {
        let initial = if range.accumulate {
            let target_error = "range operation requires a declared integer output";
            let prior = env.get(&range.binding).ok_or_else(|| fail(target_error))?;
            need(prior.ty() == Ty::Integer, target_error)?;
            Some(prior.scalar()?)
        } else {
            None
        };
        let value = self.integer_range_value(range, env, path)?;
        let value = match initial {
            Some(initial) => b::add(initial, value),
            None => value,
        };
        env.insert(
            range.binding.clone(),
            Value::Term(Ty::Integer, math::normalize(value)),
        );
        Ok(())
    }

    fn integer_range_value(
        &mut self,
        range: &IntegerRange,
        env: &Env,
        path: &Expr,
    ) -> Result<Expr> {
        let lower = integer(expression(&range.lower, env, None, path)?)?;
        let upper = integer(expression(&range.upper, env, None, path)?)?;
        Ok(match &range.select {
            RangeOperation::Count => {
                // A successful bound read already proved the sequence live.
                // Carry that fact here, not as a global assumption about
                // COALESCE(SUM(...), 0) or a nullable source.
                let acquired_length =
                    matches!(&range.upper, Scalar::IntegerBound(IntegerBound::Length, _))
                        || self.source_relations.acquired_lengths.contains(&upper);
                count_with_acquired_length(lower, upper, acquired_length)
            }
            RangeOperation::FilteredCount(scope) => {
                let (domain, _, _) = indexed_domain(self, scope, env, &lower, &upper, path)?;
                r::relation_sum(domain, b::lit_int(1))
            }
            RangeOperation::Sum => interval_sum(lower, upper),
            RangeOperation::ProjectedSum { scope, value: term } => {
                let (domain, local, position) =
                    indexed_domain(self, scope, env, &lower, &upper, path)?;
                let value = integer(expression(term, &local, Some(&position), path)?)?;
                if !scope.filters.is_empty() {
                    r::relation_sum(domain, value)
                } else if let Some(coefficients) = integer_polynomial(&value, &position.index) {
                    sum_polynomial(coefficients, lower, upper)
                } else {
                    r::relation_sum(domain, value)
                }
            }
            RangeOperation::First {
                scope,
                value,
                fallback,
            } => {
                let local = match value {
                    Scalar::Indexed {
                        source,
                        index,
                        fields,
                    } if scope.filters.is_empty()
                        && ({
                            normalizer_feedback::expect_condition(fields.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:457:32");
                            true
                        })
                        && ({
                            normalizer_feedback::expect_condition(source != &scope.alias, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:458:32");
                            true
                        })
                        && matches!(
                            index.as_ref(),
                            Scalar::Path(names) if ({ normalizer_feedback::expect_condition(names.as_slice() == [scope.alias.as_str()], true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:449:56"); true })
                        ) =>
                    {
                        env.get(source)
                    }
                    _ => None,
                };
                if let Some(Value::LocalIntArray(array)) = local {
                    let length = math::normalize(array.length_expr());
                    let nonempty =
                        math::normalize(b::and(path.clone(), b::lt(lower.clone(), upper.clone())));
                    let nonnegative = math::normalize(b::ge(lower.clone(), b::lit_int(0)));
                    {
                        if !(({
                            normalizer_feedback::expect_condition(b::path_implies(&nonempty, &nonnegative), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:473:25");
                            true
                        }) && ({
                            normalizer_feedback::expect_condition(upper_bounded_by(&upper, &length, &nonempty), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:455:32");
                            true
                        })) {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:460:21", "index projection cannot prove its subscript stays within the sequence"), None, None);
                        }
                    };
                    let fallback = integer(expression(fallback, env, None, path)?)?;
                    (self.first_owned_integer_array(
                        array,
                        &lower,
                        Some(&upper),
                        &Value::Term(Ty::Integer, fallback),
                        path.clone(),
                    )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/source_range.rs:457:21", None, None))
                    .scalar()?
                } else {
                    let (domain, local, position) =
                        indexed_domain(self, scope, env, &lower, &upper, path)?;
                    r::relation_first_value(
                        domain,
                        integer(expression(value, &local, Some(&position), path)?)?,
                        integer(expression(fallback, env, None, path)?)?,
                    )
                }
            }
        })
    }
}
