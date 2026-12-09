//! Translate source statements into scoped IR actions.
use super::*;
use normalizer_feedback::{raise, PanicKind};
use normalizer_ir::carrier::{ExactDecimalOperator, NarrowIntegerStorage, WordWidth};

fn loop_carrier_capacity<T>(value: i128, part: &str, key: &str) -> T
where
    T: TryFrom<i128>,
{
    match T::try_from(value) {
        Ok(value) => value,
        Err(_) => raise(
            PanicKind::Capacity,
            format_args!("proved Java loop {part} {value} exceeds the IR carrier capacity"),
            None,
            Some(key),
        ),
    }
}

fn fresh_assignment_slot(scope: &Scope, stem: &str) -> Option<String> {
    (0usize..)
        .map(|sequence| format!("_normalizer_{stem}_{sequence}"))
        .find(|name| !scope.contains_key(name))
}

fn compound_array_store(
    scope: &Scope,
    array: Node,
    index: Node,
    op: B,
    rhs: (Domain, Node),
    out_of_bounds: String,
    component: PrimitiveArrayComponent,
) -> Option<Action> {
    // Acquire the array and index once, then read the old slot before the RHS.
    let array_name = fresh_assignment_slot(scope, "array")?;
    let index_name = fresh_assignment_slot(scope, "index")?;
    let array_slot = Node::Var {
        name: array_name.clone(),
    };
    let index_slot = Node::Var {
        name: index_name.clone(),
    };
    let old = Node::ArrayRead {
        array: Box::new(array_slot.clone()),
        index: Box::new(index_slot.clone()),
        out_of_bounds: out_of_bounds.clone(),
    };
    let value = match rhs {
        (Domain::Integer, rhs) => exact_integer_arithmetic(op, Box::new(old), Box::new(rhs))?,
        (Domain::NativeDecimal, rhs) => {
            let old = Box::new(Node::WidenInteger { value: Box::new(old) });
            let (_, result) = exact_decimal_operation(op, old, Box::new(rhs));
            Node::DecimalToSignedInteger {
                value: Box::new(result),
                width: if component == PrimitiveArrayComponent::Long {
                    WordWidth::Int64
                } else {
                    WordWidth::Int32
                },
            }
        }
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:55:14", None, None),
    };
    let narrow_storage = match component {
        PrimitiveArrayComponent::Byte => Some(NarrowIntegerStorage::SignedByte),
        PrimitiveArrayComponent::Short => Some(NarrowIntegerStorage::SignedShort),
        PrimitiveArrayComponent::Char => Some(NarrowIntegerStorage::UnsignedChar),
        PrimitiveArrayComponent::Int | PrimitiveArrayComponent::Long => None,
    };
    let value = match narrow_storage {
        Some(storage) => Node::NarrowInteger {
            storage,
            value: Box::new(value),
        },
        None => value,
    };
    Some(Action::Scope {
        body: vec![
            Action::Let {
                name: array_name,
                value: array,
            },
            Action::Let {
                name: index_name,
                value: index,
            },
            Action::StoreArray {
                array: array_slot,
                index: index_slot,
                value,
                out_of_bounds,
            },
        ],
    })
}

