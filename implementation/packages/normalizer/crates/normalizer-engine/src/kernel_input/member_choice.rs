//! Independent source-owned choices. Every occurrence has
//! an identity and stays in execution order even when candidate sets agree.
use normalizer_feedback::{raise, PanicKind::Unexpected};
use super::*;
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
        let occurrence = Occurrence {
            members,
            empty: Fallback::Integer(empty),
            guard: path,
        };
        let id = self.temporal_definitions.len();
        self.temporal_definitions
            .push(super::temporal_graph::Definition::Choice(occurrence));
        env.insert(
            binding.into(),
            Value::Term(Ty::Integer, b::integer_temporal_result(id as u64)),
        );
        Ok(())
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
        let reference = env
            .get(empty)
            .ok_or_else(|| fail("unbound record fallback"))?
            .scalar()?;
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
                Ty::Record(layout.clone()),
                b::record_temporal_result(id as u64),
            ),
        );
        Ok(())
    }
}
