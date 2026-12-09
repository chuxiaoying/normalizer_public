//! Composition of typed local queries with the current Java/action frame.
//! A view binds projected row fields. Later clauses substitute those values
//! into the shared relation algebra, preserving the original table source.
use super::*;
use math::domains::relation::{AcquiredTable, BaseOrigin, TableSource};
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_ir::local::relation::{
    Clause, IntegerBound, Op, Operation, Query, RowLayout, RowOperation, Scalar,
};
use normalizer_ir::local::{UnionColumn, UnionColumnType};

fn physical_union_type(ty: UnionColumnType) -> &'static str {
    match ty {
        UnionColumnType::Number => "number",
        UnionColumnType::Text => "text",
        UnionColumnType::Bool => "bool",
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Rows {
    input: RelationExpr,
    fields: BTreeMap<String, Value>,
    ordering: Vec<Expr>,
}

impl Rows {
    fn dense_sequence_length(&self) -> Option<Expr> {
        let RelationExpr::Base {
            name,
            origin: BaseOrigin::Sequence,
            ..
        } = &self.input
        else {
            return None;
        };
        Some(super::source_arrays::borrowed_array_length(name))
    }

    pub(super) fn length_expr(&self) -> Expr {
        self.dense_sequence_length()
            .unwrap_or_else(|| r::relation_sum(self.input.clone(), b::lit_int(1)))
    }
}

/// A Java local can choose between already acquired row sets. The
/// selection stores their identities and leaves both query layouts intact.
#[derive(Clone, PartialEq)]
pub(super) enum AcquiredRows {
    Bound(Box<Rows>),
    Choice {
        condition: Expr,
        yes: Box<AcquiredRows>,
        no: Box<AcquiredRows>,
    },
}

impl AcquiredRows {
    pub(super) fn select(condition: Expr, yes: Self, no: Self) -> Self {
        if yes == no {
            return yes;
        }
        Self::Choice {
            condition,
            yes: Box::new(yes),
            no: Box::new(no),
        }
    }

    pub(super) fn length_expr(&self) -> Expr {
        match self {
            Self::Bound(rows) => rows.length_expr(),
            Self::Choice { condition, yes, no } => b::case_when(
                vec![(condition.clone(), yes.length_expr())],
                no.length_expr(),
            ),
        }
    }
}

/// A selected row has already passed the same ordering admission as FIRST.
pub(super) struct OrderedRows {
    input: RelationExpr,
    fields: BTreeMap<String, Value>,
    first_key: Expr,
    remaining_keys: Vec<Expr>,
    index: Option<Expr>,
}

#[derive(Default)]
pub(super) struct Relations {
    pub(super) tables: BTreeMap<String, BTreeMap<String, String>>,
    pub(super) first_rows: BTreeMap<i64, OrderedRows>,
    pub(super) acquired_lengths: std::collections::HashSet<Expr>,
}

/// Here the producer has proved a closed exact-integer sum with the
/// zero default. Admit that sum into AC only with ordinary already-bound
/// exact integer inputs/literals in the initializer; other expressions
/// retain their scope and the conservative generic math behavior.
fn add_closed_integer_sum(initial: Expr, sum: Expr, integer_input: impl Fn(&str) -> bool) -> Expr {
    fn terms(value: &Expr, out: &mut Vec<Expr>, integer_input: &impl Fn(&str) -> bool) -> bool {
        if let Some((BinOpKind::Add, left, right)) = value.as_binop() {
            return terms(left, out, integer_input) && terms(right, out, integer_input);
        }
        let admitted = matches!(
            value.as_lit(),
            Some(math::Lit::Int(_) | math::Lit::BigInt(_))
        ) || (match value.as_sym_var() {
            Some(SymVarOrigin::Parameter {
                name,
                primitive_type,
            }) => {
                // Integer parameter symbols come from a validated entry
                // parameter or one of its declared scalar fields.
                normalizer_feedback::assert_eq_invariant!(
                    primitive_type,
                    "integer",
                    "integer sum needs integer inputs"
                );
                normalizer_feedback::assert_invariant!(
                    integer_input(name),
                    "integer input must be declared"
                );
                true
            }
            _ => false,
        });
        if admitted && value != &b::lit_int(0) {
            out.push(value.clone());
        }
        admitted
    }
    let mut addends = vec![sum.clone()];
    if !terms(&initial, &mut addends, &integer_input) {
        return b::add(initial, sum);
    }
    addends.sort_by_cached_key(|term| math::canonical_order_key(term, &math::DefaultSortContext));
    addends
        .into_iter()
        .reduce(b::add)
        .expect_invariant("closed sum is present")
}

pub(super) fn scalar_binary(op: Op) -> fn(Expr, Expr) -> Expr {
    match op {
        Op::Add => b::add,
        Op::Sub => b::sub,
        Op::Mul => b::mul,
        Op::Eq => b::eq,
        Op::Ne => b::ne,
        Op::Lt => b::lt,
        Op::Le => b::le,
        Op::Gt => b::gt,
        Op::Ge => b::ge,
    }
}

fn filter_proves_nonnull(filter: &Expr, value: &Expr) -> bool {
    let mut present = false;
    filter.for_each_conjunct(|term| {
        present |= matches!(term.as_binop(), Some((BinOpKind::Ne, left, right))
            if (left == value && ({ normalizer_feedback::expect_condition(right.is_null(), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:142:34"); true })) || (({ normalizer_feedback::expect_condition(right == value, false, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:142:55"); false }) && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:142:73", None, None)));
    });
    present
}

fn projection_may_observe_sql_unknown(projection: &Expr, rows: &RelationExpr) -> bool {
    projection.may_observe_sql_unknown_with(|value| {
        let mut source = rows;
        while let RelationExpr::Select { predicate, input } = source {
            if filter_proves_nonnull(predicate, value) {
                return true;
            }
            source = input;
        }
        false
    })
}

/// Resolve a row value only in the physical table that owns it.
fn owned_column_domain<'a>(
    columns: &'a BTreeMap<String, String>,
    table: &str,
    (owner, column): (&str, &str),
) -> Option<&'a str> {
    // Physical row fields are created under their source table, and local
    // projections retain that source. Each caller has already selected the
    // matching base binding; a different Rows value cannot escape as a scalar.
    normalizer_feedback::assert_eq_invariant!(
        owner,
        table,
        "physical column keeps its source binding"
    );
    columns.get(column).map(String::as_str)
}

type TableColumns = BTreeMap<String, String>;

/// Java locals supply a declared shape in addition to the inferred row.
/// Adapter actions have no Java local declaration; their already typed rows
/// carry field names and domains directly.
fn query_row_matches(
    fields: &BTreeMap<String, Value>,
    declared: Option<&BTreeMap<String, Ty>>,
) -> bool {
    declared.is_none_or(|types| {
        types.len() == fields.len()
            && fields
                .iter()
                .all(|(name, value)| types.get(name) == Some(&value.ty()))
    })
}

/// This is specifically a physical-table proof, not a claim about every
/// finite relation that can be counted.
fn closed_count_table<'a>(
    relation: &'a RelationExpr,
    tables: &'a BTreeMap<String, TableColumns>,
) -> Option<(&'a str, &'a TableColumns, Vec<&'a Expr>)> {
    let mut predicates = Vec::new();
    let mut base = relation;
    while let RelationExpr::Select { predicate, input } = base {
        predicates.push(predicate);
        base = input;
    }
    let RelationExpr::Base {
        name,
        alias,
        origin: BaseOrigin::Table(_),
    } = base
    else {
        return None;
    };
    let columns = tables.get(name).filter(|_| name == alias)?;
    Some((name.as_str(), columns, predicates))
}

fn guarded_query_locals<'a>(query: &'a Query, env: &Env) -> Vec<&'a str> {
    fn reads<'a>(
        scalar: &'a Scalar,
        alias: &str,
        row_locals: &std::collections::BTreeSet<&str>,
        locals: &mut Vec<&'a str>,
    ) {
        match scalar {
            Scalar::Path(path) => {
                if let [name] = path.as_slice() {
                    if name != alias
                        && !row_locals.contains(name.as_str())
                        && !locals.contains(&name.as_str())
                    {
                        locals.push(name);
                    }
                }
            }
            Scalar::Binary(_, left, right) => {
                reads(left, alias, row_locals, locals);
                reads(right, alias, row_locals, locals);
            }
            _ => {}
        }
    }

    let Operation::OnRows(operation) = &query.operation else {
        return vec![];
    };
    // Resolve a selection of scalar inputs only for rows already acquired.
    // A fresh physical read must stay one observation at its source location.
    if !matches!(
        env.get(&query.source),
        Some(Value::Sequence { .. } | Value::Rows(_))
    ) {
        return vec![];
    }
    let mut locals = Vec::new();
    let mut row_locals = std::collections::BTreeSet::new();
    for clause in &query.clauses {
        let mut read = |scalar| reads(scalar, &query.alias, &row_locals, &mut locals);
        match clause {
            Clause::Where(scalar) => read(scalar),
            Clause::Let(name, scalar) => {
                read(scalar);
                row_locals.insert(name.as_str());
            }
            Clause::Order(keys) => keys.iter().for_each(&mut read),
        }
    }
    let mut read = |scalar| reads(scalar, &query.alias, &row_locals, &mut locals);
    match operation {
        RowOperation::Project(fields) => fields.iter().for_each(|(_, scalar)| read(scalar)),
        RowOperation::Sum(scalar) | RowOperation::CountProjection { value: scalar, .. } => {
            read(scalar)
        }
        RowOperation::FirstValue { value, fallback } => {
            read(value);
            reads(
                fallback,
                "",
                &std::collections::BTreeSet::new(),
                &mut locals,
            );
        }
        _ => {}
    }
    locals
}

