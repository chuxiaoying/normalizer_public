//! One identity and publication graph for independent member choices.
use super::member_choice::{Candidates, Fallback, Occurrence};
use super::*;
use crate::formatting::sql::scoped_relation::{ChoiceOuter, ChoiceShape, Operand, Slot};
use math::domains::relation::BaseOrigin;
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};

#[derive(PartialEq, Eq)]
pub(super) enum Definition {
    Choice(Occurrence),
}

impl Definition {
    pub(super) fn operands(&self) -> impl Iterator<Item = &Expr> {
        let Self::Choice(choice) = self;
        let members = match &choice.members {
            Candidates::Local(values) => values.as_slice(),
            _ => &[],
        };
        members.iter().chain(match &choice.empty {
            Fallback::Integer(value) => Some(value),
            Fallback::RecordParameter { .. } => None,
        })
    }

    fn is_total(&self) -> bool {
        match self {
            Self::Choice(node) => node.guard.as_bool() == Some(true),
        }
    }
}

#[derive(Default)]
pub(super) struct Publication {
    pub(super) aliases: BTreeMap<u64, usize>,
    pub(super) total: BTreeSet<u64>,
    pub(super) slots: Vec<Slot>,
}

type TableColumns = BTreeMap<String, BTreeMap<String, String>>;

struct RelationSources<'a> {
    arrays: &'a BTreeSet<String>,
    record_arrays: &'a BTreeMap<String, BTreeSet<String>>,
    parameters: &'a BTreeMap<String, String>,
    tables: &'a TableColumns,
}