impl Lowering<'_> {
    fn decimal_sum_projection(
        &self,
        query: &normalizer_ir::local::relation::Query,
        projection: &normalizer_ir::local::relation::Scalar,
        scope: &Scope,
    ) -> bool {
        use normalizer_feedback::Invariant as _;
        use normalizer_ir::local::relation::{Clause, Op, Scalar};

        fn is_decimal(value: &Scalar, path_is_decimal: &impl Fn(&[String]) -> bool) -> bool {
            match value {
                Scalar::Path(path) => path_is_decimal(path),
                Scalar::Binary(Op::Add | Op::Sub | Op::Mul, left, right) => {
                    ({
                        normalizer_feedback::expect_condition(is_decimal(left, path_is_decimal), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:85:21");
                        false
                    }) || is_decimal(right, path_is_decimal)
                }
                _ => false,
            }
        }

        let mut bindings = BTreeMap::new();
        let path_is_decimal = |path: &[String], bindings: &BTreeMap<&str, bool>| {
            let (root, fields) = path
                .split_first()
                .expect_invariant("parsed row path has an identifier");
            if let [name] = path {
                if let Some(&decimal) = bindings.get(name.as_str()) {
                    return decimal;
                }
            }
            let owner = if root == &query.alias {
                match scope.get(&query.source) {
                    Some(Domain::Rows(layout) | Domain::RecordArray(layout)) => {
                        Some(Domain::Object(*layout))
                    }
                    _ => None,
                }
            } else {
                scope.get(root).copied()
            };
            let ty = fields.iter().fold(owner, |owner, field| match owner {
                Some(Domain::Object(layout)) => self.layout_field(layout, field),
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:111:22", None, None),
            });
            matches!(ty, Some(Domain::Decimal | Domain::NativeDecimal))
        };
        for clause in &query.clauses {
            if let Clause::Let(name, value) = clause {
                let decimal = is_decimal(value, &|path| path_is_decimal(path, &bindings));
                bindings.insert(name.as_str(), decimal);
            }
        }
        is_decimal(projection, &|path| path_is_decimal(path, &bindings))
    }

    pub(super) fn statements(
        &mut self,
        statements: &[S],
        scope: &mut Scope,
        returns: Domain,
        key: &str,
    ) -> Option<(Vec<Action>, bool)> {
        self.statements_in_case(statements, scope, returns, key, None)
    }

    fn statements_in_case(
        &mut self,
        statements: &[S],
        scope: &mut Scope,
        returns: Domain,
        key: &str,
        mut switch_locals: Option<&mut Vec<Action>>,
    ) -> Option<(Vec<Action>, bool)> {
        let mut steps = Vec::with_capacity(statements.len());
        let mut exits = false;
        for (index, statement) in statements.iter().enumerate() {
            if ({
                if exits {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB statement_to_ir:178:16:178:21:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            }) {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] Java statement remains after the block exits",
                    None,
                    None,
                );
            }
            let (step, terminal) = match statement {
                S::VarDecl {
                    java_type,
                    name,
                    initializer: None,
                    nullable,
                    ..
                } => {
                    use normalizer_ir::local::LocalIr;
                    let Some(instruction) = crate::admission::initializer_directive(
                        java_type, name, &statements[index + 1..],
                    ) else {
                        let domain = self.local_domain(java_type)?;
                        let domain = if domain == Domain::Text {
                            // The first assignment may supply a null reference.
                            Domain::NullableText
                        } else {
                            domain
                        };
                        scope.insert(name.clone(), domain);
                        switch_locals.as_deref_mut().unwrap_or(&mut steps)
                            .push(Action::DeclareLocal { name: name.clone() });
                        continue;
                    };
                    let expected = match instruction {
                        LocalIr::Relation(query)
                            if matches!(
                                query.operation,
                                normalizer_ir::local::relation::Operation::OnRows(
                                    normalizer_ir::local::relation::RowOperation::Project(_)
                                )
                            ) =>
                        {
                            self.projected_row_domain(java_type)?
                        }
                        LocalIr::Relation(query)
                            if matches!(
                                query.operation,
                                normalizer_ir::local::relation::Operation::OnRows(
                                    normalizer_ir::local::relation::RowOperation::FirstRow
                                )
                            ) =>
                        {
                            Domain::Object(self.declared_row_owner(java_type)?)
                        }
                        _ => self
                            .local_domain(java_type)
                            .or_else(|| self.projected_row_domain(java_type))?,
                    };
                    let expected = if expected == Domain::Text && nullable.is_some() {
                        Domain::NullableText
                    } else {
                        expected
                    };
                    let (destination, result_type) = match instruction {
                        LocalIr::IntegerRange(range) if ({ if !range.accumulate { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB statement_to_ir:236:57:236:74:F", None, None) } }) => {
                            (&range.binding, Domain::Integer)
                        }
                        LocalIr::Relation(query) => { normalizer_feedback::expect_condition((!query.accumulate), true, "unobserved condition R103"); {
                            use normalizer_ir::local::relation::{Operation, RowOperation};
                            let output = match query.operation {
                                Operation::OnRows(RowOperation::Project(_))
                                    if matches!(expected, Domain::Rows(_)) =>
                                {
                                    expected
                                }
                                Operation::OnRows(RowOperation::EagerPath { .. }) => Domain::Array,
                                Operation::OnRows(RowOperation::FirstValue { .. })
                                    if matches!(
                                        expected,
                                        Domain::Integer
                                            | Domain::Bool
                                            | Domain::Text
                                            | Domain::NullableText
                                    ) =>
                                {
                                    expected
                                }
                                Operation::OnRows(RowOperation::FirstValue { .. })
                                    if matches!(expected, Domain::Object(_)) =>
                                {
                                    return self.refuse(
                                        "NORM-PROJECT",
                                        "ordered scalar first requires a scalar destination, not a declared record",
                                    );
                                }
                                Operation::OnRows(RowOperation::FirstRow) => match expected {
                                    Domain::Object(layout) => Domain::OrderedRow(layout),
                                    // The enclosing guard derives `expected` from
                                    // `declared_row_owner`, which is always
                                    // `Domain::Object` for a first-row relation.
                                    _ => normalizer_feedback::unreachable!(
                                        "first-row expected domain is Object by construction"
                                    ),
                                },
                                _ => Domain::Integer,
                            };
                            (&query.binding, output)
                        } },
                        LocalIr::ProjectedUnionCount { binding, .. } => (binding, Domain::Integer),
                        LocalIr::MemberChoice { binding, .. } => (
                            binding,
                            match expected {
                                Domain::Object(layout) => Domain::ProjectedRecord(layout),
                                _ => Domain::Integer,
                            },
                        ),
                        LocalIr::SqlWrite(statement) => (&statement.binding, Domain::Integer),
                        LocalIr::Decimal(operation) => (&operation.binding, Domain::Decimal),
                        _ => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN statement_to_ir:298:30:298:41:L", None, None) },
                    };
                    let matches = expected == result_type
                        || matches!(
                            (expected, result_type),
                            (Domain::Object(_), Domain::OrderedRow(_))
                        )
                        || matches!(
                            (expected, result_type),
                            (Domain::Object(_), Domain::ProjectedRecord(_))
                        );
                    if !matches || ({ normalizer_feedback::expect_condition(destination != name, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:272:36"); false }) {
                        return None;
                    }
                    { normalizer_feedback::expect_condition(scope.insert(name.clone(), result_type).is_some(), false, "unobserved condition R105");  }
                    continue;
                }
                S::LocalIr(normalizer_ir::local::LocalIr::MemberChoice {
                    binding,
                    members,
                    empty,
                }) => {
                    use normalizer_ir::local::MemberChoiceFallback;
                    if let Some(Domain::ProjectedRecord(layout)) = scope.get(binding).copied() {
                        let MemberChoiceFallback::Local(empty) = empty else {
                            return self.refuse(
                                "NORM-PROJECT",
                                "record choice needs a same-type record parameter fallback",
                            );
                        };
                        let owner = self.program.classes().get(layout)?;
                        if scope.get(members) != Some(&Domain::RecordArray(layout)) {
                            return self.refuse(
                                "NORM-PROJECT",
                                format!("record choice candidates {members} must be a sequence of {}", owner.full_name()),
                            );
                        }
                        if scope.get(empty) != Some(&Domain::Object(layout)) {
                            return self.refuse(
                                "NORM-PROJECT",
                                "record choice needs a same-type record parameter fallback",
                            );
                        }
                        steps.push(Action::ChooseRecordMember {
                            binding: binding.clone(),
                            members: members.clone(),
                            empty: empty.clone(),
                            nominal: owner.full_name(),
                            layout: self.record_field_types(layout, &mut BTreeSet::new())?,
                        });
                        continue;
                    }
                    if scope.get(members) != Some(&Domain::Array) {
                        return self.refuse(
                            "NORM-PROJECT",
                            "member choice requires a direct integer source array",
                        );
                    }
                    if scope.get(binding) != Some(&Domain::Integer) {
                        return self.refuse(
                            "NORM-PROJECT",
                            format!("integer member choice needs an integer destination: {binding}"),
                        );
                    }
                    if let MemberChoiceFallback::Local(name) = empty {
                        if scope.get(name) != Some(&Domain::Integer) {
                            return self.refuse(
                                "NORM-PROJECT",
                                format!("integer member choice needs an integer fallback: {name}"),
                            );
                        }
                    }
                    (
                        Action::ChooseIntegerMember {
                            binding: binding.clone(),
                            members: members.clone(),
                            empty: empty.clone(),
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::SqlWrite(statement)) => {
                    use normalizer_ir::local::ScalarOperand;
                    let exception = (crate::admission::exception_name(
                        self.program,
                        &statement.exception,
                        self.evidence.exception_parents,
                    )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:393:37", None, None));
                    if scope.get(&statement.binding) != Some(&Domain::Integer)
                        || ({ normalizer_feedback::expect_condition(statement.operands().any(|(_,value)| {
                            matches!(value,ScalarOperand::Local(name) if ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(!matches!(scope.get(name),Some(Domain::Integer|Domain::Text|Domain::Bool)), false, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:402:74"); false }), false, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:402:74"); false }), false, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:402:74"); false }))
                        }), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:401:28"); false }) {
                        return None;
                    }
                    let mut statement = statement.clone();
                    statement.exception = exception;
                    (
                        Action::WriteSql {
                            statement: Box::new(statement),
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::Decimal(operation)) => {
                    if ({ if scope.get(&operation.binding) != Some(&Domain::Decimal) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB statement_to_ir:376:24:376:79:T", None, None) } else { false } }) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] Java decimal directive lacks a decimal destination", None, None);
                    }
                    (
                        Action::LocalDecimal {
                            operation: Box::new(operation.clone()),
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::IntegerRange(range)) => {
                    if scope.get(&range.binding) != Some(&Domain::Integer) {
                        return self.refuse(
                            "NORM-PROJECT",
                            format!("integer range result needs an integer local destination: {}", range.binding),
                        );
                    }
                    let fresh = matches!(index.checked_sub(1).and_then(|i| statements.get(i)),
                        Some(S::VarDecl {name, initializer: None,..}) if *name==range.binding);
                    (
                        Action::LocalRange {
                            range: Box::new(range.clone()),
                            fresh,
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::Relation(query)) => {
                    use normalizer_ir::local::relation::{Operation, RowOperation};
                    let destination = scope.get(&query.binding).copied()?;
                    let source = scope.get(&query.source).copied();
                    if let Operation::OnRows(RowOperation::Sum(value)) = &query.operation {
                        if ({ normalizer_feedback::expect_condition(destination == Domain::Integer, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:445:28"); true })
                            && self.decimal_sum_projection(query, value, scope)
                        {
                            return self.refuse(
                                "NORM-PROJECT",
                                "an integer destination cannot hold a decimal sum",
                            );
                        }
                    }
                    if let (
                        Operation::OnRows(RowOperation::EagerPath { link, leaf }),
                        Domain::Array,
                        Some(Domain::RecordArray(row)),
                    ) = (&query.operation, destination, source)
                    {
                        let row = self.program.classes().get(row)?;
                        let member = row.fields().iter().find(|f| f.name() == link)?;
                        let child = self
                            .program
                            .classes()
                            .get(self.declared_row_owner(member.java_type())?)?;
                        if !child
                            .fields()
                            .iter()
                            .any(|f| f.name() == leaf && crate::admission::integral(f.java_type()))
                        {
                            return self.refuse(
                                "NORM-PROJECT",
                                "eager projection leaf must be a declared integer",
                            );
                        }
                        steps.push(Action::ProjectEagerIntegerField {
                            binding: query.binding.clone(),
                            source: query.source.clone(),
                            link: link.clone(),
                            leaf: leaf.clone(),
                            optional: crate::admission::source_nullable_field(row, member),
                        });
                        continue;
                    }
                    let source_layout = if let Some(Domain::RecordArray(row)) = source {
                        Some(Box::new(self.record_query_layout(row)?))
                    } else {
                        None
                    };
                    use normalizer_ir::local::relation::ScalarFirstDestination;
                    let (layout, first_destination) = match (&query.operation, destination, source)
                    {
                        (
                            Operation::OnRows(
                                RowOperation::Count { .. }
                                | RowOperation::CountProjection { .. }
                                | RowOperation::Sum(_),
                            ),
                            Domain::Integer,
                            Some(Domain::RecordArray(_)),
                        ) => (None, None),
                        (
                            Operation::OnRows(RowOperation::Project(_)),
                            Domain::Rows(layout),
                            Some(Domain::RecordArray(_)),
                        ) => (Some(Box::new(self.row_layout(layout)?)), None),

                        (
                            Operation::OnRows(RowOperation::FirstRow),
                            Domain::OrderedRow(layout),
                            Some(Domain::Rows(_)),
                        ) => (Some(Box::new(self.row_layout(layout)?)), None),

                        (
                            Operation::NestedSum { .. },
                            Domain::Integer,
                            Some(Domain::NestedArray(crate::admission::IntegralSource::Int)),
                        ) => (None, None),

                        (
                            Operation::OnRows(RowOperation::Project(_)),
                            Domain::Rows(layout),
                            None | Some(Domain::Rows(_)),
                        ) => (Some(Box::new(self.row_layout(layout)?)), None),
                        (
                            Operation::OnRows(
                                RowOperation::Count { .. }
                                | RowOperation::CountProjection { .. }
                                | RowOperation::Sum(_)
                                | RowOperation::GroupCount { .. },
                            ),
                            Domain::Integer,
                            Some(Domain::Rows(_)),
                        ) => (None, None),
                        (
                            Operation::OnRows(RowOperation::FirstValue { .. }),
                            Domain::Integer,
                            Some(Domain::Rows(_) | Domain::RecordArray(_)),
                        ) => (None, Some(ScalarFirstDestination::Integer)),
                        (
                            Operation::OnRows(RowOperation::FirstValue { .. }),
                            Domain::Bool,
                            Some(Domain::Rows(_) | Domain::RecordArray(_)),
                        ) => (None, Some(ScalarFirstDestination::Bool)),
                        (
                            Operation::OnRows(RowOperation::FirstValue { .. }),
                            ty @ (Domain::Text | Domain::NullableText),
                            Some(Domain::Rows(_) | Domain::RecordArray(_)),
                        ) => (
                            None,
                            Some(ScalarFirstDestination::Text {
                                nullable: ty == Domain::NullableText,
                            }),
                        ),
                        (
                            Operation::JoinCount { source, .. },
                            Domain::Integer,
                            Some(Domain::Rows(_)),
                        ) if matches!(scope.get(source), Some(Domain::Rows(_))) => (None, None),
                        (
                            Operation::FirstArray { .. }
                            | Operation::OnRows(
                                RowOperation::Count { .. }
                                | RowOperation::CountProjection { .. }
                                | RowOperation::Sum(_),
                            ),
                            Domain::Integer,
                            Some(Domain::Array),
                        ) => (None, None),
                        (Operation::JoinCount { .. }, _, _) => {
                            return self
                                .refuse("NORM-PROJECT", "join requires two typed relation bindings")
                        }
                        _ => return None,
                    };
                    (
                        Action::CheckedRelation {
                            query: Box::new(query.clone()),
                            layout,
                            source_layout,
                            first_destination,
                        },
                        false,
                    )
                }
                S::LocalIr(normalizer_ir::local::LocalIr::ProjectedUnionCount {
                    binding,
                    first,
                    remaining,
                }) => {
                    if std::iter::once(first)
                        .chain(remaining)
                        .any(|column| {
                            column.declared_type.is_none()
                                && !matches!(scope.get(&column.source), Some(Domain::Rows(_)))
                        })
                    {
                        return self.refuse(
                            "NORM-PROJECT",
                            "projected union needs a declared table row source",
                        );
                    }
                    (
                        Action::ProjectedUnionCount {
                            binding: binding.clone(),
                            first: first.clone(),
                            remaining: remaining.clone(),
                        },
                        false,
                    )
                }

                S::VarDecl {
                    java_type,
                    name,
                    initializer: Some(initializer),
                    nullable,
                    ..
                } => {
                    let shape = self.local_domain(java_type).map(|shape| {
                        if shape == Domain::Text
                            && (nullable.is_some()
                                || (matches!(
                                    returns,
                                    Domain::Bool | Domain::Integer | Domain::NullableText
                                ) && Self::assigns_source_local(
                                    &statements[index + 1..],
                                    name,
                                )))
                        {
                            Domain::NullableText
                        } else {
                            shape
                        }
                    });
                    let open_alias = match (shape, initializer) {
                        (Some(Domain::Interface(wanted)), J::Ident(source))
                            if scope.get(source) == Some(&Domain::OpenInterface(wanted)) =>
                        {
                            Some(wanted)
                        }
                        _ => None,
                    };
                    let (expected, value) = if java_type.is_inferred_local() {
                        let (actual, value) = self.expression(initializer, scope)?;
                        let declared = if actual == Domain::Text && nullable.is_some() {
                            Domain::NullableText
                        } else {
                            actual
                        };
                        (declared, value)
                    } else if let Some(layout) = open_alias {
                        (
                            Domain::OpenInterface(layout),
                            self.expression(initializer, scope)?.1,
                        )
                    } else if let Some(
                        shape @ (Domain::Interface(_) | Domain::SpecializedInterface(_, _) | Domain::Boxed(_) | Domain::GenericProduct(_)),
                    ) = shape
                    {
                        (
                            shape,
                            self.destination_expression(initializer, scope, shape)?,
                        )
                    } else {
                        let (actual, value) =
                            self.expression(initializer, scope).or_else(|| {
                                if ({ normalizer_feedback::expect_condition(shape == Some(Domain::WideValue), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:665:36"); true })
                                    && matches!(initializer, J::Ternary { .. })
                                {
                                    self.destination_expression(
                                        initializer,
                                        scope,
                                        Domain::WideValue,
                                    )
                                    .map(|value| (Domain::WideValue, value))
                                } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:674:40", None, None) }
                            })?;
                        if shape == Some(Domain::WideValue)
                            && matches!(
                                actual,
                                Domain::Object(_)
                                    | Domain::NullReference
                                    | Domain::KnownWideReference
                            )
                        {
                            (
                                Domain::KnownWideReference,
                                Self::assignment(self.program, (actual, value), Domain::WideValue)?,
                            )
                        } else if let Domain::ProjectedRecord(layout) | Domain::OrderedRow(layout) =
                            actual
                        {
                            let declared_layout = if matches!(actual, Domain::ProjectedRecord(_)) {
                                self.declared_record_owner(java_type)
                            } else {
                                self.declared_row_owner(java_type)
                            };
                            if declared_layout != Some(layout) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:698:64", None, None) }
                            (actual, value)
                        } else if matches!(actual, Domain::Rows(_)) {
                            if self.projected_row_domain(java_type) != Some(actual) { raise(PanicKind::Unexpected, "coverage blind spot: java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:566:32", None, None) }
                            (actual, value)
                        } else if actual == Domain::NullableText && shape == Some(Domain::Text) {
                            (actual, value)
                        } else {
                            let expected = shape?;
                            (expected, self.bound_assignment((actual, value), expected)?)
                        }
                    };
                    { normalizer_feedback::expect_condition(scope.insert(name.clone(), expected).is_some(), false, "unobserved condition R110");  }
                    let name = name.clone();
                    let action = if let Some(locals) = switch_locals.as_deref_mut() {
                        locals.push(Action::DeclareLocal { name: name.clone() });
                        Action::AssignLocal { name, value }
                    } else {
                        Action::Let { name, value }
                    };
                    (action, false)
                }
                S::Assign {
                    target,
                    value,
                    is_compound,
                } => {
                    if let Some(root) = self.static_state_root(target, scope) {
                        let value = self.destination_expression(value, scope, Domain::Integer)?;
                        steps.push(Action::WriteState { target: vec![root], value });
                        continue;
                    }
                    let foreign_receiver = match target {
                        J::FieldAccess { target: receiver, .. } => match receiver.as_ref() {
                            J::Ident(name) if !scope.contains_key(name) => {
                                crate::admission::source_field(self.program, self.owner, name)
                                    .filter(|(owner, field)| {
                                        crate::admission::generic_product::blank_static_peer(owner, field)
                                    })
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((owner, field)) = foreign_receiver { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:739:68", None, None) }
                    self.require_static_slot_contract(target, scope)?;
                    if let J::Ident(name) = target {
                        if let Some(expected) = scope.get(name).copied() {
                            let value = self.destination_expression(value, scope, expected)?;
                            steps.push(Action::AssignLocal {
                                name: name.clone(),
                                value,
                            });
                            continue;
                        }
                    }
                    if let J::ArrayAccess { target, index } = target {
                        let (domain, array) = self.expression(target, scope)?;
                        // A simple store has passed Java assignment conversion. A compound
                        // store to a narrow component also needs its implicit conversion.
                        let reference_array =
                            matches!(domain, Domain::RecordArray(_) | Domain::ReferenceArrayView);
                        let component = domain.integral_array_component();
                        if component.is_none() {
                            if *is_compound {
                                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB statement_to_ir:717:52:717:64:T", None, None);
                            }
                            if !reference_array {
                                raise(PanicKind::Unexpected, "admitted array assignment has no supported component", None, None);
                            }
                        }
                        let (Domain::Integer, index) = self.primitive_expression(index, scope)? else { raise(PanicKind::Unexpected, "unobserved path R111", None, None) };
                        let out_of_bounds = "java.lang.ArrayIndexOutOfBoundsException".to_owned();
                        if *is_compound {
                            let (op, rhs) = crate::admission::array_compound_rhs(value)?;
                            let rhs = self.primitive_expression(rhs, scope)?;
                            let component = component.expect_invariant("admitted numeric compound array assignment has an integer component");
                            steps.push(compound_array_store(scope, array, index, op, rhs, out_of_bounds, component)?);
                        } else {
                            let value = if reference_array {
                                self.expression(value, scope)?.1
                            } else {
                                let (Domain::Integer, value) = self.primitive_expression(value, scope)? else { raise(PanicKind::Unexpected, "coverage blind spot: java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:656:33", None, None) };
                                value
                            };
                            steps.push(Action::StoreArray {
                                array,
                                index,
                                value,
                                out_of_bounds,
                            });
                        }
                        continue;
                    }
                    if let (
                        Some(
                            receiver @ (ReceiverLayout::Object(_)
                            | ReceiverLayout::GenericProduct(_)),
                        ),
                        J::Ident(field),
                    ) = (self.receiver_layout, target)
                    {
                        let expected = match receiver {
                            ReceiverLayout::GenericProduct(layout) => {
                                self.generic_product_field_domain(layout, field)?
                            }
                            _ => self.layout_field(receiver.layout(), field)?,
                        };
                        let value = (Self::assignment(
                            self.program,
                            self.expression(value, scope)?,
                            expected,
                        )).unwrap_or_else(|| raise(PanicKind::Unexpected, "coverage blind spot: java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:674:1", None, None));
                        steps.push(Action::StoreObjectField {
                            object: Node::Var {
                                name: "this".into(),
                            },
                            field: field.clone(),
                            value,
                        });
                        continue;
                    }
                    if self.entry_field(target, scope).is_none() {
                        let J::FieldAccess { target, field } = target else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:834:76", None, None) };
                        let (shape, object) = self.expression(target, scope)?;
                        if matches!(shape, Domain::ProjectedRecord(_)) {
                            return self.refuse(
                                "NORM-SOURCE-TYPE",
                                format!(
                                "field {field} of the acquired immutable record is not writable"
                            ),
                            );
                        }
                        let expected = match shape {
                            Domain::Object(layout) => self.layout_field(layout, field)?,
                            Domain::GenericProduct(layout) => {
                                self.generic_product_field_domain(layout, field)?
                            }
                            _ => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN statement_to_ir:803:34:803:45:L", None, None) },
                        };
                        if *is_compound && matches!(
                            expected, Domain::Integer | Domain::Bool | Domain::Text | Domain::NullableText
                        ) {
                            let (op, source_rhs) = crate::admission::field_compound_rhs(value)?;
                            let (rhs_domain, rhs) = self.expression(source_rhs, scope)?;
                            let name = fresh_assignment_slot(scope, "receiver")?;
                            let object_slot = Node::Var { name: name.clone() };
                            let old_value = Node::ObjectField {
                                object: Box::new(object_slot.clone()),
                                field: field.clone(),
                                returns: expected.ty(),
                            };
                            let (left, right) = (Box::new(old_value), Box::new(rhs));
                            let value = match (expected, rhs_domain) {
                                (Domain::Integer, Domain::Integer) => {
                                    exact_integer_arithmetic(op, left, right)?
                                }
                                (Domain::Integer, Domain::NativeDecimal) => {
                                    let literal = (crate::admission::integral_decimal_compound_operand(
                                        op, source_rhs,
                                    )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:848:51", None, None));
                                    let (_, rhs) = Self::constant(Domain::Integer, literal);
                                    exact_integer_arithmetic(op, left, Box::new(rhs))?
                                }
                                (Domain::Bool, Domain::Bool) => eager_boolean(op, left, right)?,
                                (Domain::Text | Domain::NullableText, domain) if ({ normalizer_feedback::expect_condition(op == B::Add, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:878:82"); true }) => {
                                    let right = match domain {
                                        Domain::Text | Domain::NullableText => right,
                                        Domain::Bool => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:881:57", None, None),
                                        Domain::NullReference => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:882:66", None, None),
                                        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:885:46", None, None),
                                    };
                                    Node::TextConcatDisplayingNull { left, right }
                                }
                                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:889:38", None, None),
                            };
                            steps.push(Action::Scope {
                                body: vec![
                                    Action::Let {
                                        name,
                                        value: object,
                                    },
                                    Action::StoreObjectField {
                                        object: object_slot,
                                        field: field.clone(),
                                        value,
                                    },
                                ],
                            });
                            continue;
                        }
                        // Other compound writes require a stable receiver.
                        if {
                            let condition = ({ normalizer_feedback::expect_condition(*is_compound, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:908:45"); false })
                                && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:909:36", None, None);
                            if condition { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:924:42", None, None) }
                            condition
                        } { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:932:27", None, None) }
                        let value = self.destination_expression(value, scope, expected)?;
                        steps.push(Action::StoreObjectField {
                            object,
                            field: field.clone(),
                            value,
                        });
                        continue;
                    }
                    let field = self.entry_field(target, scope)?;
                    let expected = self.state_domains[&field];
                    if ({ normalizer_feedback::expect_condition(expected.integral_array_component().is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:945:24"); true }) && ({ normalizer_feedback::expect_condition(!matches!(
                        expected,
                        Domain::Integer | Domain::NativeDecimal | Domain::Bool | Domain::Text
                            | Domain::NullableText | Domain::Object(_)
                    ), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:945:73"); false }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:949:23", None, None) }
                    let value = self
                        .destination_expression(value, scope, expected)
                        .or_else(|| {
                            self.refuse(
                                "NORM-PROJECT",
                                "entry state assignment type mismatch",
                            )
                        })?;
                    (
                        Action::WriteState {
                            target: vec![field],
                            value,
                        },
                        false,
                    )
                }
                S::ExprStmt(expression)
                    if crate::admission::source_local_update(expression).is_some() =>
                {
                    let (_, value) = self.expression(expression, scope)?;
                    (Action::Discard { value }, false)
                }
                S::ExprStmt(expression) if crate::admission::source_array_update(expression).is_some() => {
                    let (target, index, delta) = crate::admission::source_array_update(expression)?;
                    let (domain, array) = self.expression(target, scope)?;
                    let component = domain.integral_array_component()
                        .expect_invariant("admitted array update has an integer component");
                    let (Domain::Integer, index) = self.primitive_expression(index, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:979:98", None, None) };
                    let rhs = Self::constant(Domain::Integer, b::lit_int(delta));
                    let action = (compound_array_store(
                        scope, array, index, B::Add, rhs, "java.lang.ArrayIndexOutOfBoundsException".into(), component,
                    )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:930:34", None, None));
                    (action, false)
                }
                S::ExprStmt(expression @ (J::MethodCall { .. } | J::New { .. })) => {
                    let (_, value) = self.expression(expression, scope)?;
                    (Action::Discard { value }, false)
                }
                S::ThisConstructor(args) | S::SuperConstructor(args) => {
                    let lexical_receiver = self
                        .receiver_layout
                        .expect_invariant("constructor delegation has a receiver layout");
                    let owner_layout = if matches!(statement, S::SuperConstructor(_)) {
                        let parent = self.owner.supertype()?;
                        self.program
                            .classes()
                            .iter()
                            .position(|class| class.full_name() == parent)?
                    } else {
                        self.program
                            .classes()
                            .iter()
                            .position(|class| std::ptr::eq(class, self.owner))?
                    };
                    let owner = self.program.classes().get(owner_layout)?;
                    let (target, constructor) =
                        self.constructor_for_site(owner, statement, args.len())?;
                    let receiver = match lexical_receiver {
                        ReceiverLayout::GenericProduct(_) => lexical_receiver,
                        _ => ReceiverLayout::Object(owner_layout),
                    };
                    let lowered = args
                        .iter()
                        .zip(constructor.params())
                        .map(|(arg, (ty, name))| {
                            let expected = self.formal_domain(owner, constructor, ty, name)?;
                            self.destination_expression(arg, scope, expected)
                        })
                        .collect::<Option<Vec<_>>>()?;
                    let (function, _) = self.lower_receiver_callable(receiver, &target)?;
                    let args = std::iter::once(Node::Var {
                        name: "this".into(),
                    })
                    .chain(lowered)
                    .collect();
                    (
                        Action::Discard {
                            value: Node::InvokeObject { function, args },
                        },
                        false,
                    )
                }
                S::ObjectSuperConstructor => {
                    self.receiver_layout
                        .as_ref()
                        .expect_invariant("super constructor delegation has a receiver layout");
                    (Action::Scope { body: Vec::new() }, false)
                }
                S::Return(None) => {
                    { normalizer_feedback::expect_condition(returns != Domain::Unit, false, "unobserved condition R116");  }
                    (unit_return(), true)
                }
                S::Return(Some(expression)) => {
                    let value = self.checked_value(expression, scope, returns)?;
                    (Action::Return { value }, true)
                }
                S::SwitchBreak | S::ScopedLoopBreak | S::ScopedLoopContinue => {
                    use normalizer_ir::executable::RegionExit;
                    let target = match statement {
                        S::SwitchBreak => RegionExit::Switch,
                        S::ScopedLoopBreak => RegionExit::LoopBreak,
                        S::ScopedLoopContinue => RegionExit::LoopNext,
                        _ => normalizer_feedback::unreachable!(),
                    };
                    (Action::LeaveRegion { target }, true)
                }
                S::While { cond, body } | S::DoWhile { cond, body } => {
                    let (Domain::Bool, condition) = self.primitive_expression(cond, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1061:98", None, None) };
                    // Use the resolved invocation for a bound proof. Keep that
                    // invocation as the condition evaluated by the engine.
                    let guard_call = match &condition {
                        Node::Invoke { function, args } => match args.as_slice() {
                            [Node::Var { name }] => function.rsplit_once('.').and_then(|(owner, _)| {
                                let owner = self.program.find_class(owner)?;
                                let method = crate::admission::method_for_key(owner, function)?;
                                Some((name.as_str(), method))
                            }),
                            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1073:34", None, None),
                        },
                        _ => None,
                    };
                    let post = matches!(statement, S::DoWhile { .. });
                    let max_iterations = crate::admission::fixed_for::fixed_while_count(
                        &statements[..index],
                        cond,
                        body,
                        post,
                        guard_call,
                    );
                    let polling_count = if post || max_iterations.is_some() {
                        None
                    } else {
                        crate::admission::fixed_for::fixed_polling_count(
                            &statements[..index],
                            cond,
                            body,
                        )
                    };
                    let (body, _) = self.statements(body, &mut scope.clone(), returns, key)?;
                    let action = match (post, max_iterations, polling_count) {
                        (false, _, Some(max_iterations)) => Action::ClosedInductionLoop {
                            max_iterations,
                            max_updates: max_iterations,
                            inactive_tail: None,
                            setup: Vec::new(),
                            condition,
                            update: Vec::new(),
                            body,
                        },
                        (true, None, None) => Action::PostTestLoop { body, condition },
                        (post, max_iterations, _) => Action::BoundedLoop {
                            acquired_bound: self.evidence.call_site_bindings
                                .acquired_loop_bound(statement).cloned(),
                            max_iterations: max_iterations.unwrap_or(0),
                            setup: if post {
                                vec![Action::Scope { body: body.clone() }]
                            } else {
                                Vec::new()
                            },
                            condition,
                            update: Vec::new(),
                            body,
                        },
                    };
                    (action, false)
                }
                S::Switch {
                    selector,
                    cases,
                    default,
                    default_accepts_null,
                    fall_through,
                    ..
                } => {
                    let (domain, selector) = self.expression(selector, scope)?;
                    let enum_shape = match domain {
                        Domain::Integer | Domain::Text | Domain::NullableText => None,
                        Domain::Object(layout) => {
                            let class = &self.program.classes()[layout];
                            Some((class.full_name(), class.enum_members()?))
                        }
                        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1118:30", None, None),
                    };
                    let source_groups = simulator_parser::ast::SwitchFallThrough::ordered_groups(
                        fall_through.as_ref(), cases, default, *default_accepts_null,
                    );
                    let has_default = source_groups.iter().any(|(labels, _)| labels.is_none());
                    let exhaustive_enum = enum_shape.as_ref().is_some_and(|(_, members)| {
                        cases.iter().flat_map(|(labels, _)| labels)
                            .filter(|label| matches!(label, J::Ident(_))).count() == members.len()
                    });
                    let mut groups = Vec::with_capacity(source_groups.len());
                    let mut completion = Vec::with_capacity(source_groups.len());
                    let mut case_scope = scope.clone();
                    let mut locals = Vec::new();
                    for (index, (source_labels, body)) in source_groups.into_iter().enumerate() {
                        let mut labels = Vec::new();
                        let mut text_labels = Vec::new();
                        let mut reference_labels = Vec::new();
                        if source_labels.is_none() && *default_accepts_null {
                            if enum_shape.is_some() {
                                reference_labels.push(Node::Const(b::lit_null().admit(Ty::Ref)));
                            } else {
                                text_labels.push(b::lit_null().admit(Ty::Text));
                            }
                        }
                        for label in source_labels.unwrap_or_default() {
                            match (domain, label) {
                                (Domain::Integer, J::Lit(JavaLit::Int(n))) => {
                                    labels.push(i64::from(*n))
                                }
                                (Domain::Object(_), J::Ident(member)) => {
                                    let (owner, _) = enum_shape.as_ref().expect_invariant("an enum label has a checked selector");
                                    reference_labels.push(enum_member_reference(owner, member));
                                }
                                (Domain::Object(_), J::Lit(JavaLit::Null)) => {
                                    reference_labels.push(Node::Const(b::lit_null().admit(Ty::Ref)));
                                }
                                (Domain::Text | Domain::NullableText, J::Lit(JavaLit::Str(s))) => {
                                    text_labels.push(b::lit_str(s).admit(Ty::Text))
                                }
                                (Domain::Text | Domain::NullableText, J::Lit(JavaLit::Null)) => {
                                    text_labels.push(b::lit_null().admit(Ty::Text))
                                }
                                (
                                    Domain::Text | Domain::NullableText,
                                    J::Lit(JavaLit::StrUnits(s)),
                                ) => text_labels.push(b::text_units(s.clone()).admit(Ty::Text)),
                                _ => raise(PanicKind::Unexpected, format_args!(
                                    "admitted switch label matches the selector domain"
                                ), None, None),
                            }
                        }
                        // A top-level separator exits this dispatch, not the
                        // method. Nested breaks require an explicit region.
                        let (body, breaks) = match body.split_last() {
                            Some((S::SwitchBreak, before)) => (before, true),
                            _ => (body, false),
                        };
                        let (body, exits) = if fall_through.is_some() {
                            let mut group_scope = case_scope.clone();
                            let result = (self.statements_in_case(
                                body, &mut group_scope, returns, key, Some(&mut locals),
                            )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1114:42", None, None));
                            for statement in body {
                                if let S::VarDecl { name, .. } = statement {
                                    case_scope.insert(name.clone(), group_scope[name]);
                                }
                            }
                            result
                        } else {
                            self.statements(body, &mut scope.clone(), returns, key)?
                        };
                        let falls_through = !breaks
                            && fall_through
                                .as_ref()
                                .is_some_and(|flow| flow.continues[index]);
                        completion.push(exits && !Self::leaves_current_switch(&body));
                        groups.push(DispatchGroup {
                            labels,
                            text_labels,
                            reference_labels,
                            fallback: source_labels.is_none(),
                            falls_through,
                            body,
                        });
                    }
                    let mut next_exits = false;
                    let mut all_exit = has_default || exhaustive_enum;
                    for (group, exits) in groups.iter().zip(completion).rev() {
                        next_exits = exits || (group.falls_through && next_exits);
                        all_exit &= next_exits;
                    }
                    let dispatch = Action::Dispatch {
                        selector, groups, enum_selector: enum_shape.is_some(),
                    };
                    if locals.is_empty() {
                        (dispatch, all_exit)
                    } else {
                        locals.push(dispatch);
                        (Action::Scope { body: locals }, all_exit)
                    }
                }
                S::Block(body) => {
                    let (body, exits) = self.statements(body, &mut scope.clone(), returns, key)?;
                    (Action::Scope { body }, exits)
                }
                S::For { init: None, cond: None, update, body, .. } if update.is_empty() => {
                    let (body, exits) = self.statements(body, &mut scope.clone(), returns, key)?;
                    // Source admission proved that the body cannot return to its implicit test.
                    (
                        Action::BoundedLoop {
                            acquired_bound: None,
                            max_iterations: 1,
                            setup: Vec::new(),
                            condition: Self::constant(Domain::Bool, b::lit_bool(true)).1,
                            update: Vec::new(),
                            body,
                        },
                        exits,
                    )
                }
                S::For {
                    init,
                    cond,
                    update,
                    body, ..
                } if crate::admission::fixed_for::FixedFieldFor::from_header(
                    init.as_deref(),
                    cond.as_ref(),
                    crate::admission::fixed_for::single_update(update),
                    body,
                )
                .is_some() =>
                {
                    let proof = crate::admission::fixed_for::FixedFieldFor::from_header(
                        init.as_deref(),
                        cond.as_ref(),
                        crate::admission::fixed_for::single_update(update),
                        body,
                    )
                    .expect_invariant("fixed field loop proof was selected by the arm guard");
                    // Each source receiver remains the original field
                    // path. The alias check can use it because admission
                    // proved its links immutable over this loop.
                    let initial = self.expression(proof.initial_value, scope)?.1;
                    let condition_source = cond
                        .as_ref()
                        .expect_invariant("the fixed field loop proof checked the comparison");
                    let condition = self.expression(condition_source, scope)?.1;
                    let stride = Self::constant(
                        Domain::Integer,
                        b::lit_int(i64::try_from(proof.step).expect_invariant(
                            "the induction proof checked the signed stride",
                        )),
                    ).1;
                    let increment = |current| Node::Add {
                        left: Box::new(current),
                        right: Box::new(stride.clone()),
                    };
                    let (setup, update) = if proof.uses_this() {
                        let field = self.entry_field(proof.initial_target, scope)?;
                        let target = vec![field];
                        (
                            vec![Action::WriteState { target: target.clone(), value: initial }],
                            vec![Action::WriteState {
                                target: target.clone(),
                                value: increment(Node::ReadState { path: target }),
                            }],
                        )
                    } else {
                        let [start_root, test_root, update_root] = proof.receivers;
                        let start_receiver = self.expression(start_root, scope)?.1;
                        let update_receiver = self.expression(update_root, scope)?.1;
                        // The bound path is unchanged by the loop body. Let
                        // the initializer perform the first actual access.
                        let uses_one_slot = proof.uses_one_receiver_path()
                            && body.iter().all(|statement| {
                                matches!(statement, S::Assign { target: J::Ident(name), .. }
                                    if ({ normalizer_feedback::expect_condition(scope.contains_key(name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1232:40"); true }))
                            });
                        let mut setup = if uses_one_slot {
                            Vec::new()
                        } else {
                            let test_receiver = self.expression(test_root, scope)?.1;
                            if let Some(progress_root) = proof.progress_receiver() {
                                let progress_receiver = self.expression(progress_root, scope)?.1;
                                vec![
                                    Action::RequirePrivateAlias {
                                        references: vec![start_receiver.clone(), update_receiver.clone()],
                                    },
                                    Action::RequirePrivateAlias {
                                        references: vec![test_receiver, progress_receiver],
                                    },
                                ]
                            } else {
                                vec![Action::RequirePrivateAlias {
                                    references: vec![start_receiver.clone(), test_receiver, update_receiver.clone()],
                                }]
                            }
                        };
                        setup.push(Action::StoreObjectField {
                            object: start_receiver,
                            field: proof.field.into(),
                            value: initial,
                        });
                        let update = vec![Action::StoreObjectField {
                            object: update_receiver.clone(),
                            field: proof.field.into(),
                            value: increment(Node::ObjectField {
                                object: Box::new(update_receiver),
                                field: proof.field.into(),
                                returns: Ty::Integer,
                            }),
                        }];
                        (setup, update)
                    };
                    let (body, _) = self.statements(body, &mut scope.clone(), returns, key)?;
                    let action = if let Some(count) = proof.count {
                        Action::BoundedLoop {
                            acquired_bound: None,
                            max_iterations: loop_carrier_capacity(count, "trip count", key),
                            setup, condition, update, body,
                        }
                    } else {
                        let (max_iterations, max_updates) =
                            self.evidence.call_site_bindings.field_progress_limits(statement)?;
                        Action::ClosedInductionLoop {
                            max_iterations, max_updates, inactive_tail: None,
                            setup, condition, update, body,
                        }
                    };
                    (action, false)
                }
                S::For { .. }
                    if crate::admission::fixed_for::RepeatedLocalWrite::from_for(statement).is_some() =>
                {
                    let proof = crate::admission::fixed_for::RepeatedLocalWrite::from_for(statement)?;
                    let start = Box::new(Self::constant(Domain::Integer, b::lit_int(proof.initial)).1);
                    let bound = Box::new(Node::Var { name: proof.bound.into() });
                    let condition = if proof.ascending {
                        Node::Lt { left: start, right: bound }
                    } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1352:28", None, None) };
                    let (body, _) = (self.statements(
                        std::slice::from_ref(proof.store), &mut scope.clone(), returns, key,
                    )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1296:37", None, None));
                    (Action::Guarded {
                        condition: Node::And {
                            left: Box::new(condition),
                            right: Box::new(Node::Var { name: proof.flag.into() }),
                        },
                        body,
                    }, false)
                }
                S::For { .. }
                    if crate::admission::fixed_for::RectangularCounter::from_for(statement)
                        .is_some() =>
                {
                    let proof =
                        crate::admission::fixed_for::RectangularCounter::from_for(statement)
                            .expect_invariant(
                                "rectangular loop proof was selected by the arm guard",
                            );
                    if scope.get(proof.target) != Some(&Domain::Integer) { raise(PanicKind::Unexpected, "coverage blind spot: java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1071:24", None, None) }
                    let bounds = proof
                        .bounds
                        .iter()
                        .map(|(name, inclusive)| {
                            (scope.get(*name) == Some(&Domain::Integer)).then_some((
                                Node::Var {
                                    name: (*name).into(),
                                },
                                *inclusive,
                            ))
                        })
                        .collect::<Option<Vec<_>>>()?;
                    let initial = Box::new(Node::Var {
                        name: proof.target.into(),
                    });
                    (
                        Action::AssignLocal {
                            name: proof.target.into(),
                            value: Node::RectangularCount {
                                initial,
                                increment: proof.increment,
                                bounds,
                            },
                        },
                        false,
                    )
                }
                S::ForEach {
                    var_name,
                    iterable,
                    body,
                    ..
                } => {
                    let (Domain::Array | Domain::NonIntArray(_), array) = self.expression(iterable, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1409:114", None, None) };
                    let step = if let Some((total, offset)) = crate::admission::array_sum(var_name, body)
                        .filter(|(total, _)| scope.get(*total) == Some(&Domain::Integer))
                    {
                        Action::AssignLocal {
                            name: total.into(),
                            value: Node::SumAcquiredIntegerArray {
                                array: Box::new(array),
                                initial: Box::new(Node::Var { name: total.into() }),
                                offset,
                            },
                        }
                    } else {
                        let mut lexical = scope.clone();
                        lexical.insert(var_name.clone(), Domain::Integer);
                        let (body, _) = self.statements(body, &mut lexical, returns, key)?;
                        Action::ForEachIntegerArray { array, item: var_name.clone(), body }
                    };
                    (step, false)
                }
                S::For {
                    init,
                    cond,
                    update,
                    body, ..
                } if crate::admission::fixed_for::BoundedControlFor::from_header(
                    init.as_deref(),
                    cond.as_ref(),
                    crate::admission::fixed_for::single_update(update),
                    body,
                )
                .is_some() =>
                {
                    let proof = crate::admission::fixed_for::BoundedControlFor::from_header(
                        init.as_deref(),
                        cond.as_ref(),
                        crate::admission::fixed_for::single_update(update),
                        body,
                    )
                    .expect_invariant("bounded control loop proof was selected by the arm guard");
                    let mut lexical = scope.clone();
                    let setup = (self
                        .statements(
                            std::slice::from_ref(proof.initial_declaration),
                            &mut lexical,
                            returns,
                            key,
                        )).unwrap_or_else(|| raise(PanicKind::Unexpected, "coverage blind spot: java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1159:1", None, None))
                        .0;
                    let condition = if let Some(condition) = cond {
                        self.expression(condition, &lexical)?.1
                    } else {
                        Self::constant(Domain::Bool, b::lit_bool(true)).1
                    };
                    let update = vec![Action::AssignLocal {
                        name: proof.counter.into(),
                        value: Node::Add {
                            left: Box::new(Node::Var {
                                name: proof.counter.into(),
                            }),
                            right: Box::new(
                                Self::constant(
                                    Domain::Integer,
                                    b::lit_int(i64::try_from(proof.step).expect_invariant(
                                        "the induction proof checked the signed stride",
                                    )),
                                )
                                .1,
                            ),
                        },
                    }];
                    let inactive_tail = match proof.inactive_tail {
                        Some((_, guard)) => Some(self.expression(guard, &lexical)?.1),
                        None => None,
                    };
                    let (body, _) = self.statements(body, &mut lexical, returns, key)?;
                    (
                        Action::ClosedInductionLoop {
                            max_iterations: proof.candidate_limit,
                            max_updates: proof.max_updates,
                            inactive_tail,
                            setup,
                            condition,
                            update,
                            body,
                        },
                        false,
                    )
                }
                S::For { .. }
                    if self.evidence.call_site_bindings.uses_strided_local_count(statement) =>
                {
                    let proof = crate::admission::fixed_for::StridedLocalCount::from_for(statement)
                        .expect_invariant("the arm recognizes a pure strided local count");
                    let variable = |name: &str| Box::new(Node::Var { name: name.into() });
                    let integer = |value| {
                        Box::new(Self::constant(Domain::Integer, b::lit_int(value)).1)
                    };
                    let stop_or_empty = Node::Or {
                        left: variable(proof.stop),
                        right: Box::new(Node::Le {
                            left: variable(proof.upper),
                            right: integer(0),
                        }),
                    };
                    let trips = Node::IntegerQuotient {
                        left: Box::new(Node::Add {
                            left: variable(proof.upper),
                            right: integer(proof.step - 1),
                        }),
                        right: integer(proof.step),
                        remainder: false,
                        zero_exception: "java.lang.ArithmeticException".into(),
                    };
                    (
                        Action::AssignLocal {
                            name: proof.target.into(),
                            value: Node::If {
                                cond: Box::new(stop_or_empty),
                                then: variable(proof.target),
                                otherwise: Box::new(Node::Add {
                                    left: variable(proof.target),
                                    right: Box::new(trips),
                                }),
                            },
                        },
                        false,
                    )
                }
                S::For { init: Some(init), cond: Some(cond), body, .. }
                    if self.evidence.call_site_bindings.acquired_loop_bound(statement).is_some() =>
                {
                    let bound = self.evidence.call_site_bindings.acquired_loop_bound(statement)?
                        .clone();
                    let mut lexical = scope.clone();
                    let (setup, _) = (self.statements(
                        std::slice::from_ref(init.as_ref()), &mut lexical, returns, key,
                    )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1445:38", None, None));
                    let (_, condition) = self.expression(cond, &lexical)?;
                    let (body, _) = self.statements(body, &mut lexical, returns, key)?;
                    let update = vec![Action::AssignLocal {
                        name: bound.counter.clone(),
                        value: Node::Add {
                            left: Box::new(Node::Var { name: bound.counter.clone() }),
                            right: Box::new(Self::constant(Domain::Integer, b::lit_int(bound.step)).1),
                        },
                    }];
                    (Action::BoundedLoop {
                        max_iterations: 0,
                        acquired_bound: Some(bound),
                        setup, condition, body, update,
                    }, false)
                }
                S::For {
                    init,
                    cond,
                    update,
                    body, ..
                } => {
                    use crate::admission::fixed_for::FixedFor;
                    let header =
                        FixedFor::from_updates(init.as_deref(), cond.as_ref(), update)?;
                    let count = loop_carrier_capacity(header.count, "trip count", key);
                    let mut lexical = scope.clone();
                    let domain = if header.assigns_outer {
                        *lexical.get(header.counter)?
                    } else {
                        Domain::Integer
                    };
                    let setup = if header.assigns_outer {
                        let (_, _, initial) = crate::admission::fixed_for::assignment_init(init.as_deref()?)?;
                        vec![Action::AssignLocal {
                            name: header.counter.into(),
                            value: self.destination_expression(initial, &lexical, domain)?,
                        }]
                    } else {
                        let proved_init = init
                            .as_deref()
                            .expect_invariant("the fixed loop proof checked the initializer");
                        let init = match proved_init {
                            S::Block(init) => init.as_slice(),
                            declaration => std::slice::from_ref(declaration),
                        };
                        self.statements(init, &mut lexical, returns, key)?.0
                    };
                    // The proved ordered comparison lowers to a Boolean or refuses.
                    let condition_source = cond
                        .as_ref()
                        .expect_invariant("the proved loop has a comparison");
                    let condition = self.expression(condition_source, &lexical)?.1;
                    let stride = Self::constant(
                        Domain::Integer,
                        b::lit_int(i64::try_from(header.step).expect_invariant(
                            "the induction proof checked the signed stride",
                        )),
                    );
                    let left = Box::new(Node::Var { name: header.counter.into() });
                    let right = Box::new(Self::assignment(self.program, stride, domain)?);
                    let value = if domain == Domain::NativeDecimal {
                        Node::ExactDecimalBinary { operator: ExactDecimalOperator::Add, left, right }
                    } else {
                        Node::Add { left, right }
                    };
                    let ordered_update = update.len() > 1;
                    let update = if ordered_update {
                        let updates = update.iter().map(|expression| match expression {
                            J::Assign { target, value, is_compound } => S::Assign {
                                target: target.as_ref().clone(),
                                value: value.as_ref().clone(),
                                is_compound: *is_compound,
                            },
                            expression => S::ExprStmt(expression.clone()),
                        }).collect::<Vec<_>>();
                        self.statements(&updates, &mut lexical.clone(), returns, key)?.0
                    } else {
                        vec![Action::AssignLocal { name: header.counter.into(), value }]
                    };
                    let farthest = Self::forward_counter_writes(
                        body, header.counter, header.step, None, header.last_active_bound,
                    );
                    let has_transfer = Self::leaves_current_loop(body);
                    let (body, _) = self.statements(body, &mut lexical, returns, key)?;
                    let writes_counter = count != 0 && Self::assigns_slot(&body, header.counter);
                    if writes_counter && ({ normalizer_feedback::expect_condition(domain == Domain::NativeDecimal, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1581:42"); false }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1581:74", None, None) }
                    if writes_counter
                        && !farthest.is_some_and(|bound| header.completes_update_without_wrap(bound))
                    {
                        // A lone selector write runs once on each continuing
                        // iteration. Its exact stride can skip the last value
                        // allowed by the comparison's interval.
                        let mut writes = body.iter().filter(|step| {
                            Self::assigns_slot(std::slice::from_ref(*step), header.counter)
                        });
                        if let (Some(Action::Dispatch { selector: Node::UpdateIntegerLocal { .. }, .. }), None) =
                            (writes.next(), writes.next())
                        {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "coverage blind spot: c4771e051:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1533:42",
                                None,
                                None,
                            );
                        }
                        return self.refuse("NORM-LOOP", "a source write to the induction slot invalidates the finite iteration proof");
                    }
                    let loop_action = if ordered_update || writes_counter || has_transfer {
                        // A body write or transfer can end each path at a
                        // different point. Keep each completed frame.
                        Action::ClosedInductionLoop {
                            max_iterations: count,
                            max_updates: count,
                            inactive_tail: None,
                            setup,
                            condition,
                            update,
                            body,
                        }
                    } else {
                        Action::BoundedLoop {
                            acquired_bound: None,
                            max_iterations: count,
                            setup,
                            condition,
                            update,
                            body,
                        }
                    };
                    (loop_action, false)
                }
                S::Try {
                    resource,
                    body,
                    catches,
                    finally_block,
                } => {
                    let mut lexical = scope.clone();
                    let resource_plan = if let Some(r) = resource.as_deref() {
                        let (binding, close, setup) = if let S::ExprStmt(J::Ident(name)) = r {
                            let close = self.evidence.call_site_bindings.resource_reference_close(r)?;
                            (name.as_str(), close.to_owned(), Vec::new())
                        } else {
                            let (binding, close) = crate::admission::closed_resource_binding(self.program, r)?;
                            let setup = self.statements(
                                std::slice::from_ref(r), &mut lexical, returns, key,
                            ).unwrap_or_else(|| normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "coverage blind spot: c4771e051:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1581:1",
                                None,
                                None,
                            )).0;
                            (binding, close, setup)
                        };
                        let Domain::Object(layout) = lexical.get(binding).copied()? else {
                            normalizer_feedback::unreachable!(
                                "resource setup binds the same concrete class it constructs"
                            );
                        };
                        let (owner, _) = close.rsplit_once('.')?;
                        let method = crate::admission::method_for_key(self.program.find_class(owner)?, &close)?;
                        let args = vec![Node::Var { name: binding.into() }];
                        let release = if method.is_native() {
                            Node::UnavailableCall {
                                location: self.entry_locator.into(),
                                target: close,
                                returns: Ty::Unit,
                                operands: args,
                                check_object_receiver: true,
                            }
                        } else {
                            let (function, _) = self.lower_receiver_callable(ReceiverLayout::Object(layout), &close)?;
                            Node::InvokeObject { function, args }
                        };
                        let ignore = catches
                            .iter()
                            .filter(|c| !crate::admission::rethrows_caught_value(c))
                            .flat_map(|c| c.exception_classes().iter())
                            .map(|name| self.evidence.exception_bindings.get(key)?.get(name))
                            .collect::<Option<Vec<_>>>()?;
                        let known = self
                            .evidence
                            .exception_parents
                            .keys()
                            .cloned()
                            .chain(crate::admission::builtin_exception_names().map(str::to_owned))
                            .filter(|class| {
                                ignore.iter().any(|parent| {
                                    crate::admission::subtype(
                                        class,
                                        parent,
                                        &self.evidence.exception_parents,
                                    )
                                })
                            })
                            .collect();
                        let present = Node::ReferencePresent {
                            value: Box::new(Node::Var { name: binding.into() }),
                        };
                        Some((setup, present, release, known))
                    } else {
                        None
                    };
                    let (mut protected, mut exits) =
                        self.statements(body, &mut lexical, returns, key)?;
                    if let Some((setup, present, release, ignored_primary)) = resource_plan {
                        protected = vec![Action::ResourceScope {
                            setup,
                            body: protected,
                            present,
                            release,
                            ignored_primary,
                        }];
                    }
                    if !catches.is_empty() {
                        let mut handlers = Vec::with_capacity(catches.len());
                        for catch in catches {
                            let declared = catch
                                .exception_classes()
                                .iter()
                                .map(|name| self.evidence.exception_bindings.get(key)?.get(name))
                                .collect::<Option<Vec<_>>>()?;
                            let hierarchy = &self.evidence.exception_parents;
                            let classes = hierarchy
                                .keys()
                                .cloned()
                                .chain(
                                    crate::admission::builtin_exception_names().map(str::to_owned),
                                )
                                .chain(declared.iter().map(|name| (*name).clone()))
                                .filter(|name| {
                                    declared.iter().any(|caught| {
                                        crate::admission::subtype(name, caught, hierarchy)
                                    })
                                })
                                .collect::<BTreeSet<_>>()
                                .into_iter()
                                .collect();
                            let mut lexical = scope.clone();
                            lexical.remove(catch.var_name());
                            let binding = if self.evidence.call_site_bindings.reads_catch_object(catch) {
                                let ty = JavaType::Class((*declared.first()?).clone());
                                let name = catch.var_name().to_owned();
                                lexical.insert(name.clone(), self.local_domain(&ty)?);
                                Some(name)
                            } else {
                                None
                            };
                            let (steps, terminates) =
                                self.statements(catch.body(), &mut lexical, returns, key)?;
                            handlers.push(HandlerArm {
                                classes,
                                binding,
                                body: steps,
                            });
                            exits &= terminates;
                        }
                        protected = vec![Action::Handle {
                            body: protected,
                            handlers,
                        }];
                    }
                    if let Some(cleanup) = finally_block {
                        let (cleanup, cleanup_exit) =
                            self.statements(cleanup, &mut scope.clone(), returns, key)?;
                        (Action::Unwind { protected, cleanup }, exits || cleanup_exit)
                    } else {
                        // The parser requires a resource, a catch, or finally.
                        // Without finally, ResourceScope or Handle wraps the suite above.
                        let [handle] = protected.try_into().expect_invariant(
                            "try without finally has one checked resource or catch carrier",
                        );
                        (handle, exits)
                    }
                }
                S::Throw(_) if self.evidence.call_site_bindings.rethrow_depth(statement).is_some() => {
                    let enclosing_handlers = self.evidence.call_site_bindings.rethrow_depth(statement)?;
                    (Action::Rethrow { enclosing_handlers }, true)
                }
                S::Throw(expression) if self.evidence.call_site_bindings.throws_object(statement) => {
                    let (_, value) = self.expression(expression, scope)?;
                    (Action::ThrowObject { value }, true)
                }
                S::Throw(expression) => {
                    let (class, payload, cause) = if let Some((class, message)) =
                        crate::admission::native_throw_source(self.program, expression)
                    {
                        let fresh_cause = message.and_then(|value| {
                            crate::admission::builtin_text_failure(self.program, &class)?;
                            crate::admission::empty_native_failure_cause(self.program, value)
                        });
                        if let Some(nominal) = fresh_cause {
                            // Throwable(Throwable) uses the acquired cause's
                            // toString. This checked native, message-free
                            // allocation has the inherited class-name text.
                            let payload = Self::constant(Domain::Text, b::lit_str(nominal)).1;
                            let cause = Node::NewObject {
                                nominal: nominal.to_owned(),
                                fields: Default::default(),
                                initializers: Vec::new(),
                            };
                            (class, Some(payload), Some(cause))
                        } else {
                            let payload = match message {
                                None => None,
                                Some(value) => Some(self.destination_expression(value, scope, Domain::NullableText).unwrap_or_else(|| raise(PanicKind::Unexpected, "coverage blind spot: java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1417:1", None, None))),
                            };
                            (class, payload, None)
                        }
                    } else if matches!(expression, J::Lit(JavaLit::Null)) {
                        ("java.lang.NullPointerException".into(), None, None)
                    } else {
                        let raw = crate::admission::type_only_throw_name(statement)?;
                        (self.evidence.exception_bindings.get(key)?.get(raw)?.clone(), None, None)
                    };
                    (Action::Throw { class, payload, cause }, true)
                }
                S::If {
                    cond,
                    then_block,
                    else_block,
                } if cond.leading_type_pattern().is_some() => {
                    let pattern = cond
                        .leading_type_pattern()
                        .expect_invariant("the type pattern was selected by the arm guard");
                    {
                        normalizer_feedback::expect_condition(
                            scope.contains_key(pattern.name),
                            false,
                            "unobserved condition R124",
                        );
                    }
                    let (domain, operand) = self.expression(pattern.operand, scope)?;
                    let captured = self.fresh_scoped_slot("pattern");
                    let target = self.local_domain(pattern.target)?;
                    let value = Box::new(Node::Var {
                        name: captured.clone(),
                    });
                    let (test, projection) = if target == Domain::Text {
                        if !matches!(
                            domain,
                            Domain::WideValue
                                | Domain::KnownWideReference
                                | Domain::Text
                                | Domain::NullableText
                                | Domain::NullReference
                        ) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1827:27", None, None) }
                        (
                            Node::WideTextTest {
                                value: value.clone(),
                            },
                            Node::WideTextProjection { value },
                        )
                    } else {
                        let accepted = self.nominal_test_targets(pattern.target)?;
                        (
                            Node::NominalTypeTest {
                                value: value.clone(),
                                accepted: accepted.clone(),
                            },
                            Node::NominalTypeProjection { value, accepted },
                        )
                    };
                    steps.push(Action::Let {
                        name: captured.clone(),
                        value: operand,
                    });
                    let mut matching = scope.clone();
                    matching.insert(pattern.name.into(), target);
                    let condition = if pattern.guards.is_empty() {
                        test
                    } else {
                        let rejected = Self::constant(Domain::Bool, b::lit_bool(false)).1;
                        let mut guards = Vec::with_capacity(pattern.guards.len());
                        for &(guard, required) in &pattern.guards {
                            let value =
                                self.destination_expression(guard, &matching, Domain::Bool)?;
                            guards.push(if required { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1860:53", None, None) } else {
                                Node::Not {
                                    value: Box::new(value),
                                }
                            });
                        }
                        let mut matched = guards
                            .pop()
                            .expect_invariant("a guarded pattern has a Boolean operand");
                        for guard in guards.into_iter().rev() { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1871:63", None, None) }
                        Node::If {
                            cond: Box::new(test),
                            then: Box::new(Node::LetValue {
                                name: pattern.name.into(),
                                initializer: Box::new(projection.clone()),
                                body: Box::new(matched),
                                returns: Ty::Bool,
                            }),
                            otherwise: Box::new(rejected),
                        }
                    };
                    let no_block = else_block.as_deref().unwrap_or_default();
                    let ((mut yes, yes_exit), (mut no, no_exit)) = if pattern.matched_when_true {
                        (
                            self.statements(then_block, &mut matching, returns, key)?,
                            self.statements(no_block, &mut scope.clone(), returns, key)?,
                        )
                    } else {
                        (
                            self.statements(then_block, &mut scope.clone(), returns, key)?,
                            self.statements(no_block, &mut matching, returns, key)?,
                        )
                    };
                    let narrowed = Action::Let {
                        name: pattern.name.into(),
                        value: projection,
                    };
                    if pattern.matched_when_true {
                        yes.insert(0, narrowed);
                    } else {
                        no.insert(0, narrowed);
                    }
                    let condition = if pattern.matched_when_true {
                        condition
                    } else {
                        Node::Not {
                            value: Box::new(condition),
                        }
                    };
                    let export = if S::pattern_in_continuation(
                        pattern.matched_when_true,
                        then_block,
                        else_block.as_deref(),
                    ) {
                        scope.insert(pattern.name.into(), target);
                        Some((pattern.name.into(), pattern.matched_when_true))
                    } else {
                        None
                    };
                    (
                        Action::PatternBranch {
                            condition,
                            yes,
                            no,
                            export,
                        },
                        yes_exit && no_exit,
                    )
                }
                S::If {
                    cond,
                    then_block,
                    else_block,
                } => {
                    let (Domain::Bool, condition) = self.primitive_expression(cond, scope)? else { raise(PanicKind::Unexpected, "unobserved path R125", None, None) };
                    let (yes, yes_exit) =
                        self.statements(then_block, &mut scope.clone(), returns, key)?;
                    let (no, no_exit) = (self.statements(
                        else_block.as_deref().unwrap_or_default(),
                        &mut scope.clone(),
                        returns,
                        key,
                    )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1870:41", None, None));
                    (Action::Branch { condition, yes, no }, yes_exit && no_exit)
                }
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1953:22", None, None),
            };
            steps.push(step);
            exits = terminal;
        }
        Some((steps, exits))
    }

    pub(super) fn update_integer_slot(
        scope: &Scope,
        name: &str,
        op: U,
        storage: Option<normalizer_ir::carrier::NarrowIntegerStorage>,
    ) -> Option<Node> {
        (scope.get(name) == Some(&Domain::Integer)).then(|| Node::UpdateIntegerLocal {
            name: name.into(),
            delta: if matches!(op, U::PreInc | U::PostInc) {
                1
            } else {
                -1
            },
            yields_new: matches!(op, U::PreInc | U::PreDec),
            storage,
        })
    }

    fn leaves_current_switch(steps: &[Action]) -> bool {
        steps.iter().any(|step| match step {
            Action::LeaveRegion {
                target: normalizer_ir::executable::RegionExit::Switch,
            } => true,
            Action::Scope { body } | Action::PostTestLoop { body, .. } => {
                Self::leaves_current_switch(body)
            }
            Action::Branch { yes, no, .. } => {
                Self::leaves_current_switch(yes) || Self::leaves_current_switch(no)
            }
            Action::Handle { body, handlers } => {
                Self::leaves_current_switch(body)
                    || handlers
                        .iter()
                        .any(|handler| Self::leaves_current_switch(&handler.body))
            }
            Action::Unwind { protected, cleanup } => {
                Self::leaves_current_switch(protected) || Self::leaves_current_switch(cleanup)
            }
            _ => false,
        })
    }

    fn leaves_current_loop(body: &[S]) -> bool {
        body.iter().any(|statement| match statement {
            S::ScopedLoopBreak | S::ScopedLoopContinue => true,
            S::Block(body) => Self::leaves_current_loop(body),
            S::If { then_block, else_block, .. } => {
                Self::leaves_current_loop(then_block)
                    || Self::leaves_current_loop(else_block.as_deref().unwrap_or_default())
            }
            S::Switch { cases, default, .. } => {
                ({ normalizer_feedback::expect_condition(cases.iter().any(|(_, body)| Self::leaves_current_loop(body)), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:2012:17"); false })
                    || Self::leaves_current_loop(default)
            }
            S::Try { body, catches, finally_block, .. } => {
                Self::leaves_current_loop(body)
                    || ({ normalizer_feedback::expect_condition(catches.iter().any(|handler| Self::leaves_current_loop(handler.body())), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:2017:24"); false })
                    || Self::leaves_current_loop(finally_block.as_deref().unwrap_or_default())
            }
            _ => false,
        })
    }

    pub(super) fn assigns_slot(steps: &[Action], name: &str) -> bool {
        Self::any_slot_assignment(steps, Some(name))
    }

    fn any_slot_assignment(steps: &[Action], slot: Option<&str>) -> bool {
        let assigns = |body: &[Action]| Self::any_slot_assignment(body, slot);
        steps.iter().any(|step| match step {
            Action::AssignLocal { name, .. }
            | Action::Discard {
                value: Node::UpdateIntegerLocal { name, .. },
            } => slot.is_none_or(|slot| slot == name),

            Action::ChooseRecordMember { binding, .. } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:2037:59", None, None),
            Action::ChooseIntegerMember { binding, .. } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:2038:60", None, None),
            Action::WriteSql { statement } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:2039:47", None, None),
            Action::ProjectEagerIntegerField { binding, .. } => {
                raise(PanicKind::Unexpected, "coverage blind spot: java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1626:1", None, None)
            }
            Action::CheckedRelation { query, .. } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:2043:54", None, None),
            Action::ProjectedUnionCount { binding, .. } => { raise(PanicKind::Unexpected, "coverage blind spot: java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:1629:1", None, None) },
            Action::LocalDecimal { operation } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:2045:51", None, None),
            Action::LocalRange { range, fresh } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:2046:52", None, None) }
            Action::Scope { body } | Action::PostTestLoop { body, .. } | Action::ForEachIntegerArray { body, .. } => assigns(body),
            Action::Branch { yes, no, .. } | Action::PatternBranch { yes, no, .. } => {
                assigns(yes) || assigns(no)
            }
            Action::Dispatch { selector, groups, .. } => {
                matches!(selector, Node::UpdateIntegerLocal {name,..}
                if slot.is_none_or(|slot|slot==name))
                    || groups.iter().any(|group| assigns(&group.body))
            }
            Action::ClosedInductionLoop { setup, update, body, .. }
            | Action::BoundedLoop { setup, update, body, .. } => ({ let condition = assigns(setup); if !condition { normalizer_feedback::expect_condition((assigns(update)), false, "unobserved condition R130"); } condition }) || assigns(body),
            Action::ResourceScope { setup, body, .. } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/statement_to_ir.rs:2060:58", None, None) }
            Action::Unwind { protected, cleanup } => { normalizer_feedback::expect_condition((assigns(protected)), false, "unobserved condition R132"); assigns(cleanup) },
            Action::Handle { body, handlers } => {
                assigns(body) || handlers.iter().any(|handler| assigns(&handler.body))
            }
            _ => false,
        })
    }
}
