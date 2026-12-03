//! Independent source-owned choices. Every occurrence has
//! an identity and stays in execution order even when candidate sets agree.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use super::*;
use normalizer_feedback::Invariant as _;
use normalizer_ir::local::MemberChoiceFallback;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Candidates {
    Input(String),
    State(String),
    Literal(Vec<math::Integer>),
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Occurrence {
    pub(super) members: Candidates,
    pub(super) empty: Fallback,
    pub(super) guard: Expr,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Fallback {
    Integer(Expr),
    RecordParameter { owner: String, name: String },
}

impl Engine<'_> {
    pub(super) fn choose_integer_member(
        &mut self,
        binding: &str,
        members: &str,
        empty: &MemberChoiceFallback,
        env: &mut Env,
        path: Expr,
    ) -> Result<()> {
        let mut empty = match empty {
            MemberChoiceFallback::Integer(value) => b::lit_integer(value.clone()),
            MemberChoiceFallback::Local(name) => {
                let value = env
                    .get(name)
                    .ok_or_else(|| fail("unbound member choice empty fallback"))?;
                normalizer_feedback::assert_invariant!(
                    value.ty() == Ty::Integer,
                    "source member choice declares an exact integer fallback"
                );
                value.scalar()?
            }
        };
        // MA-02: on an acquired equality point the exact constant is the
        // smaller representative of this integer fallback, not a new read.
        let mut point = None;
        path.walk(&mut |predicate| {
            let Some((BinOpKind::Eq, left, right)) = predicate.as_binop() else {
                return;
            };
            let literal = if left == &empty {
                right
            } else if right == &empty {
                left
            } else {
                return;
            };
            if literal.as_lit().and_then(math::Lit::as_integer).is_some()
                && b::path_implies(&path, predicate)
            {
                point = Some(literal.clone());
            }
        });
        if let Some(point) = point {
            empty = point;
        }
        enum Choice {
            Fixed(Expr),
            Independent(Candidates),
        }
        let choice = match env.get(members) {
            Some(Value::LocalIntArray(array)) => {
                // A choice uses the acquired contents at this instruction,
                // not the values that happened to initialize its aliases.
                let snapshot = self.snapshot_local_choice(array, &path)?;
                match snapshot.as_slice() {
                    [] => Choice::Fixed(empty.clone()),
                    [value, rest @ ..] if rest.iter().all(|other| other == value) => {
                        Choice::Fixed(value.clone())
                    }
                    _ => {
                        // No order or distribution is observed in this
                        // contract. Deduplicate the actual constant support.
                        let mut support = snapshot.iter().map(|value| {
                            value.as_lit().and_then(math::Lit::as_integer)
                                .ok_or_else(|| fail("independent local member choice requires a certified constant support set"))
                        }).collect::<Result<Vec<_>>>()?;
                        support.sort_unstable();
                        support.dedup();
                        Choice::Independent(Candidates::Literal(support))
                    }
                }
            }
            Some(Value::Sequence {
                item: Ty::Integer,
                name,
                null,
                ..
            }) => {
                need(
                    b::path_implies(&path, &b::not(null.clone())),
                    "member choice needs an acquired non-null source array",
                )?;
                need(
                    !self.source_array_may_have_writes(name, &path),
                    "member choice needs an acquired, unchanged entry array",
                )?;
                let source = if let Some(root) = self
                    .source_objects
                    .state_bindings
                    .values()
                    .find(|root| source_state_symbol(root) == *name)
                {
                    Candidates::State(root.clone())
                } else {
                    need(
                        self.selected_entry.signature.parameters.iter().any(|parameter| {
                            &parameter.name == name && parameter.ty == Ty::Seq(Box::new(Ty::Integer))
                        }),
                        "member choice needs an acquired, unchanged entry array",
                    )?;
                    Candidates::Input(name.clone())
                };
                Choice::Independent(source)
            }
            _ => return Err(fail("member choice requires a direct integer source array")),
        };
        let members = match choice {
            Choice::Fixed(value) => {
                env.insert(binding.into(), Value::Term(Ty::Integer, value));
                return Ok(());
            }
            Choice::Independent(members) => members,
        };
        let selected = self.integer_choice_on_path(&members, &empty, path);
        env.insert(binding.into(), Value::Term(Ty::Integer, selected));
        Ok(())
    }

    pub(super) fn scalar_needs_acquisition_guard(&self, value: &Expr, path: &Expr) -> bool {
        let mut partial = false;
        value.walk_pruned(&mut |part| {
            if let Some(id) = temporal_definition_id(part) {
                let super::temporal_graph::Definition::Choice(prior) =
                    &self.temporal_definitions[id as usize];
                partial |= !b::path_implies(path, &prior.guard);
            }
            if let Some((_, relation, _, _)) = part.as_relation_aggregate() {
                relation.visit_acquisitions(&mut |id| {
                    partial |= self.realtime_effects.events().iter().any(|event| {
                        matches!(&event.operation, realtime_state::EffectOperation::Acquire {
                            binding_id, ..
                        } if *binding_id == id) && !b::path_implies(path, &event.guard)
                    });
                });
            }
            !partial
        });
        partial
    }

    fn integer_choice_on_path(&mut self, members: &Candidates, empty: &Expr, path: Expr) -> Expr {
        // One occurrence per execution. A fallback acquired in just one arm
        // must keep that choice inside the arm where its inputs exist.
        if let Some((arms, otherwise)) = empty.as_total_case_when() {
            if self.scalar_needs_acquisition_guard(empty, &path) {
                let mut remaining = path;
                let mut choices = Vec::new();
                let tail = (b::lit_bool(true), otherwise.clone());
                for (test, value) in arms.iter().chain(std::iter::once(&tail)) {
                    let (selected, later) = b::first_match_domains(remaining, test);
                    if selected.as_bool() != Some(false) {
                        let choice = self.integer_choice_on_path(members, value, selected);
                        choices.push((test.clone(), choice));
                    }
                    remaining = later;
                }
                let (_, fallback) = choices.pop()
                    .expect_invariant("a total fallback has a reachable arm on the choice path");
                return self.normalize_execution_value(b::case_when(choices, fallback));
            }
        }
        let id = self.temporal_definitions.len();
        self.temporal_definitions.push(super::temporal_graph::Definition::Choice(Occurrence {
            members: members.clone(),
            empty: Fallback::Integer(empty.clone()),
            guard: path,
        }));
        b::integer_temporal_result(id as u64)
    }

    pub(super) fn choose_checked_record_member(
        &mut self,
        binding: &str,
        members: &str,
        empty: &str,
        nominal: &str,
        layout: &BTreeMap<String, Ty>,
        env: &mut Env,
        path: Expr,
    ) -> Result<()> {
        let Some(Value::Sequence {
            item: Ty::Ref,
            name,
            null,
            ..
        }) = env.get(members)
        else {
            raise(Unexpected, "record choice needs its acquired array", None, None);
        };
        let context = self.entry_context;
        need(
            { normalizer_feedback::expect_condition((context.parameter_type(name) == Some(format!("{nominal}[]").as_str())), true, "unobserved condition R382"); normalizer_feedback::expect_condition((b::path_implies(&path, &b::not(null.clone()))), true, "unobserved condition R384"); !self.source_array_may_have_writes(name, &path) },
            "choice requires its unchanged non-null typed array",
        ).unwrap_or_else(|_| raise(Unexpected, "coverage blind spot: normalizer-engine/src/kernel_input/member_choice.rs:169:1", None, None));
        let fallback = env
            .get(empty)
            .ok_or_else(|| fail("unbound record fallback"))?;
        let reference = fallback.scalar()?;
        let empty_candidates = b::eq(b::lit_int(0), source_arrays::borrowed_array_length(name));
        if b::path_implies(&path, &empty_candidates) {
            let references = self.local_object_choices(fallback.clone(), path)?;
            need(
                references.iter().all(|(_, reference)| {
                    self.source_objects.nominal_owner(reference) == Some(nominal)
                }),
                "choice fallback does not match the non-null declared element type",
            )?;
            env.insert(
                binding.into(),
                Value::Term(Ty::Record(layout.clone().into()), reference),
            );
            return Ok(());
        }
        let (owner, fallback) = self
            .source_objects
            .borrowed_parameter(&reference)
            .ok_or_else(|| fail("choice requires its acquired record fallback"))?;
        need(
            { normalizer_feedback::expect_condition((owner == nominal), true, "unobserved condition R386"); context.parameter_type(fallback) == Some(nominal) },
            "choice fallback does not match the non-null declared element type",
        )?;
        let occurrence = Occurrence {
            members: Candidates::Input(name.clone()),
            empty: Fallback::RecordParameter {
                owner: owner.into(),
                name: fallback.into(),
            },
            guard: path,
        };
        let id = self.temporal_definitions.len();
        self.temporal_definitions
            .push(super::temporal_graph::Definition::Choice(occurrence));
        env.insert(
            binding.into(),
            Value::Term(
                Ty::Record(layout.clone().into()),
                b::record_temporal_result(id as u64),
            ),
        );
        Ok(())
    }
}