#[derive(Clone, Copy)]
enum RowSlot<'a> {
    Scalar(&'a str),
    NestedArray(&'a str),
    Record {
        alias: &'a str,
        fields: &'a BTreeSet<String>,
    },
    Table {
        alias: &'a str,
        columns: &'a BTreeMap<String, String>,
    },
}

impl RowSlot<'_> {
    fn binds(&self, field: &str) -> bool {
        match self {
            Self::Scalar(alias) | Self::NestedArray(alias) => field == *alias,
            Self::Record { alias, fields } => field
                .split_once('.')
                .is_some_and(|(owner, field)| ({ normalizer_feedback::expect_condition(owner == *alias, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:67:47"); true }) && fields.contains(field)),
            Self::Table { alias, columns } => field
                .split_once('.')
                .is_some_and(|(owner, field)| owner == *alias && columns.contains_key(field)),
        }
    }
}

// Every relation contributing to an acquired fallback has its own row
// scope. A physical table denotes a particular already acquired snapshot.
fn aggregate_row<'a>(
    relation: &'a RelationExpr,
    rows: &[RowSlot<'_>],
    sources: &RelationSources<'a>,
    acquired_table: &impl Fn(&str, u64) -> bool,
) -> Option<RowSlot<'a>> {
    use math::domains::relation::positional::integer_domain;
    if let Some(domain) = integer_domain(relation) {
        return Some(RowSlot::Scalar(domain.alias));
    }
    let mut source = relation;
    while let RelationExpr::Select { input, .. } = source {
        source = input;
    }
    match source {
        RelationExpr::Base {
            name,
            alias,
            origin: BaseOrigin::Table(Some(snapshot)),
        } if ({ normalizer_feedback::expect_condition(acquired_table(name, *snapshot), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:96:14"); true }) => Some(RowSlot::Table {
            alias,
            columns: sources.tables.get(name)?,
        }),
        RelationExpr::Base {
            name,
            alias,
            origin: BaseOrigin::Sequence,
        } if alias == "value" && ({ normalizer_feedback::expect_condition(sources.arrays.contains(name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:104:34"); true }) => Some(RowSlot::Scalar(alias)),
        RelationExpr::Base {
            name,
            alias,
            origin: BaseOrigin::Sequence,
        } if ({ normalizer_feedback::expect_condition(sources
            .parameters
            .get(name)
            .is_some_and(|domain| domain == "number[][]"), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:109:14"); true }) =>
        {
            Some(RowSlot::NestedArray(alias))
        }
        RelationExpr::Vector { value, alias } => { normalizer_feedback::expect_condition((value
                .as_row_value()
                .and_then(|row| rows.iter().rev().find(|slot| slot.binds(row)))
                .is_some_and(|slot| matches!(slot, RowSlot::NestedArray(_)))), true, "unobserved condition R394"); {
            Some(RowSlot::Scalar(alias))
        } },
        // An initial unconditional table read has no event handle. The
        // table/column declarations describe that entry snapshot directly.
        RelationExpr::Base {
            name,
            alias,
            origin: BaseOrigin::Table(None),
        } if ({ normalizer_feedback::expect_condition(alias == name, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:128:14"); true }) => Some(RowSlot::Table {
            alias,
            columns: sources.tables.get(name)?,
        }),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:132:14", None, None),
    }
}

fn acquired_columns<'a>(
    table: &math::domains::relation::TableSource,
    tables: &'a TableColumns,
    acquired: &impl Fn(&str, u64) -> bool,
) -> Option<&'a BTreeMap<String, String>> {
    if table
        .snapshot
        .is_some_and(|snapshot| !acquired(&table.name, snapshot))
    {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:144:5", None, None)
    }
    tables.get(&table.name)
}

fn closed_computed_value(
    value: &Expr,
    rows: &[RowSlot<'_>],
    sources: &RelationSources<'_>,
    acquired: &impl Fn(&Expr) -> bool,
    acquired_table: &impl Fn(&str, u64) -> bool,
) -> bool {
    let mut closed = true;
    value.walk_pruned(&mut |part| {
        if !closed { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:159:20", None, None) }
        if let Some(record) = record_choice_projection(part) {
            closed = acquired(record);
            return false;
        }
        if let Some((kind, relation, select, fallback)) = part.as_relation_aggregate() {
            use math::RelationAggregateKind::{Count, Exists, FirstValue, NthValue, Sum};
            if kind == Count
                && matches!(relation, RelationExpr::Base { name, alias, origin: BaseOrigin::Sequence }
                    if ({ normalizer_feedback::expect_condition(alias == "value", true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:166:24"); true }) && (sources.arrays.contains(name) || ({ normalizer_feedback::expect_condition(sources.record_arrays.contains_key(name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:166:78"); true })))
                && ({ normalizer_feedback::expect_condition(select.is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:171:20"); true })
            {
                return false;
            }
            // A positional operand keeps its index in the enclosing scope.
            // Its absence is handled by the surrounding fallback CASE.
            if kind == NthValue {
                let RelationExpr::Base { name, alias, origin: BaseOrigin::Sequence } = relation else {
                    raise(Unexpected, "positional operand outside its observed array source", None, None);
                };
                normalizer_feedback::expect_condition(sources.arrays.contains(name), true, "unobserved condition R398");
                normalizer_feedback::expect_condition(alias == "value", true, "unobserved condition R402");
                closed = select.is_some_and(|index| closed_computed_value(index, rows, sources, acquired, acquired_table));
                return false;
            }
            let counts_rows = kind == Sum && select == Some(&b::lit_int(1));
            match relation {
                RelationExpr::Grouped(group) => {
                    closed = { normalizer_feedback::expect_condition((counts_rows), true, "unobserved condition R405"); acquired_columns(group.table(), sources.tables, acquired_table)
                            .is_some_and(|columns| {
                                group.columns().all(|name| columns.contains_key(name))
                            }) };
                    return false;
                }
                RelationExpr::Join {
                    left,
                    right,
                    on,
                    filters,
                } => {
                    let mut scoped = rows.to_vec();
                    for (table, alias) in [left, right] {
                        let Some(columns) = acquired_columns(table, sources.tables, acquired_table)
                        else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:204:30", None, None) };
                        scoped.push(RowSlot::Table { alias, columns });
                    }
                    closed = { normalizer_feedback::expect_condition((counts_rows), true, "unobserved condition R407"); std::iter::once(on).chain(filters).all(|value| {
                            closed_computed_value(value, &scoped, sources, acquired, acquired_table)
                        }) };
                    return false;
                }
                RelationExpr::ProjectedUnion(branches) => {
                    closed = { normalizer_feedback::expect_condition(matches!(kind, Count | Exists), true, "projected union observes cardinality or presence"); branches.iter().all(|branch| {
                            let slot = match branch.origin {
                                BaseOrigin::Table(snapshot) => {
                                    let table = math::domains::relation::TableSource { name: branch.name.clone(), snapshot };
                                    acquired_columns(&table, sources.tables, acquired_table)
                                        .map(|columns| RowSlot::Table { alias: &branch.alias, columns })
                                }
                                BaseOrigin::Sequence => sources.record_arrays.get(&branch.name)
                                    .map(|fields| RowSlot::Record { alias: &branch.alias, fields }),
                            };
                            let Some(slot) = slot else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:226:56", None, None) };
                            let mut scoped = rows.to_vec();
                            scoped.push(slot);
                            std::iter::once(&branch.value).chain(&branch.filters).all(|value| {
                                closed_computed_value(
                                    value,
                                    &scoped,
                                    sources,
                                    acquired,
                                    acquired_table,
                                )
                            })
                        }) };
                    return false;
                }
                _ => {}
            }
            let source_relation = match relation {
                RelationExpr::Distinct(input) => { normalizer_feedback::expect_condition((kind == Count), true, "unobserved condition R413"); input },
                other => other,
            };
            let (source_relation, ordering) =
                math::domains::relation::order_components(source_relation)
                    .unwrap_or((source_relation, &[]));
            let supported = matches!(kind, Sum | FirstValue | Count);
            let Some(row) = supported
                .then(|| aggregate_row(source_relation, rows, sources, acquired_table))
                .flatten()
            else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:254:18", None, None) };
            let mut scoped = rows.to_vec();
            scoped.push(row);
            let mut source = source_relation;
            while let RelationExpr::Select { predicate, input } = source {
                closed &=
                    closed_computed_value(predicate, &scoped, sources, acquired, acquired_table);
                source = input;
            }
            if let RelationExpr::Vector { value, .. } = source {
                // A correlated array has already been bound as a group above;
                // only other vector bounds need scalar validation here.
                if value.as_row_value().is_none() {
                    closed &= closed_computed_value(value, rows, sources, acquired, acquired_table);
                }
            }
            closed &= select.is_some_and(|value| {
                closed_computed_value(value, &scoped, sources, acquired, acquired_table)
            });
            closed &= ordering
                .iter()
                .all(|key| closed_computed_value(key, &scoped, sources, acquired, acquired_table));
            // The aggregate constructors give a fallback only to FIRST.
            // It lives in the outer scope, unlike the projection, filters and keys.
            if let Some(value) = fallback {
                closed &= closed_computed_value(value, rows, sources, acquired, acquired_table);
            }
            return false;
        }
        use math::domains::relation::positional::{minimum_bounds, range_bounds};
        closed = if let Some(row) = part.as_row_value() {
            rows.iter()
                .rev()
                .find(|slot| slot.binds(row))
                .is_some_and(|slot| !matches!(slot, RowSlot::NestedArray(_)))
        } else {
            acquired(part)
                || part.as_lit().is_some_and(|lit| {
                    match lit { math::Lit::StrUnits(_) => raise(Unexpected, "unobserved path R532", None, None), _ => true }
                })
                || part.as_binop().is_some()
                || matches!(
                    part.as_unary_op(),
                    Some((math::UnaryOpKind::Neg | math::UnaryOpKind::Not, _))
                )
                || part.as_total_case_when().is_some()
                || range_bounds(part).is_some()
                || minimum_bounds(part).is_some()
                || math::domains::integer_quotient::is_quotient(part)
        };
        closed
    });
    closed
}

pub(super) fn publish(
    nodes: &[Definition],
    expression: Option<&Expr>,
    arrays: &BTreeSet<String>,
    record_arrays: &BTreeMap<String, BTreeSet<String>>,
    domains: &BTreeMap<String, String>,
    names: &BTreeMap<String, String>,
    acquired_path: impl Fn(u64, &[String]) -> Option<String>,
    tables: &TableColumns,
    acquired_table: impl Fn(&str, u64, &Expr) -> bool,
    acquired_completion_test: impl Fn(&Expr, &Expr) -> bool,
) -> Result<Publication> {
    let sources = RelationSources {
        arrays,
        record_arrays,
        parameters: domains,
        tables,
    };
    let mut pending = BTreeSet::new();
    if let Some(expression) = expression {
        expression.walk(&mut |node| {
            pending.extend(temporal_definition_id(node));
        });
    }
    let mut inspect: Vec<_> = pending.iter().copied().collect();
    while let Some(id) = inspect.pop() {
        let node = nodes
            .get(id as usize)
            .ok_or_else(|| fail("undefined temporal definition"))?;
        let mut dependencies = Vec::new();
        let Definition::Choice(choice) = node;
        for operand in node.operands() {
            operand.walk(&mut |part| dependencies.extend(temporal_definition_id(part)));
        }
        choice
            .guard
            .walk(&mut |part| dependencies.extend(integer_definition_id(part)));
        for dep in dependencies {
            need(dep < id, "temporal dependency must already be defined")?;
            if pending.insert(dep) {
                inspect.push(dep);
            }
        }
    }
    let mut published = Publication::default();
    // Dependency validation above proves that ascending acquisition order
    // is topological. These handles are only for wiring rendering, not a
    // second structural ordering for values.
    for id in pending {
        let node = &nodes[id as usize];
        let Definition::Choice(choice) = node;
        let computed_operand = |value, operands: &[Expr], reason| -> Result<Operand> {
            let mut dependencies = BTreeSet::new();
            let mut well_bound = true;
            for operand in operands {
                operand.walk(&mut |part| {
                    if let Some(dep) = temporal_definition_id(part) {
                        let Definition::Choice(prior) = &nodes[dep as usize];
                        if b::path_implies(&choice.guard, &prior.guard) {
                            dependencies.insert(*published.aliases.get(&dep).expect_invariant(
                                "a published dependency retains its temporal slot",
                            ));
                        } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:373:32", None, None) }
                    }
                });
            }
            let acquired = |part: &Expr| match part.as_sym_var() {
                Some(SymVarOrigin::External {
                    binding_id,
                    path,
                    primitive_type,
                }) => {
                    matches!(
                        primitive_type.as_str(),
                        "integer" | "boolean" | "text" | "text?"
                    ) && acquired_path(*binding_id, path).is_some()
                }
                Some(SymVarOrigin::Parameter {
                    name,
                    primitive_type,
                }) => {
                    let domain = match primitive_type.as_str() {
                        "integer" => "number",
                        "boolean" => "bool",
                        "text" => "text",
                        "text?" => "text?",
                        "opaque_reference" => "unknown",
                        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:400:30", None, None),
                    };
                    ({
                        normalizer_feedback::expect_condition(domains.get(name).is_some_and(|kind| kind == domain), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:402:21");
                        true
                    }) && names.contains_key(name)
                }
                _ => temporal_definition_id(part).is_some(),
            };
            let snapshot_available =
                |table: &str, snapshot| acquired_table(table, snapshot, &choice.guard);
            (need(
                ({ normalizer_feedback::expect_condition(well_bound, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:410:17"); true }) && operands.iter().all(|operand| closed_computed_value(
                    operand,
                    &[],
                    &sources,
                    &acquired,
                    &snapshot_available,
                )),
                reason,
            )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:397:13", None, None));
            Ok(Operand::Computed {
                value,
                dependencies: dependencies.into_iter().collect(),
            })
        };
        let value = match &choice.empty {
            Fallback::RecordParameter { owner, name } => {
                (need(
                    domains.get(name) == Some(owner),
                    "record choice fallback needs its published record parameter",
                )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/temporal_graph.rs:364:1", None, None));
                Operand::Parameter(
                    names
                        .get(name)
                        .cloned()
                        .ok_or_else(|| fail("invalid record fallback name"))?,
                )
            }
            Fallback::Integer(operand) => {
                if let Some(dep) = integer_definition_id(operand) {
                    // The walk above added this dependency to pending and
                    // proved it is earlier. Ascending publication already owns it.
                    let slot = *published
                        .aliases
                        .get(&dep)
                        .expect_invariant("a published dependency retains its temporal slot");
                    let Definition::Choice(current) = node;
                    let guard = &current.guard;
                    let prior_guard = match &nodes[dep as usize] {
                        Definition::Choice(choice) => &choice.guard,
                    };
                    (need(
                        b::path_implies(guard, prior_guard),
                        "relation operand is not available on its path",
                    )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/temporal_graph.rs:388:1", None, None));
                    Operand::Prior(slot)
                } else if let Some(n) = operand.as_lit().and_then(math::Lit::as_integer) {
                    Operand::Integer(n)
                } else if let Some(SymVarOrigin::Parameter { name, .. }) = operand.as_sym_var() {
                    {
                        if !(domains.get(name).is_some_and(|domain| domain == "number")) {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:446:21", "temporal parameter must be a declared number"), None, None);
                        }
                    };
                    Operand::Parameter(
                        names
                            .get(name)
                            .cloned()
                            .ok_or_else(|| fail("invalid temporal input name"))?,
                    )
                } else if let Some(SymVarOrigin::External {
                    binding_id,
                    path,
                    primitive_type,
                }) = operand.as_sym_var()
                {
                    (need(
                        primitive_type == "integer",
                        "temporal acquired value must be a declared number",
                    )).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/temporal_graph.rs:412:1", None, None));
                    Operand::Acquired(acquired_path(*binding_id, path).ok_or_else::<String, _>(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:478:86", None, None) })?)
                } else {
                    computed_operand(
                        operand.clone(),
                        std::slice::from_ref(operand),
                        "member choice fallback must be an acquired integer expression",
                    )?
                }
            }
        };
        let slot = published.aliases.len();
        let row = match &nodes[id as usize] {
            Definition::Choice(choice) => {
                let mut entry_guard = true;
                choice.guard.walk_pruned(&mut |node| {
                    // A declared throw test is one Boolean atom. Its typed
                    // receipt is not a free scalar used by the guard.
                    if acquired_completion_test(node, &choice.guard) {
                        return false;
                    }
                    entry_guard &= node.as_lit().is_some() || node.as_binop().is_some() || node.as_unary_op().is_some()
                        || matches!(node.as_sym_var(), Some(SymVarOrigin::Parameter { name, primitive_type })
                            if matches!(primitive_type.as_str(), "integer" | "boolean") && ({ normalizer_feedback::expect_condition(names.contains_key(name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:480:92"); true }))
                        || integer_definition_id(node).is_some_and(|dep|
                            nodes[dep as usize].is_total());
                    entry_guard
                });
                need(entry_guard, "member choice guard requires acquired scalars or an earlier total lexical value")?;
                let (fallback, element) = match &choice.empty {
                    Fallback::Integer(value) => (ChoiceOuter::Expression(value.clone()), "number"),
                    Fallback::RecordParameter { owner, name } => (
                        ChoiceOuter::Parameter {
                            name: name.clone(),
                            kind: owner.clone(),
                        },
                        owner.as_str(),
                    ),
                };
                let (members, source) = match &choice.members {
                    Candidates::State(root) => (
                        Operand::Acquired(
                            names
                                .get(&source_state_symbol(root))
                                .expect_invariant(
                                    "an acquired entry array has a published state name",
                                )
                                .clone(),
                        ),
                        ChoiceOuter::EntryState(root.clone()),
                    ),
                    Candidates::Input(name) => (
                        Operand::Parameter(
                            names
                                .get(name)
                                .expect_invariant(
                                    "an admitted temporal operand retains its published name",
                                )
                                .clone(),
                        ),
                        ChoiceOuter::Parameter {
                            name: name.clone(),
                            kind: format!("{element}[]"),
                        },
                    ),
                    Candidates::Local(values) => {
                        let array = b::array_lit(values.clone());
                        (
                            computed_operand(
                                array.clone(),
                                values,
                                "member choice source must contain acquired integer values",
                            )?,
                            ChoiceOuter::Expression(array),
                        )
                    }
                };
                Slot::Choice {
                    members,
                    empty: value,
                    guard: choice.guard.clone(),
                    shape: ChoiceShape { source, fallback },
                }
            }
        };
        published.aliases.insert(id, slot);
        if nodes[id as usize].is_total() {
            published.total.insert(id);
        }
        published.slots.push(row);
    }
    Ok(published)
}

/// Join mutually exclusive, unobserved choices with exactly the same
/// support and empty value on their respective domains. This is not reuse
/// of two choices that could both occur.
pub(super) fn same_support_choice(value: &Expr, definitions: &mut Vec<Definition>) -> Option<Expr> {
    let ([(condition, selected)], otherwise) = value.as_total_case_when()? else {
        return None;
    };
    let left = integer_definition_id(selected)?;
    let right = integer_definition_id(otherwise)?;
    if left == right {
        raise(
            Unexpected,
            "coverage blind spot: normalizer-engine/src/kernel_input/temporal_graph.rs:562:8",
            None,
            None,
        )
    }
    let Definition::Choice(left) = definitions.get(left as usize)?;
    let Definition::Choice(right) = definitions.get(right as usize)?;
    if left.members != right.members {
        return None;
    }
    let (Fallback::Integer(left_empty), Fallback::Integer(right_empty)) =
        (&left.empty, &right.empty)
    else {
        raise(
            Unexpected,
            "coverage blind spot: normalizer-engine/src/kernel_input/temporal_graph.rs:570:9",
            None,
            None,
        )
    };
    // The guard and both alternative fallbacks must use entry values only,
    // never an observation or another choice in a different scope.
    fn closed(value: &Expr) -> bool {
        let mut proved = true;
        value.walk(&mut |node| {
            proved &= node.as_lit().is_some()
                || node.as_binop().is_some()
                || ({ normalizer_feedback::expect_condition(node.as_unary_op().is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:576:20"); false })
                || (match node.as_sym_var() {
                    Some(SymVarOrigin::Parameter {
                        name,
                        primitive_type,
                    }) => {
                        if let "integer" | "boolean" = primitive_type.as_str() {
                            normalizer_feedback::expect_condition(!name.starts_with('$'), true, "unobserved condition R415");
                            !name.contains(['.', '[', ']'])
                        } else {
                            raise(Unexpected, "unexpected primitive in a closed temporal condition", None, None)
                        }
                    }
                    _ => false,
                });
        });
        proved
    }
    if !closed(condition) || !closed(left_empty) || !closed(right_empty) {
        return None;
    }
    let complement = math::normalize(b::not(condition.clone()));
    if ({
        let condition = {
            normalizer_feedback::expect_condition(
                (!b::path_implies(condition, &left.guard)),
                false,
                "unobserved condition R417",
            );
            !b::path_implies(&left.guard, condition)
        };
        if !condition {
            normalizer_feedback::expect_condition(
                (!b::path_implies(&complement, &right.guard)),
                false,
                "unobserved condition R419",
            );
        }
        condition
    }) || !b::path_implies(&right.guard, &complement)
    {
        return None;
    }
    let same_value = b::eq(left_empty.clone(), right_empty.clone());
    let empty = if b::path_implies(condition, &same_value) {
        right_empty.clone()
    } else if b::path_implies(&complement, &same_value) {
        left_empty.clone()
    } else {
        return None;
    };
    let members = left.members.clone();
    let id = definitions.len();
    definitions.push(Definition::Choice(Occurrence {
        members,
        empty: Fallback::Integer(empty),
        guard: b::lit_bool(true),
    }));
    Some(b::integer_temporal_result(id as u64))
}

/// Prove every partial reference is reached only after its occurrence.
pub(super) fn validate_reads(expression: &Expr, nodes: &[Definition]) -> Result<()> {
    validate_reads_in_domain(expression, &b::lit_bool(true), nodes)
}

pub(super) fn validate_reads_in_domain(
    expression: &Expr,
    domain: &Expr,
    nodes: &[Definition],
) -> Result<()> {
    fn check(expression: &Expr, active: &Expr, nodes: &[Definition]) -> Result<()> {
        if let Some(id) = temporal_definition_id(expression) {
            let def = nodes
                .get(id as usize)
                .ok_or_else(|| fail("unknown temporal reference"))?;
            return match def {
                Definition::Choice(choice) => {
                    {
                        if !(b::path_implies(active, &choice.guard)) {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, format_args!("{} | {}", "coverage blind spot: eb29e503a:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:616:21", "member choice read outside its acquisition guard"), None, None);
                        }
                    };
                    for value in def.operands() {
                        check(value, &choice.guard, nodes)?;
                    }
                    Ok(())
                }
            };
        }
        if let Some(record) = record_choice_projection(expression) {
            return check(record, active, nodes);
        }
        if let Some(branches) = expression.as_case_when() {
            let mut remaining = active.clone();
            for (test, value) in branches {
                check(test, &remaining, nodes)?;
                let (selected, later) = b::first_match_domains(remaining, test);
                check(value, &selected, nodes)?;
                remaining = later;
            }
        } else if let Some((_, left, right)) = expression.as_binop() {
            check(left, active, nodes)?;
            check(right, active, nodes)?;
        } else if let Some((_, operand)) = expression.as_unary_op() {
            check(operand, active, nodes)?;
        } else if expression.as_relation_aggregate().is_some() {
            let mut result = Ok(());
            expression.walk(&mut |part| {
                if ({ normalizer_feedback::expect_condition(result.is_ok(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/normalizer-engine/src/kernel_input/temporal_graph.rs:660:20"); true }) && temporal_definition_id(part).is_some() {
                    result = check(part, active, nodes);
                }
            });
            result?;
        } else if let Some(args) = expression
            .as_array_lit()
            .or_else(|| expression.as_call().map(|(_, args)| args))
        {
            for arg in args {
                check(arg, active, nodes)?;
            }
        }
        Ok(())
    }
    check(expression, domain, nodes)
}