impl<'a> Engine<'a> {
    /// Lookup only a vector already acquired from this very port occurrence,
    /// independent of any local name later bound to it. Type evidence from
    /// another port with an equal record layout does not apply.
    fn acquired_vector_port<'b>(&'b self, value: &Expr, guard: &Expr) -> Option<&'b str> {
        let path = self.normal_path(guard.clone());
        self.realtime_effects
            .events()
            .iter()
            .rev()
            .find_map(|event| {
                let realtime_state::EffectOperation::Port {
                    id,
                    receipt,
                    completion,
                    ..
                } = &event.operation
                else {
                    return None;
                };
                if !matches!(completion.returns, Ty::Vector(_)) {
                    return None;
                }
                let response = receipt.response();
                let is_value = completion.is_normal_value(value, response);
                if !is_value {
                    return None;
                }
                let available = b::and(event.guard.clone(), completion.normal_condition(response));
                b::path_implies(&path, &math::normalize(available)).then_some(id.as_str())
            })
    }

    /// Only declared base tables filtered by closed, typed expressions in the
    /// current source frame are admitted. An already acquired input field
    /// must resolve through its declared path; raw E/T values stay outside
    /// this proof.
    fn closed_count_source(&self, relation: &RelationExpr) -> bool {
        let Some((name, columns, predicates)) =
            closed_count_table(relation, &self.source_relations.tables)
        else {
            return false;
        };
        fn closed(expr: &Expr, table: &str, columns: &TableColumns, entry: &Engine<'_>) -> bool {
            if let Some(literal) = expr.as_lit() {
                return match literal {
                    math::Lit::Int(_)
                    | math::Lit::Bool(_)
                    | math::Lit::Str(_)
                    | math::Lit::InternedText(_)
                    | math::Lit::Null => true,
                    // Undefined is not a relational literal and is not SQL NULL.
                    math::Lit::Undefined => normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN business_relation:362:45:362:50:L",
                        None,
                        None,
                    ),
                    math::Lit::BigInt(_) | math::Lit::StrUnits(_) => {
                        raise(Unexpected, "unobserved path R530", None, None)
                    }
                };
            }
            if let Some(row) = expr.as_row_value() {
                return row
                    .split_once('.')
                    .and_then(|qualified| owned_column_domain(columns, table, qualified))
                    .is_some();
            }
            if let Some(SymVarOrigin::Parameter {
                name,
                primitive_type,
            }) = expr.as_sym_var()
            {
                return entry.declared_relation_input(name, primitive_type);
            }
            if let Some((op, left, right)) = expr.as_binop() {
                return match op {
                    BinOpKind::And
                    | BinOpKind::Or
                    | BinOpKind::Eq
                    | BinOpKind::Ne
                    | BinOpKind::Lt
                    | BinOpKind::Le
                    | BinOpKind::Gt
                    | BinOpKind::Ge
                    | BinOpKind::Add
                    | BinOpKind::Sub
                    | BinOpKind::Mul => {
                        closed(left, table, columns, entry) && closed(right, table, columns, entry)
                    }
                };
            }
            false
        }
        predicates
            .into_iter()
            .all(|p| closed(p, name, columns, self))
    }

    pub(super) fn declared_relation_input(&self, name: &str, primitive_type: &str) -> bool {
        self.entry_context.ir_relation_input(name, primitive_type)
    }

    fn acquire_sql_snapshot(&mut self, sources: BTreeSet<String>, path: &Expr) -> u64 {
        use super::realtime_state::{Acquisition, EffectOperation};
        let guard = self.normal_path(path.clone());
        let after: Vec<_> = self
            .realtime_effects
            .events()
            .iter()
            .filter_map(|event| {
                let EffectOperation::Sql { statement, receipt } = &event.operation else {
                    return None;
                };
                // A prior failure can guard the read without modifying its view.
                // Only writes to one of this snapshot's tables belong in after.
                if !sources.contains(statement.table()) {
                    return None;
                }
                let success = b::not(math::domains::completion::is_throw(
                    receipt.response().clone(),
                    statement.exception(),
                ));
                let when = math::normalize(b::and(event.guard.clone(), success));
                if math::normalize(b::and(guard.clone(), when.clone())).as_bool() == Some(false) {
                    return None;
                }
                let dominant = b::path_implies(&guard, &when);
                let relative = if dominant { b::lit_bool(true) } else { when };
                Some((receipt.binding_id(), relative))
            })
            .collect();
        // Every execution binds the observation before simplifying its
        // result. Only the final publisher may elide a redundant label.
        let id = self.fresh_binding();
        self.realtime_effects
            .acquire(guard, Acquisition::Sql { sources, after }, id);
        id
    }

    fn table_rows(
        &mut self,
        query: &Query,
        layout: &RowLayout,
        fields: &[(String, Scalar)],
        env: &Env,
        path: &Expr,
    ) -> Result<Rows> {
        let types = &layout.fields;
        let nullable_fields = &layout.nullable_text;
        let mut nullable_columns = std::collections::BTreeSet::new();
        let mut columns = BTreeMap::new();
        let mut declare = |path: &Scalar, ty: Ty| -> Result<()> {
            if let Scalar::Path(parts) = path {
                if let [root, column] = parts.as_slice() {
                    if root == &query.alias {
                        if let Some(old) = columns.insert(column.clone(), ty.clone()) {
                            need(old == ty, "incompatible column declarations")?;
                        }
                    }
                }
            }
            Ok(())
        };
        for (name, expr) in fields {
            if let Scalar::Path(path) = expr {
                if let [alias, column] = path.as_slice() {
                    if alias == &query.alias && nullable_fields.contains(name.as_str()) {
                        nullable_columns.insert(column.clone());
                    }
                }
            }
            declare(
                expr,
                types
                    .get(name)
                    .ok_or_else(|| fail("unknown projected row field"))?
                    .clone(),
            )?;
        }
        for clause in &query.clauses {
            if let Clause::Where(Scalar::Binary(_, a, b)) = clause {
                for (subject, evidence) in [(&**a, &**b), (&**b, &**a)] {
                    let ty = match evidence {
                        Scalar::Text(_) => Some(Ty::Text),
                        Scalar::Integer(_) => Some(Ty::Integer),
                        Scalar::Bool(_) => Some(Ty::Bool),
                        Scalar::Path(path) if path.len() == 1 => env.get(&path[0]).map(Value::ty),
                        _ => None,
                    };
                    if let Some(ty) = ty {
                        declare(subject, ty)?;
                    }
                }
            }
        }
        let table = self
            .source_relations
            .tables
            .entry(query.source.clone())
            .or_default();
        let mut typed_columns = Vec::with_capacity(columns.len());
        for (name, ty) in columns {
            let business_type =
                super::business_sql::column_type(&ty, nullable_columns.contains(&name))
                    .ok_or_else(|| fail("unsupported table column type"))?;
            super::business_sql::register_column(
                table,
                &query.source,
                &name,
                business_type,
                super::business_sql::ColumnEvidence::Declaration,
            )?;
            typed_columns.push((name, ty, business_type));
        }
        let snapshot = self.acquire_sql_snapshot(BTreeSet::from([query.source.clone()]), path);
        let table = TableSource {
            name: query.source.clone(),
            snapshot: Some(snapshot),
        };
        let input = RelationExpr::Base {
            name: table.name.clone(),
            alias: table.name.clone(),
            origin: BaseOrigin::Table(snapshot),
        };
        Ok(Rows {
            input,
            fields: typed_columns
                .into_iter()
                .map(|(name, ty, business_type)| {
                    let value =
                        b::sql_column(&query.source, table.clone(), 0, &name, business_type);
                    (name, Value::Term(ty, value))
                })
                .collect(),
            ordering: vec![],
        })
    }

    fn apply_row_clauses(
        &self,
        mut rows: Rows,
        alias: &str,
        clauses: &[Clause],
        locals: &mut Env,
        where_type_error: &'static str,
        path: &Expr,
    ) -> Result<Rows> {
        let filters = self.row_filters(
            alias,
            clauses,
            &rows.fields,
            locals,
            &mut rows.ordering,
            where_type_error,
            path,
        )?;
        for filter in filters {
            rows.input = RelationExpr::select(filter, rows.input);
        }
        Ok(rows)
    }

    fn row_filters(
        &self,
        alias: &str,
        clauses: &[Clause],
        fields: &BTreeMap<String, Value>,
        locals: &mut Env,
        ordering: &mut Vec<Expr>,
        where_type_error: &'static str,
        path: &Expr,
    ) -> Result<Vec<Expr>> {
        let mut filters = Vec::new();
        let mut row_locals = std::collections::BTreeSet::new();
        for clause in clauses {
            match clause {
                Clause::Where(expr) => {
                    let val = self.query_value(expr, alias, fields, locals, path)?;
                    need(val.ty() == Ty::Bool, where_type_error)?;
                    filters.push(val.scalar()?);
                }
                Clause::Let(name, expr) => {
                    need(
                        name != alias && row_locals.insert(name.as_str()),
                        "duplicate local query binding",
                    )?;
                    locals.insert(
                        name.clone(),
                        self.query_value(expr, alias, fields, locals, path)?,
                    );
                }
                Clause::Order(keys) => {
                    need(ordering.is_empty(), "multiple order clauses")?;
                    *ordering = keys
                        .iter()
                        .map(|key| {
                            let value = self.query_value(key, alias, fields, locals, path)?;
                            need(
                                matches!(value.ty(), Ty::Integer | Ty::Decimal),
                                "ordered query requires numeric sort keys",
                            )?;
                            value.scalar()
                        })
                        .collect::<Result<_>>()?;
                }
            }
        }
        Ok(filters)
    }

    fn nested_row_sum(
        &self,
        input: RelationExpr,
        item: Expr,
        alias: &str,
        clauses: &[Clause],
        value: &Scalar,
        outer_locals: &Env,
        path: &Expr,
    ) -> Result<Expr> {
        let fields = BTreeMap::from([(String::new(), Value::Term(Ty::Integer, item))]);
        let rows = Rows {
            input,
            fields,
            ordering: vec![],
        };
        let mut locals = outer_locals.clone();
        let rows = self.apply_row_clauses(
            rows,
            alias,
            clauses,
            &mut locals,
            "inner where requires bool",
            path,
        )?;
        let value = self.query_value(value, alias, &rows.fields, &locals, path)?;
        need(value.ty() == Ty::Integer, "sum requires exact integers")?;
        Ok(r::relation_sum(rows.input, value.scalar()?))
    }

    // Each slot holds the already evaluated row reference. Even two slots
    // containing the same reference each contribute a group to the sum.
    fn sum_local_integer_matrix(
        &mut self,
        reference: &Expr,
        alias: &str,
        clauses: &[Clause],
        value: &Scalar,
        locals: &Env,
        path: &Expr,
    ) -> Result<Value> {
        let Some(identity) = reference.as_heap_ref() else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:646:59", None, None)
        };
        let rows = self
            .local_array_elements
            .get(&identity)
            .ok_or_else(|| fail("unknown local integer matrix reference"))?
            .clone();
        let whole_row = clauses.is_empty()
            && matches!(value, Scalar::Path(parts) if ({ if parts.as_slice() == [alias] { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN business_relation:672:55:672:82:F", None, None) } }));
        let mut total = b::lit_int(0);
        for row in rows {
            let active = self.normal_path(path.clone());
            if active.as_bool() == Some(false) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:669:48", None, None)
            }
            self.budget();
            if matches!(&row, Value::Term(Ty::Ref, null) if normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:643:61", None, None))
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:673:77", None, None)
            }
            let sum = if whole_row {
                self.sum_acquired_integer_array(row, b::lit_int(0), 0, active)?
                    .scalar()?
            } else {
                self.sum_filtered_integer_array(row, alias, clauses, value, locals, active)?
            };
            total = b::add(total, sum);
        }
        Ok(Value::Term(
            Ty::Integer,
            self.normalize_execution_value(total),
        ))
    }

    fn sum_filtered_integer_array(
        &mut self,
        row: Value,
        alias: &str,
        clauses: &[Clause],
        value: &Scalar,
        locals: &Env,
        path: Expr,
    ) -> Result<Expr> {
        let length = row
            .materialized_array_length()
            .and_then(|length| length.as_lit()?.as_integer())
            .and_then(|length| u64::try_from(length).ok())
            .ok_or_else(|| fail("filtered nested sum needs a local row of known length"))?;
        let mut total = b::lit_int(0);
        for index in 0..length {
            self.budget();
            let index = Value::Term(Ty::Integer, b::lit_integer(index));
            let item =
                self.read_integer_array(row.clone(), index, path.clone(), "nested sum row")?;
            let fields = BTreeMap::from([(String::new(), item)]);
            let mut bindings = locals.clone();
            let mut ordering = Vec::new();
            let included = self
                .row_filters(
                    alias,
                    clauses,
                    &fields,
                    &mut bindings,
                    &mut ordering,
                    "inner where requires bool",
                    &path,
                )?
                .into_iter()
                .reduce(b::and)
                .unwrap_or_else(|| b::lit_bool(true));
            let included = self.condition_under_path(included, &path);
            if included.as_bool() == Some(false) {
                continue;
            }
            let active = self.normal_path(b::and(path.clone(), included.clone()));
            let projected = self.query_value(value, alias, &fields, &bindings, &active)?;
            need(projected.ty() == Ty::Integer, "sum requires exact integers")?;
            let sum = b::case_when(vec![(included, projected.scalar()?)], b::lit_int(0));
            total = self.normalize_execution_value(b::add(total, sum));
        }
        Ok(total)
    }

    // Scalar relation expressions read already-bound values. The enclosing
    // operation owns acquisition paths, exceptions, and effects.
    fn query_value(
        &self,
        scalar: &Scalar,
        alias: &str,
        fields: &BTreeMap<String, Value>,
        locals: &Env,
        active: &Expr,
    ) -> Result<Value> {
        match scalar {
            Scalar::IntegerBound(bound @ (IntegerBound::Min | IntegerBound::Max), args) => {
                let [left, right] = args.as_slice() else {
                    normalizer_feedback::unreachable!("bound extrema have two parsed operands")
                };
                let left = self.query_value(left, alias, fields, locals, active)?;
                let right = self.query_value(right, alias, fields, locals, active)?;
                need(
                    left.ty() == Ty::Integer && right.ty() == Ty::Integer,
                    "relation extrema require two exact integer operands",
                )?;
                let (left, right) = (left.scalar()?, right.scalar()?);
                let order = self.execution_order(left.has_heap_ref() || right.has_heap_ref());
                let extremum = math::case_orientation::integer_extremum(
                    left,
                    right,
                    *bound == IntegerBound::Min,
                );
                // Exact integers are already acquired in this row scope.
                // SQL UNKNOWN cannot establish an exhaustive complement.
                let ordered = extremum.as_total_case_when().and_then(|(arms, fallback)| {
                    let [(guard, selected)] = arms else {
                        return None;
                    };
                    if guard.may_observe_sql_unknown() {
                        return None;
                    }
                    math::case_orientation::ordered_number_selection(
                        guard, selected, fallback, &order,
                    )
                });
                Ok(Value::Term(Ty::Integer, ordered.unwrap_or(extremum)))
            }
            Scalar::IntegerBound(IntegerBound::Length, args) => {
                let [sequence] = args.as_slice() else {
                    normalizer_feedback::unreachable!("length has one parsed operand")
                };
                let value = self.query_value(sequence, alias, fields, locals, active)?;
                Ok(Value::Term(
                    Ty::Integer,
                    super::source_arrays::proved_sequence_length(&value, active)?,
                ))
            }
            Scalar::Indexed { .. } => Err(fail("indices require an integer range")),
            Scalar::Bool(value) => Ok(Value::Term(Ty::Bool, b::lit_bool(*value))),
            Scalar::Text(text) => Ok(Value::Term(Ty::Text, b::lit_str(text))),
            Scalar::Integer(n) => Ok(Value::Term(Ty::Integer, b::lit_integer(n.clone()))),
            Scalar::Path(path) => {
                let mut parts = path.iter();
                let root = parts.next().ok_or_else(|| fail("empty row path"))?;
                let mut value = if root == alias && path.len() == 1 && fields.contains_key("") {
                    fields[""].clone()
                } else if root == alias {
                    fields
                        .get(parts.next().ok_or_else(|| fail("expected a row field"))?)
                        .cloned()
                        .ok_or_else(|| {
                            fail(format!("unknown projected field {}", path.join(".")))
                        })?
                } else {
                    if let Some(value) = locals.get(&path.join(".")) {
                        return Ok(value.clone());
                    }
                    locals.get(root).cloned().ok_or_else(|| {
                        if locals.keys().any(|slot| {
                            slot.strip_prefix(root)
                                .is_some_and(|rest| rest.starts_with('.'))
                        }) {
                            fail(format!("unknown projected field {}", path.join(".")))
                        } else {
                            fail(format!("undeclared query input {root}"))
                        }
                    })?
                };
                for member in parts {
                    value = match value {
                        Value::Term(Ty::Ref, reference) => {
                            self.read_query_field(&reference, member, active)?
                        }
                        _ => values::field(value, member)?,
                    };
                }
                Ok(value)
            }
            Scalar::NullPredicate {
                owner,
                column,
                negated,
            } => {
                let value = fields
                    .get(column)
                    .filter(|_| owner == alias)
                    .ok_or_else(|| fail("SQL NULL predicate requires a bound row column"))?
                    .scalar()
                    .map_err(|_| {
                        fail(format!(
                            "SQL NULL predicate requires a scalar table column: {owner}.{column}"
                        ))
                    })?;
                (need(
                    value.as_row_value().is_some(),
                    "SQL NULL predicate requires a table column",
                )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/business_relation.rs:476:1", None, None));
                let op = if *negated { b::ne } else { b::eq };
                Ok(Value::Term(Ty::Bool, op(value, b::lit_null())))
            }
            Scalar::Binary(op, left_source, right_source) => {
                let left = self.query_value(left_source, alias, fields, locals, active)?;
                let right = self.query_value(right_source, alias, fields, locals, active)?;
                let (lhs, rhs) = (left.ty(), right.ty());
                for (domain, source) in
                    [(&lhs, left_source.as_ref()), (&rhs, right_source.as_ref())]
                {
                    if matches!(domain, Ty::Union(types) if ({ if types.contains(&Ty::Undefined) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN business_relation:857:61:857:91:F", None, None) } }))
                    {
                        if let Scalar::Path(path) = source {
                            return Err(fail(format!("query operand {} may be undefined; narrow its value before the relation operation", path.join("."))));
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB business_relation:810:32:810:50:F",
                                None,
                                None,
                            )
                        }
                    }
                }
                let numeric = |ty: &Ty| matches!(ty, Ty::Integer | Ty::Decimal);
                let both_numeric = numeric(&lhs) && numeric(&rhs);
                need(lhs == rhs || both_numeric, "incompatible query operands")?;
                need(
                    matches!(op, Op::Eq | Op::Ne) || both_numeric,
                    "expected an exact numeric query operand",
                )?;
                let dense = both_numeric && (lhs == Ty::Decimal || rhs == Ty::Decimal);
                let t = if matches!(op, Op::Add | Op::Sub | Op::Mul) {
                    if dense {
                        Ty::Decimal
                    } else {
                        Ty::Integer
                    }
                } else {
                    Ty::Bool
                };
                let (left, right) = (left.scalar()?, right.scalar()?);
                let value = if dense {
                    use math::domains::decimal::Operator as D;
                    math::domains::decimal::binary(
                        match op {
                            Op::Add => D::Add,
                            Op::Sub => D::Sub,
                            Op::Mul => D::Mul,
                            Op::Eq => D::Eq,
                            Op::Ne => D::Ne,
                            Op::Lt => D::Lt,
                            Op::Le => D::Le,
                            Op::Gt => D::Gt,
                            Op::Ge => D::Ge,
                        },
                        left,
                        right,
                    )
                } else {
                    scalar_binary(*op)(left, right)
                };
                Ok(Value::Term(t, math::normalize(value)))
            }
        }
    }

    // Resolve input identities before evaluating a relation operation. A
    // second selected input is resolved under the first input's active arm.
    fn with_acquired_row_inputs(
        &mut self,
        sources: &[&str],
        env: &Env,
        path: &Expr,
        evaluate: &impl Fn(&mut Self, &Env, &Expr) -> Result<Value>,
    ) -> Result<Value> {
        let selected = sources.iter().find_map(|&name| match env.get(name) {
            Some(Value::Rows(AcquiredRows::Choice { condition, yes, no })) => {
                Some((name, condition, yes.as_ref(), no.as_ref()))
            }
            _ => None,
        });
        let Some((name, condition, yes, no)) = selected else {
            return evaluate(self, env, path);
        };
        self.with_row_choice(condition, path, &mut |engine, taken, active| {
            let mut local = env.clone();
            let source = if taken { yes } else { no };
            local.insert(name.to_owned(), Value::Rows(source.clone()));
            engine.with_acquired_row_inputs(sources, &local, active, evaluate)
        })
    }

    fn with_row_choice(
        &mut self,
        condition: &Expr,
        path: &Expr,
        observe: &mut impl FnMut(&mut Self, bool, &Expr) -> Result<Value>,
    ) -> Result<Value> {
        self.budget();
        let condition = self.condition_under_path(condition.clone(), path);
        let active_path =
            |guard| self.normalize_execution_value(self.normal_path(b::and(path.clone(), guard)));
        let yes = active_path(condition.clone());
        let no = active_path(b::not(condition.clone()));
        if yes.as_bool() == Some(false) {
            return observe(self, false, &no);
        }
        if no.as_bool() == Some(false) {
            return observe(self, true, &yes);
        }
        let yes = observe(self, true, &yes)?;
        let no = observe(self, false, &no)?;
        self.choose(condition, yes, no)
    }

    fn with_guarded_query_locals(
        &mut self,
        names: &[&str],
        env: &Env,
        path: &Expr,
        evaluate: &impl Fn(&mut Self, &Env, &Expr) -> Result<Value>,
    ) -> Result<Value> {
        let selected = names.iter().find_map(|&name| {
            let Value::Term(ty, value) = env.get(name)? else {
                return None;
            };
            let (arms, fallback) = value.as_total_case_when()?;
            let ((condition, yes), rest) = arms.split_first()?;
            // Only an available, two-valued guard can select the query
            // branch before any of its operands are read.
            (({ normalizer_feedback::expect_condition(!condition.may_observe_sql_unknown(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:890:14"); true })
                && ({ normalizer_feedback::expect_condition(!self.scalar_needs_acquisition_guard(condition, path), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:891:20"); true })
                && self.scalar_needs_acquisition_guard(value, path))
            .then_some((name, ty, condition, yes, rest, fallback))
        });
        let Some((name, ty, condition, yes, rest, fallback)) = selected else {
            return evaluate(self, env, path);
        };
        let no = if rest.is_empty() {
            fallback.clone()
        } else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:900:16", None, None)
        };
        self.with_row_choice(condition, path, &mut |engine, taken, active| {
            let mut local = env.clone();
            let value = if taken { yes } else { &no };
            local.insert(name.to_owned(), Value::Term(ty.clone(), value.clone()));
            engine.with_guarded_query_locals(names, &local, active, evaluate)
        })
    }

    pub(super) fn projected_union_count(
        &mut self,
        first: &UnionColumn,
        remaining: &[UnionColumn],
        env: &Env,
        path: &Expr,
    ) -> Result<Value> {
        let mut physical = BTreeSet::new();
        let mut sources = Vec::new();
        for column in std::iter::once(first).chain(remaining) {
            if let Some(ty) = column.declared_type {
                let table = self
                    .source_relations
                    .tables
                    .entry(column.source.clone())
                    .or_default();
                super::business_sql::register_column(
                    table,
                    &column.source,
                    &column.field,
                    physical_union_type(ty),
                    super::business_sql::ColumnEvidence::Declaration,
                )?;
                physical.insert(column.source.clone());
            } else {
                sources.push(column.source.as_str());
            }
        }
        // Physical branches in this directive share a single read. Resolving
        // an already acquired local choice must not repeat that observation.
        let snapshot = (!physical.is_empty()).then(|| self.acquire_sql_snapshot(physical, path));
        self.with_acquired_row_inputs(&sources, env, path, &|engine, local, _| {
            engine.projected_union_value(first, remaining, local, snapshot)
        })
    }

    fn projected_record_input(
        &self,
        item: &Ty,
        input: &Expr,
        field: &str,
    ) -> Result<(r::ProjectedColumn, &'static str)> {
        let Ty::Record(fields) = item else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:933:44", None, None)
        };
        let name = math::domains::composite::input_name(input)
            .ok_or_else(|| fail("projected union requires an acquired entry record sequence"))?;
        let alias = "row";
        let path = format!("{alias}.{field}");
        let (value, domain) = match fields.get(field) {
            Some(Ty::Integer) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:941:34", None, None),
            Some(Ty::Decimal) => (b::acquired_decimal_row(path), "number"),
            Some(Ty::Text) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:943:31", None, None),
            Some(Ty::Bool) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:944:31", None, None),
            _ => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:945:18", None, None) }
        };
        {
            if !(self
                .entry_context
                .has_record_array_field(name, field, domain))
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:894:9", "projected union requires a nonnull scalar projection"), None, None);
            }
        };
        Ok((
            r::ProjectedColumn {
                name: name.to_owned(),
                alias: alias.to_owned(),
                origin: BaseOrigin::Sequence,
                value,
                filters: Vec::new(),
            },
            domain,
        ))
    }

    fn projected_union_value(
        &self,
        first: &UnionColumn,
        remaining: &[UnionColumn],
        env: &Env,
        snapshot: Option<u64>,
    ) -> Result<Value> {
        let projection = |column: &UnionColumn| -> Result<(r::ProjectedColumn, &str)> {
            let UnionColumn {
                source,
                field,
                declared_type,
            } = column;
            if let Some(ty) = declared_type {
                let domain = physical_union_type(*ty);
                let snapshot = snapshot
                    .expect_invariant("physical UNION branches share an acquired table snapshot");
                let table = TableSource {
                    name: source.clone(),
                    snapshot: Some(snapshot),
                };
                return Ok((
                    r::ProjectedColumn {
                        name: source.clone(),
                        alias: source.clone(),
                        origin: BaseOrigin::Table(snapshot),
                        value: b::sql_column(source, table, 0, field, domain),
                        filters: Vec::new(),
                    },
                    domain,
                ));
            }
            let acquired = env.get(source);
            if let Some(Value::Term(Ty::Vector(item), value)) = acquired {
                return self.projected_record_input(item, value, field);
            }
            let Some(Value::Rows(AcquiredRows::Bound(rows))) = acquired else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:979:82", None, None)
            };
            let mut input = &rows.input;
            let mut filters = Vec::new();
            while let RelationExpr::Select {
                predicate,
                input: inner,
            } = input
            {
                filters.push(predicate.clone());
                input = inner;
            }
            let RelationExpr::Base {
                name,
                alias,
                origin,
            } = input
            else {
                normalizer_feedback::unreachable!("projected union needs bound table rows")
            };
            let Some(Value::Term(ty, expression)) = rows.fields.get(field) else {
                return Err(fail(format!(
                    "projected union requires a declared scalar field: {source}.{field}"
                )));
            };
            let domain = super::business_sql::column_type(ty, false)
                .ok_or_else(|| fail("projected union requires a business scalar projection"))?;
            let requires_presence = expression.may_observe_sql_unknown()
                || ({
                    normalizer_feedback::expect_condition(expression.text_row_nullable() == Some(true), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1003:24");
                    false
                })
                || expression
                    .as_sym_var()
                    .is_some_and(|input| input.primitive_type() == "text?");
            let present = !requires_presence
                || filters
                    .iter()
                    .any(|filter| filter_proves_nonnull(filter, expression));
            {
                if !(({
                    normalizer_feedback::expect_condition(present, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1008:21");
                    true
                }) && ({
                    normalizer_feedback::expect_condition(!expression.is_null(), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:945:217");
                    true
                })) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:948:17", "projected union requires a nonnull scalar projection"), None, None);
                }
            };
            Ok((
                r::ProjectedColumn {
                    name: name.clone(),
                    alias: alias.clone(),
                    origin: *origin,
                    value: expression.clone(),
                    filters,
                },
                domain,
            ))
        };
        let (first, ty) = projection(first)?;
        let remaining = remaining
            .iter()
            .map(|branch| {
                let (column, declared) = projection(branch)?;
                need(
                    declared == ty,
                    "projected union branches must have the same scalar type",
                )?;
                Ok(column)
            })
            .collect::<Result<Vec<_>>>()?;
        let count = r::relation_count(RelationExpr::projected_union(first, remaining));
        Ok(Value::Term(Ty::Integer, count))
    }

    pub(super) fn eager_integer_field(
        &mut self,
        name: &str,
        link: &str,
        leaf: &str,
        optional: bool,
        path: Expr,
    ) -> Value {
        if !optional && path.as_bool() == Some(true) {
            // A completed full native projection has one position per
            // original row. Do not extend this proof to partial acquisition.
            self.source_relations
                .acquired_lengths
                .insert(math::normalize(
                    super::source_arrays::borrowed_array_length(name),
                ));
        }
        if optional {
            let base = RelationExpr::base(name, "r");
            let missing = b::eq(b::row_value(format!("r.{link}")), b::lit_null());
            let exceptional = r::relation_exists(RelationExpr::select(missing, base));
            self.throw_source_on_path(b::and(path, exceptional), "java.lang.NullPointerException");
        }
        let reference = super::source_arrays::ConcreteLocalArray::Projection {
            source: name.to_owned(),
            field: format!("{link}.{leaf}"),
            identity: self.heap.new_path_object().id(),
        };
        Value::LocalIntArray(super::source_arrays::LocalIntArray::Concrete(reference))
    }

    pub(super) fn execute_query(
        &mut self,
        query: &Query,
        env: &mut Env,
        guard: &Expr,
    ) -> Result<()> {
        self.execute_bound_query(query, None, None, None, env, guard)
    }

    pub(super) fn execute_bound_query(
        &mut self,
        query: &Query,
        layout: Option<&RowLayout>,
        source_layout: Option<&RowLayout>,
        first_destination: Option<normalizer_ir::local::relation::ScalarFirstDestination>,
        env: &mut Env,
        guard: &Expr,
    ) -> Result<()> {
        let mut sources = vec![query.source.as_str()];
        if let Operation::JoinCount { source, .. } = &query.operation {
            sources.push(source);
        }
        let scalar_locals = guarded_query_locals(query, env);
        let value =
            self.with_acquired_row_inputs(&sources, env, guard, &|engine, local, active| {
                engine.with_guarded_query_locals(
                    &scalar_locals,
                    local,
                    active,
                    &|engine, local, active| {
                        engine.evaluate_query(
                            query,
                            layout,
                            source_layout,
                            first_destination,
                            local,
                            active,
                        )
                    },
                )
            })?;
        if self.preserve_exited_slots(&self.realtime_completion) && env.contains_key(&query.binding)
        {
            return self.assign_local_value(env, &query.binding, value);
        }
        env.insert(query.binding.clone(), value);
        Ok(())
    }

    fn typed_vector_rows(&self, vector: &Value, guard: &Expr) -> Result<Rows> {
        let ty = vector.ty();
        let Ty::Vector(item) = &ty else {
            return Err(fail("expected a row vector"));
        };
        let acquired = vector.scalar()?;
        // A vector binds one canonical row slot; source aliases
        // resolve paths but must not escape into PERS. Do not
        // shadow a public input or a declared state name.
        let scalar = matches!(item.as_ref(), Ty::Integer | Ty::Decimal);
        let mut alias = String::from(if scalar { "value" } else { "row" });
        while self.entry_context.parameters.contains_key(&alias)
            || self.entry_context.environment.contains_key(&alias)
        {
            alias.push('_');
        }
        let fields = match item.as_ref() {
            kind @ (Ty::Integer | Ty::Decimal) => {
                let element = if *kind == Ty::Integer {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1442:63", None, None)
                } else {
                    b::acquired_decimal_row(&alias)
                };
                BTreeMap::from([(String::new(), Value::Term(kind.clone(), element))])
            }
            Ty::Record(fields) => {
                let port = fields
                    .values()
                    .any(|ty| *ty == Ty::Text)
                    .then(|| self.acquired_vector_port(&acquired, guard))
                    .flatten();
                fields
                    .iter()
                    .map(|(name, kind)| {
                        let path = format!("{alias}.{name}");
                        let domain = (kind == &Ty::Text)
                            .then(|| {
                                self.entry_context
                                    .external_vector_field_domain(port?, &ty, name)
                            })
                            .flatten();
                        let field = match kind {
                            Ty::Integer => normalizer_feedback::unreachable!(
                                "an admitted external record vector has no integer field"
                            ),
                            Ty::Decimal => b::acquired_decimal_row(path),
                            Ty::Text if domain == Some("text?") => b::acquired_text_row(path, true),
                            Ty::Text if domain == Some("text") => b::acquired_text_row(path, false),
                            _ => b::row_value(path),
                        };
                        (name.clone(), Value::Term(kind.clone(), field))
                    })
                    .collect()
            }
            _ => {
                return Err(fail(
                    "row vector element requires named fields or a numeric scalar",
                ));
            }
        };
        Ok(Rows {
            input: RelationExpr::vector(acquired, &alias),
            fields,
            ordering: vec![],
        })
    }

    fn evaluate_query(
        &mut self,
        query: &Query,
        checked_layout: Option<&RowLayout>,
        source_layout: Option<&RowLayout>,
        first_destination: Option<normalizer_ir::local::relation::ScalarFirstDestination>,
        env: &Env,
        guard: &Expr,
    ) -> Result<Value> {
        if let Some(Value::Sequence { name, null, .. }) = env.get(&query.source) {
            need(
                b::path_implies(guard, &math::normalize(b::not(null.clone()))),
                "local relation needs an acquired non-null source array",
            )?;
            need(!self.source_array_may_have_writes(name, guard),
                "use a supported source post-write traversal; local query cannot read a mutated array yet")?;
        }
        let operation = match &query.operation {
            Operation::FirstArray { offset, fallback } => {
                let fallback = || -> Result<Value> {
                    let value = self.query_value(fallback, "", &BTreeMap::new(), env, guard)?;
                    need(
                        value.ty() == Ty::Integer,
                        "scalar first requires a numeric fallback",
                    )?;
                    Ok(value)
                };
                let index = b::lit_integer(offset.clone());
                if let Some(Value::LocalIntArray(array)) = env.get(&query.source) {
                    return self.first_owned_integer_array(
                        array,
                        &index,
                        None,
                        &fallback()?,
                        guard.clone(),
                    );
                }
                let Some(Value::Sequence {
                    item: Ty::Integer,
                    name,
                    ..
                }) = env.get(&query.source)
                else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1142:22", None, None)
                };
                let relation = RelationExpr::base(name, "value");
                let default = fallback()?;
                let length = r::relation_count(relation.clone());
                let none = if offset.bits() == 0 {
                    b::eq(length, index.clone())
                } else {
                    b::le(length, index.clone())
                };
                let nth = if offset.bits() == 0 {
                    r::relation_first_value(
                        relation,
                        b::acquired_integer_row("value"),
                        b::lit_null(),
                    )
                } else {
                    r::relation_nth_value(relation, index)
                };
                let value = math::normalize(b::case_when(vec![(none, default.scalar()?)], nth));
                return Ok(Value::Term(Ty::Integer, value));
            }
            Operation::NestedSum {
                alias,
                clauses,
                value,
            } => {
                let mut locals = env.clone();
                locals.remove(&query.alias);
                // Sort keys are checked in their own scope. Reordering the
                // resulting exact summands cannot change the sum.
                let mut ordering = Vec::new();
                let filters = (self.row_filters(
                    &query.alias, &query.clauses, &BTreeMap::new(), &mut locals, &mut ordering,
                    "outer where requires bool", guard,
                )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1108:31", None, None));
                let summed = match env.get(&query.source) {
                    Some(Value::Sequence {
                        item: Ty::Seq(element),
                        name,
                        ..
                    }) if ({
                        normalizer_feedback::expect_condition(**element == Ty::Integer, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1180:83");
                        true
                    }) =>
                    {
                        let fresh = |prefix: &str| {
                            let mut name = prefix.to_owned();
                            while env.contains_key(&name)
                                || self.source_relations.tables.contains_key(&name)
                            {
                                name.push('_');
                            }
                            name
                        };
                        let group = fresh("grp");
                        let item = fresh("value");
                        let outer = filters.into_iter().fold(RelationExpr::base(name, &group), |rows, predicate| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1190:114", None, None) });
                        let inner = self.nested_row_sum(
                            RelationExpr::vector(b::row_value(&group), &item),
                            b::acquired_integer_row(&item),
                            alias,
                            clauses,
                            value,
                            &locals,
                            guard,
                        )?;
                        r::relation_sum(outer, inner)
                    }
                    Some(Value::Term(Ty::Seq(row), reference)) if matches!(row.as_ref(), Ty::Seq(element) if ({ normalizer_feedback::expect_condition(**element == Ty::Integer, true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1137:71"); true })) =>
                    {
                        let included = filters
                            .into_iter()
                            .reduce(b::and)
                            .unwrap_or_else(|| b::lit_bool(true));
                        let included = self.condition_under_path(included, guard);
                        let active = self.normal_path(b::and(guard.clone(), included.clone()));
                        if active.as_bool() == Some(false) {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1205:60", None, None)
                        } else {
                            let sum = self
                                .sum_local_integer_matrix(
                                    reference, alias, clauses, value, &locals, &active,
                                )?
                                .scalar()?;
                            if included.as_bool() == Some(true) {
                                sum
                            } else {
                                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1213:36", None, None)
                            }
                        }
                    }
                    _ => {
                        return Err(fail(
                            "nested sum requires an acquired two-dimensional integer array",
                        ))
                    }
                };
                let summed = if query.accumulate {
                    let prior = env.get(&query.binding).unwrap_or_else(|| {
                        normalizer_feedback::unreachable!("+= needs an initialized local")
                    });
                    need(prior.ty() == Ty::Integer, "+= requires a number")?;
                    add_closed_integer_sum(prior.scalar()?, summed, |name| {
                        self.declared_relation_input(name, "integer")
                    })
                } else {
                    summed
                };
                return Ok(Value::Term(Ty::Integer, math::normalize(summed)));
            }
            Operation::JoinCount {
                source: other,
                alias: rhs,
                on,
                filters,
            } => {
                let mut names = env.clone();
                let mut prefilters = Vec::new();
                let mut bind = |source: &str,
                                alias: &str,
                                row_slot|
                 -> Result<(r::JoinInput, String)> {
                    need(
                        !env.contains_key(alias),
                        "join alias would shadow a local value",
                    )?;
                    let vector_rows;
                    let rows = match env.get(source) {
                        Some(Value::Rows(AcquiredRows::Bound(rows))) => rows.as_ref(),
                        Some(value) if matches!(value.ty(), Ty::Vector(_)) => {
                            vector_rows = self.typed_vector_rows(value, guard)?;
                            &vector_rows
                        }
                        _ => return Err(fail("join requires two typed relation bindings")),
                    };
                    let mut input = &rows.input;
                    let mut source_filters = Vec::new();
                    while let RelationExpr::Select {
                        predicate,
                        input: inner,
                    } = input
                    {
                        source_filters.push(predicate);
                        input = inner;
                    }
                    let (join_input, original_alias, table) = match input {
                        RelationExpr::Base {
                            name,
                            alias: bound,
                            origin: BaseOrigin::Table(snapshot),
                        } => {
                            need(
                                name == bound,
                                "join physical table binding lost its column scope",
                            )?;
                            (
                                r::JoinInput::Table(AcquiredTable {
                                    name: name.clone(),
                                    snapshot: *snapshot,
                                }),
                                bound,
                                Some(TableSource {
                                    name: name.clone(),
                                    snapshot: Some(*snapshot),
                                }),
                            )
                        }
                        RelationExpr::Base {
                            name,
                            alias: bound,
                            origin: BaseOrigin::Sequence,
                        } => (r::JoinInput::Sequence(name.clone()), bound, None),
                        RelationExpr::Vector {
                            value,
                            alias: bound,
                        } => (r::JoinInput::Vector(value.clone()), bound, None),
                        _ => return Err(fail("join requires a bound row source")),
                    };
                    // Sort keys were checked during acquisition; sorting
                    // does not change the multiplicity of matched pairs.
                    let rebind = |value: &Expr, message: &'static str| {
                        r::rebind_join_predicate(
                            value,
                            table.as_ref(),
                            original_alias,
                            row_slot,
                            alias,
                        )
                        .ok_or_else(|| fail(message))
                    };
                    for filter in source_filters {
                        prefilters.push(rebind(
                            filter,
                            "join source filter must be a closed predicate over that input",
                        )?);
                    }
                    for (field, value) in &rows.fields {
                        let ty = value.ty();
                        let value = value.scalar()?;
                        let projected =
                            rebind(&value, "join projection must be closed over its input row")?;
                        let path = if field.is_empty() {
                            alias.to_owned()
                        } else {
                            format!("{alias}.{field}")
                        };
                        names.insert(path, Value::Term(ty, projected));
                    }
                    Ok((join_input, alias.into()))
                };
                let left = bind(&query.source, &query.alias, 0)?;
                let right = bind(other, rhs, 1)?;
                let predicate = |expr| {
                    let value = self.query_value(expr, "", &BTreeMap::new(), &names, guard)?;
                    need(value.ty() == Ty::Bool, "join predicate must be bool")?;
                    value.scalar()
                };
                let on = predicate(on)?;
                let mut filters = filters.iter().map(predicate).collect::<Result<Vec<_>>>()?;
                // These are inner-join selections over already acquired
                // rows. Apply the source restrictions in WHERE, never ON.
                filters.extend(prefilters);

                // SUM(1) over the matched pairs preserves their multiplicity.
                let result = math::normalize(r::relation_sum(
                    RelationExpr::Join {
                        left,
                        right,
                        on,
                        filters,
                    },
                    b::lit_int(1),
                ));
                return Ok(Value::Term(Ty::Integer, result));
            }
            Operation::OnRows(operation) => operation,
        };
        let mut locals = env.clone();
        let rows = match env.get(&query.source) {
            Some(Value::Rows(AcquiredRows::Bound(rows))) => (**rows).clone(),
            Some(Value::Sequence {
                item: Ty::Integer,
                name,
                ..
            }) => Rows {
                input: RelationExpr::base(name, "value"),
                fields: BTreeMap::from([(
                    String::new(),
                    Value::Term(Ty::Integer, b::acquired_integer_row("value")),
                )]),
                ordering: vec![],
            },
            Some(Value::Sequence {
                item: Ty::Ref,
                name,
                ..
            }) => {
                // Resolve source spelling through query.alias, but store a
                // stable row slot name for this acquired record sequence.
                let mut alias = String::from("r");
                while self.entry_context.parameter_type(&alias).is_some()
                    || self.source_relations.tables.contains_key(&alias)
                {
                    alias.push('_');
                }
                let fields = source_layout
                    .unwrap_or_else(|| {
                        normalizer_feedback::unreachable!(
                            "collection requires a checked element layout"
                        )
                    })
                    .fields
                    .clone();
                let fields = fields
                    .into_iter()
                    .map(|(field, ty)| {
                        // Java row layouts and public type registration both
                        // succeed before this Sequence(Ref) reaches the engine.
                        // Other frontends use typed record vectors instead.
                        normalizer_feedback::assert_invariant!(
                            matches!(ty, Ty::Integer | Ty::Bool | Ty::Text),
                            "checked collection row fields have scalar domains"
                        );
                        let name = format!("{alias}.{field}");
                        let value = if ty == Ty::Integer {
                            b::acquired_integer_row(name)
                        } else {
                            b::row_value(name)
                        };
                        Ok((field, Value::Term(ty, value)))
                    })
                    .collect::<Result<_>>()?;
                Rows {
                    input: RelationExpr::base(name, &alias),
                    fields,
                    ordering: vec![],
                }
            }
            Some(vector) => self.typed_vector_rows(vector, guard)?,
            None => {
                let RowOperation::Project(fields) = operation else {
                    return Err(fail("aggregate source is not bound"));
                };
                let layout =
                    checked_layout.ok_or_else(|| fail("table query needs a checked row layout"))?;
                self.table_rows(query, layout, fields, env, guard)?
            }
        };
        let mut rows = self.apply_row_clauses(
            rows,
            &query.alias,
            &query.clauses,
            &mut locals,
            "where requires bool",
            guard,
        )?;
        let sequence_length = rows.dense_sequence_length();
        let result = match operation {
            RowOperation::Count { distinct: false } if sequence_length.is_some() => {
                // A direct dense sequence has one element for each acquired
                // position. Counting its raw rows equals its native length.
                Value::IntegerFloor {
                    value: sequence_length.expect_invariant("direct sequence length"),
                    evidence: IntegerFloor::Lower {
                        lower: 0.into(),
                        domain: self.normal_path(guard.clone()),
                    },
                }
            }
            RowOperation::Project(fields) => {
                rows.fields = fields
                    .iter()
                    .map(|(k, e)| {
                        Ok((
                            k.clone(),
                            self.query_value(e, &query.alias, &rows.fields, &locals, guard)?,
                        ))
                    })
                    .collect::<Result<_>>()?;
                if let Some(layout) = checked_layout {
                    need(
                        query_row_matches(&rows.fields, Some(&layout.fields)),
                        "row projection does not match checked fields and types",
                    )?;
                }
                if checked_layout.is_some()
                    && !rows.ordering.is_empty()
                    && guard.as_bool() == Some(true)
                    && self.closed_count_source(&rows.input)
                {
                    // This is the length of a materialized, acquired native
                    // array, not a lazy or conditionally observed query.
                    self.source_relations
                        .acquired_lengths
                        .insert(math::normalize(rows.length_expr()));
                }
                return Ok(Value::Rows(AcquiredRows::Bound(Box::new(rows))));
            }
            RowOperation::Sum(expr) => {
                let value = self.query_value(expr, &query.alias, &rows.fields, &locals, guard)?;
                let mut ty = value.ty();
                need(
                    matches!(ty, Ty::Integer | Ty::Decimal),
                    "sum requires business numbers",
                )?;
                let sum = r::relation_sum(rows.input, value.scalar()?);
                let sum = if query.accumulate {
                    let prior = env.get(&query.binding).unwrap_or_else(|| {
                        normalizer_feedback::unreachable!("+= needs an initialized local")
                    });
                    need(
                        matches!(prior.ty(), Ty::Integer | Ty::Decimal),
                        "+= requires a number",
                    )?;
                    if prior.ty() == Ty::Decimal {
                        ty = Ty::Decimal;
                    }
                    b::add(prior.scalar()?, sum)
                } else {
                    sum
                };
                Value::Term(ty, math::normalize(sum))
            }
            RowOperation::CountProjection { distinct, value } => {
                let value = self.query_value(value, &query.alias, &rows.fields, &locals, guard)?;
                need(
                    matches!(value.ty(), Ty::Integer | Ty::Decimal | Ty::Text | Ty::Bool),
                    "projected count requires a declared scalar value",
                )?;
                let value = value.scalar()?;
                let count = if *distinct {
                    r::relation_count_distinct(rows.input, value)
                } else {
                    r::relation_count_nonnull(rows.input, value)
                };
                Value::Term(Ty::Integer, math::normalize(count))
            }
            RowOperation::Count { distinct } if rows.fields.contains_key("") => {
                let row = rows.fields[""].scalar()?;
                let count = if *distinct {
                    r::relation_count_distinct(rows.input, row)
                } else {
                    r::relation_count_nonnull(rows.input, row)
                };
                Value::Term(Ty::Integer, math::normalize(count))
            }
            RowOperation::Count { distinct: false } => {
                // This is the unprojected, no-default cardinality operation.
                // Preserve its existing SUM(SELECT 1) business representation,
                // but issue a bound only here, not from generic SUM expressions.
                let certified = self.closed_count_source(&rows.input);
                let value = math::normalize(r::relation_sum(rows.input, b::lit_int(1)));
                if certified {
                    Value::IntegerFloor {
                        value,
                        evidence: IntegerFloor::Lower {
                            lower: 0.into(),
                            domain: self.normal_path(guard.clone()),
                        },
                    }
                } else {
                    Value::Term(Ty::Integer, value)
                }
            }
            RowOperation::GroupCount { first, remaining } => {
                // Each group is one distinct *tuple* of evaluated keys, not
                // independent distinct counts and not the source row count.
                let RelationExpr::Base {
                    name,
                    alias,
                    origin,
                } = &rows.input
                else {
                    return Err(fail(
                        "group count currently requires an unfiltered table declaration",
                    ));
                };
                let BaseOrigin::Table(snapshot) = origin else {
                    return Err(fail("group count requires a declared table"));
                };
                let columns = self
                    .source_relations
                    .tables
                    .get(name)
                    .filter(|_| name == alias)
                    .ok_or_else(|| fail("group count requires a declared table"))?;
                let physical_column = |key| {
                    let value = self
                        .query_value(key, &query.alias, &rows.fields, &locals, guard)?
                        .scalar()?;
                    let (_, column) = value
                        .as_row_value()
                        .and_then(|path| path.split_once('.'))
                        .filter(|qualified| {
                            owned_column_domain(columns, name, *qualified).is_some()
                        })
                        .ok_or_else(|| fail("group key requires a declared table column"))?;
                    Ok((column.to_owned(), value))
                };
                let mut keys = std::iter::once(first)
                    .chain(remaining)
                    .map(physical_column)
                    .collect::<Result<Vec<_>>>()?;
                // Only group cardinality is observed. Permuting or repeating
                // these already bound physical columns leaves the partition unchanged.
                keys.sort_by_cached_key(|(_, value)| {
                    math::canonical_order_key(value, &math::sort_context::DefaultSortContext)
                });
                keys.dedup_by(|(left, _), (right, _)| left == right);
                let mut keys = keys.into_iter().map(|(column, _)| column);
                let first = keys
                    .next()
                    .expect_invariant("group count has at least one key");
                let grouped = RelationExpr::grouped(
                    AcquiredTable {
                        name: name.clone(),
                        snapshot: *snapshot,
                    },
                    first,
                    keys.collect(),
                );
                Value::Term(Ty::Integer, r::relation_sum(grouped, b::lit_int(1)))
            }
            RowOperation::FirstValue { value, fallback } => {
                let mut keys = rows.ordering.into_iter();
                let first_key = keys
                    .next()
                    .ok_or_else(|| fail("first requires an ordered input"))?;
                let value = self.query_value(value, &query.alias, &rows.fields, &locals, guard)?;
                let fallback = self.query_value(fallback, "", &BTreeMap::new(), env, guard)?;
                let ty = value.ty();
                let projection = value.scalar()?;
                let text_nullable = projection.text_value_nullable();
                let text_projection = ty == Ty::Text && text_nullable.is_some();
                need(
                    (matches!(ty, Ty::Integer | Ty::Decimal | Ty::Bool)
                        || ({
                            normalizer_feedback::expect_condition(text_projection, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1659:76");
                            true
                        }))
                        && fallback.ty() == ty,
                    "ordered scalar first requires matching scalar projection and fallback",
                )?;
                // A known nullable text row contributes its real value,
                // including NULL. SQL UNKNOWN is not a Java Boolean.
                need(
                    text_projection
                        || !projection_may_observe_sql_unknown(&projection, &rows.input),
                    "ordered scalar first requires a projected value that cannot be SQL UNKNOWN",
                )?;
                let fallback = fallback.scalar()?;
                use normalizer_ir::local::relation::ScalarFirstDestination as Destination;
                match first_destination {
                    Some(Destination::Integer) => need(
                        ty == Ty::Integer,
                        "number first requires a number projection",
                    )?,
                    Some(Destination::Bool) => need(
                        ty == Ty::Bool,
                        "Boolean first requires a Boolean projection",
                    )?,
                    Some(Destination::Text { nullable: true }) => {
                        need(
                            text_projection,
                            "text first requires a text projection and fallback",
                        )?;
                    }
                    Some(Destination::Text { nullable: false }) => {
                        let fallback_nonnull = fallback.text_value_nullable() == Some(false)
                            || b::path_implies(
                                guard,
                                &math::normalize(b::ne(fallback.clone(), b::lit_null())),
                            );
                        need(
                            text_projection && text_nullable == Some(false) && fallback_nonnull,
                            "non-null text first requires non-null projection and fallback",
                        )?;
                    }
                    None => (),
                }
                let ordered = r::order_by(rows.input, first_key, keys);
                Value::Term(
                    ty,
                    math::normalize(r::relation_first_value(ordered, projection, fallback)),
                )
            }
            RowOperation::FirstRow => {
                let mut keys = rows.ordering.into_iter();
                let first_key = keys
                    .next()
                    .ok_or_else(|| fail("first requires an ordered input"))?;
                need(
                    query_row_matches(&rows.fields, checked_layout.map(|layout| &layout.fields)),
                    "first row does not match declared fields and types",
                )?;
                let id = self.heap.new_path_object().id();
                self.source_relations.first_rows.insert(
                    id,
                    OrderedRows {
                        input: rows.input,
                        fields: rows.fields,
                        first_key,
                        remaining_keys: keys.collect(),
                        index: None,
                    },
                );
                return Ok(Value::Term(Ty::Ref, b::heap_ref(id)));
            }
            RowOperation::EagerPath { .. } | RowOperation::Count { distinct: true } => {
                return Err(fail("incompatible query operation and projection"))
            }
        };
        Ok(result)
    }

    /// A non-null literal fallback cannot satisfy the null test. Under the
    /// presence guard the ordered first value is unaffected by its fallback.
    pub(super) fn compare_first_text_to_null(
        &self,
        expression: &Expr,
        different: bool,
    ) -> Option<Expr> {
        let (math::RelationAggregateKind::FirstValue, ordered, Some(value), Some(fallback)) =
            expression.as_relation_aggregate()?
        else {
            return None;
        };
        if !fallback.as_lit().is_some_and(math::Lit::is_text) {
            return None;
        }
        let (rows, _) = r::order_components(ordered)?;
        match value.text_value_nullable()? {
            // A present row supplies declared non-null text; absence uses
            // the non-null fallback already proved above.
            false => return Some(b::lit_bool(different)),
            true => {}
        }
        let present = r::relation_exists(rows.clone());
        let first = r::relation_first_value(ordered.clone(), value.clone(), b::lit_null());
        let test = if different {
            b::ne(first, b::lit_null())
        } else {
            b::eq(first, b::lit_null())
        };
        Some(b::case_when(vec![(present, test)], b::lit_bool(different)))
    }

    pub(super) fn index_acquired_rows(
        &mut self,
        rows: AcquiredRows,
        index: Expr,
        path: &Expr,
    ) -> Result<Value> {
        match rows {
            AcquiredRows::Bound(rows) => self.index_ordered_rows(*rows, index, path.clone()),
            AcquiredRows::Choice { condition, yes, no } => {
                self.with_row_choice(&condition, path, &mut |engine, taken, active| {
                    let selected = if taken { yes.as_ref() } else { no.as_ref() };
                    engine.index_acquired_rows(selected.clone(), index.clone(), active)
                })
            }
        }
    }

    pub(super) fn index_ordered_rows(
        &mut self,
        rows: Rows,
        index: Expr,
        path: Expr,
    ) -> Result<Value> {
        let mut keys = rows.ordering.iter().cloned();
        let first_key = keys
            .next()
            .ok_or_else(|| fail("indexed table array requires declared order"))?;
        // Rows already carries the acquired source and the checked projection.
        // Positional access depends on its ordering, for both tables and inputs.
        let constant = index
            .as_lit()
            .and_then(math::Lit::as_integer)
            .map(|value| value.cmp(&0.into()));
        let outside = match constant {
            Some(std::cmp::Ordering::Less) => b::lit_bool(true),
            Some(std::cmp::Ordering::Equal) => b::not(r::relation_exists(rows.input.clone())),
            _ => {
                let upper = b::le(rows.length_expr(), index.clone());
                if constant.is_some() {
                    upper
                } else {
                    let negative = b::lt(index.clone(), b::lit_int(0));
                    // Source guards can express these same bounds as a lazy
                    // disjunction. Preserve the acquisition domain when using
                    // that spelling as proof, without touching the original read.
                    let lazy_outside = b::case_when(
                        vec![(b::not(negative.clone()), upper.clone())],
                        b::lit_bool(true),
                    );
                    if let Some(known) = self.condition_under_path(lazy_outside, &path).as_bool() {
                        b::lit_bool(known)
                    } else {
                        b::or(negative, upper)
                    }
                }
            }
        };
        let outside = self.condition_under_path(outside, &path);
        self.throw_source_on_path(
            b::and(path, outside),
            "java.lang.ArrayIndexOutOfBoundsException",
        );
        let id = self.heap.new_path_object().id();
        self.source_relations.first_rows.insert(
            id,
            OrderedRows {
                input: rows.input,
                fields: rows.fields,
                first_key,
                remaining_keys: keys.collect(),
                index: Some(index),
            },
        );
        Ok(Value::Term(Ty::Ref, b::heap_ref(id)))
    }

    // Observe each acquired identity on its own path. The selection
    // itself has already happened and does not acquire either source again.
    pub(super) fn observe_selected_row(
        &self,
        reference: &Expr,
        path: Expr,
        observe: &impl Fn(&Expr, &Expr) -> Result<Expr>,
    ) -> Result<Expr> {
        let Some((arms, fallback)) = reference.as_total_case_when() else {
            return observe(reference, &path);
        };
        let mut remaining = path;
        let mut values = Vec::new();
        for (selected, value) in arms {
            let guard = self.condition_under_path(selected.clone(), &remaining);
            let active =
                self.normalize_execution_value(math::normalize::specialize_case_guards_in_path(
                    self.normal_path(b::and(remaining.clone(), guard.clone())),
                    selected,
                    true,
                ));
            if {
                normalizer_feedback::expect_condition(active.as_bool() != Some(false), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1866:16");
                true
            } {
                values.push((
                    guard.clone(),
                    self.observe_selected_row(value, active, observe)?,
                ));
            }
            remaining =
                self.normalize_execution_value(math::normalize::specialize_case_guards_in_path(
                    self.normal_path(b::and(remaining, b::not(guard))),
                    selected,
                    false,
                ));
        }
        let fallback = if remaining.as_bool() == Some(false) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1877:62", None, None)
        } else {
            self.observe_selected_row(fallback, remaining, observe)?
        };
        Ok(math::normalize(b::case_when(values, fallback)))
    }

    pub(super) fn row_presence(&self, reference: &Expr) -> Option<Expr> {
        let row = self
            .source_relations
            .first_rows
            .get(&reference.as_heap_ref()?)?;
        Some(if row.index.is_some() {
            b::lit_bool(true)
        } else {
            r::relation_exists(row.input.clone())
        })
    }
    pub(super) fn read_selected_field(
        &self,
        reference: &Expr,
        field: &str,
        path: &Expr,
    ) -> Result<Option<Value>> {
        let Some(row) = reference
            .as_heap_ref()
            .and_then(|id| self.source_relations.first_rows.get(&id))
        else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1905:14", None, None)
        };
        let exists = r::relation_exists(row.input.clone());
        if row.index.is_none() {
            need(b::path_implies(path, &exists), "selected row may be absent")?;
        }
        let field = row.fields.get(field).unwrap_or_else(|| {
            normalizer_feedback::unreachable!("selected field belongs to the checked row layout")
        });
        let ty = field.ty();
        let select = field.scalar()?;
        need(
            ty == Ty::Integer
                || (ty == Ty::Bool && !projection_may_observe_sql_unknown(&select, &row.input))
                || (ty == Ty::Text && select.text_value_nullable().is_some()),
            "first scalar projection requires a number, Boolean, or declared text field",
        )?;
        let ordered = r::order_by(
            row.input.clone(),
            row.first_key.clone(),
            row.remaining_keys.iter().cloned(),
        );
        let selected = match row.index.as_ref() {
            None => r::relation_first_value(ordered, select, b::lit_null()),
            Some(index) if index.as_lit() == Some(&math::Lit::Int(0)) => {
                r::relation_first_value(ordered, select, b::lit_null())
            }
            Some(index) => r::relation_nth_value(
                RelationExpr::project(select, "value", ordered),
                index.clone(),
            ),
        };
        Ok(Some(Value::Term(ty, selected)))
    }
}

pub(super) fn is_scalar_array_relation(
    relation: &RelationExpr,
    arrays: &std::collections::BTreeSet<String>,
) -> bool {
    let mut base = relation;
    loop {
        match base {
            RelationExpr::Distinct(inner) | RelationExpr::Select { input: inner, .. } => {
                base = inner
            }
            RelationExpr::Base {
                name,
                alias,
                origin: BaseOrigin::Sequence,
            } => return alias == "value" && arrays.contains(name),
            _ => return false,
        }
    }
}

pub(super) fn relation_base(relation: &RelationExpr) -> Option<(&str, &str, BaseOrigin)> {
    let (mut input, _) = r::order_components(relation).unwrap_or((relation, &[]));
    while let RelationExpr::Select { input: child, .. } = input {
        input = child;
    }
    if let RelationExpr::Base {
        name,
        alias,
        origin,
    } = input
    {
        Some((name, alias, *origin))
    } else {
        None
    }
}

pub(super) fn correlated_array_relation(relation: &RelationExpr) -> Option<(&str, &str)> {
    let mut base = relation;
    while let RelationExpr::Select { input, .. } = base {
        base = input;
    }
    match base {
        RelationExpr::Vector { value, alias } => Some((value.as_row_value()?, alias)),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1981:14", None, None), // A nested SUM can read an independent table or input array.
    }
}

/// Pure results may refer to input rows and ranges. Physical sources have
/// an acquisition event even when their final display label is inlined.
pub(super) fn is_input_relation_expression(
    expr: &Expr,
    arrays: &std::collections::BTreeSet<String>,
    scalar_element: bool,
    nested_arrays: &std::collections::BTreeSet<String>,
    correlated: &std::collections::BTreeSet<(String, String)>,
    record_inputs: &BTreeMap<String, std::collections::BTreeSet<String>>,
    record_rows: &BTreeMap<String, std::collections::BTreeSet<String>>,
) -> bool {
    if let Some(path) = expr.as_row_value() {
        if (scalar_element && path == "value")
            || correlated
                .iter()
                .any(|(group, element)| path == group || path == element)
        {
            return true;
        }
        return path.split_once('.').is_some_and(|(table, name)| {
            record_rows
                .get(table)
                .is_some_and(|fields| fields.contains(name))
        });
    }
    let input_source = |relation: &RelationExpr| {
        matches!(relation_base(relation), Some((name, alias, BaseOrigin::Sequence))
            if (alias == "value" && arrays.contains(name)) || record_inputs.contains_key(name))
    };
    if let Some((kind, relation, value, _)) = expr.as_relation_aggregate() {
        use math::RelationAggregateKind::*;
        // Scalar projections and filters are checked by the outer walker.
        if let RelationExpr::ProjectedUnion(branches) = relation {
            return matches!(kind, Count | Exists)
                && branches.iter().all(|branch| {
                    ({
                        if branch.origin == BaseOrigin::Sequence {
                            true
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFN business_relation:2243:21:2243:58:F",
                                None,
                                None,
                            )
                        }
                    }) && record_inputs.contains_key(&branch.name)
                });
        }
        return match kind {
            // The aggregate constructors require a projection for these kinds.
            Sum => {
                input_source(relation)
                    || matches!(relation_base(relation), Some((name, _, BaseOrigin::Sequence))
                        if ({ normalizer_feedback::expect_condition(nested_arrays.contains(name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1965:28"); true }))
                    || correlated_array_relation(relation).is_some_and(|pair| {
                        correlated
                            .iter()
                            .any(|(group, element)| pair == (group.as_str(), element.as_str()))
                    })
            }
            FirstValue | Exists => input_source(relation),
            Count => {
                ({ let condition = value.is_some(); if condition { normalizer_feedback::expect_condition((if {
                        let source = match relation {
                            RelationExpr::Distinct(input) => input,
                            other => other,
                        };
                        if !input_source(source) {
                            normalizer_feedback::unreachable!("a projected count keeps its admitted row source");
                        }
                        true
                    } { true } else { raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/business_relation.rs:1593:24", None, None) }), true, "unobserved condition R371"); } condition })
                    || is_scalar_array_relation(relation, arrays)
                    // A bare count observes the outer positions regardless of element type.
                    || matches!(relation, RelationExpr::Base { name, origin: BaseOrigin::Sequence, .. }
                        if record_inputs.contains_key(name) || ({ normalizer_feedback::expect_condition(nested_arrays.contains(name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/business_relation.rs:1988:64"); true }))
            }
            NthValue => {
                if let RelationExpr::Project { input, alias, .. } = relation {
                    normalizer_feedback::expect_condition(
                        alias == "value",
                        true,
                        "unobserved condition R374",
                    );
                    normalizer_feedback::expect_condition(
                        input_source(input),
                        true,
                        "unobserved condition R376",
                    );
                    return true;
                }
                if is_scalar_array_relation(relation, arrays) {
                    return true;
                }
                let RelationExpr::RecordProjection { source, .. } = relation else {
                    raise(
                        Unexpected,
                        "positional value outside the observed record and scalar arrays",
                        None,
                        None,
                    );
                };
                normalizer_feedback::expect_condition(
                    record_inputs.contains_key(source),
                    true,
                    "unobserved condition R378",
                );
                true
            }
        };
    }
    if let Some(relation) = expr.as_relation() {
        return input_source(relation);
    }
    r::order_value_components(expr).is_some_and(|(source, _)| input_source(source))
}
