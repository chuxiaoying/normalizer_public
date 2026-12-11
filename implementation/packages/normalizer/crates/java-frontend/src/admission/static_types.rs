//! Source-level type and name evidence. This pass sees all branches and methods;
//! a concrete execution path is not evidence that the other source compiles.
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use simulator_parser::{
    JavaBinOp as B, JavaClass, JavaExpr as E, JavaLit, JavaMethod, JavaProgram, JavaStatement as S,
    JavaType, JavaUnaryOp as U,
};
use std::{cell::Cell, collections::BTreeMap};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Number,
    Float,
    Double,
    DecimalCarrier,
    CalendarDate,
    Bool,
    BoxedBool,
    BoxedInt,
    Text,
    Null,
    Sequence,
    Ref,
    Unresolved,
}
impl Kind {
    fn declared(program: &JavaProgram, ty: &JavaType) -> Self {
        match ty {
            JavaType::Primitive(name) if name == "boolean" => Self::Bool,
            JavaType::Primitive(name) if name == "float" => Self::Float,
            JavaType::Primitive(name) if name == "double" => Self::Double,
            JavaType::Primitive(_) => Self::Number,
            JavaType::Platform(simulator_parser::PlatformCarrier::Decimal) => Self::DecimalCarrier,
            JavaType::Platform(simulator_parser::PlatformCarrier::CalendarDate) => {
                Self::CalendarDate
            }
            t if super::boxed_scalar(t) == Some(super::BoxedScalar::Boolean) => Self::BoxedBool,
            t if super::boxed_scalar(t) == Some(super::BoxedScalar::Integer) => Self::BoxedInt,
            t if super::platform_string_type(program, t) => Self::Text,
            JavaType::Array(_) => Self::Sequence,
            JavaType::Class(_) | JavaType::Generic(..) => Self::Ref,
            JavaType::Void => Self::Unresolved,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Float => "float",
            Self::Double => "double",
            Self::Bool => "bool",
            Self::BoxedBool => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:51:32", None, None),
            Self::BoxedInt => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:52:31", None, None),
            Self::CalendarDate => "date",
            Self::Sequence => "source sequence<number>",
            _ => "source value",
        }
    }

    fn primitive_operand(self) -> Self {
        match self {
            Self::BoxedBool => Self::Bool,
            Self::BoxedInt => Self::Number,
            other => other,
        }
    }

    fn is_boxed(self) -> bool {
        matches!(self, Self::BoxedBool | Self::BoxedInt)
    }

    fn is_native_decimal(self) -> bool {
        matches!(self, Self::Float | Self::Double)
    }

    fn numeric_union(self, other: Self) -> Option<Self> {
        match (self, other) {
            (Self::Double, Self::Number | Self::Float | Self::Double)
            | (Self::Number | Self::Float, Self::Double) => Some(Self::Double),
            (Self::Float, Self::Number | Self::Float) | (Self::Number, Self::Float) => {
                Some(Self::Float)
            }
            (Self::Number, Self::Number) => Some(Self::Number),
            _ => None,
        }
    }

    // Ref may have an implicit Java boxing conversion; do not guess a
    // concrete nominal type for it. Other known primitive families are disjoint.
    fn conflicts_with(self, other: Self) -> bool {
        if self == other
            || self.primitive_operand() == other.primitive_operand()
            || self.numeric_union(other).is_some()
            || matches!(self, Self::Ref | Self::Unresolved)
            || matches!(other, Self::Ref | Self::Unresolved)
        {
            return false;
        }
        // Null is compatible only with the remaining nullable families.
        // Primitive kinds still fail source admission before evaluation.
        !matches!(
            (self, other),
            (
                Self::Null,
                Self::Text
                    | Self::Sequence
                    | Self::DecimalCarrier
                    | Self::BoxedBool
                    | Self::BoxedInt
            ) | (
                Self::Text
                    | Self::Sequence
                    | Self::DecimalCarrier
                    | Self::BoxedBool
                    | Self::BoxedInt,
                Self::Null
            )
        )
    }
}

// This is only Java compile-time admission. Business execution never
// transforms a literal through either IEEE representation.
fn native_literal_compiles(digits: &str, radix: u32, power: Option<i32>, single: bool) -> bool {
    use num_bigint::BigInt as Integer;
    let value = Integer::parse_bytes(digits.as_bytes(), radix)
        .expect_invariant("source parser has checked the numeric token");
    let zero = Integer::from(0);
    if value == zero {
        return true;
    }
    let (max, precision, tiny): (usize, usize, usize) = if single {
        (128, 24, 150)
    } else {
        (1024, 53, 1075)
    };
    // Both exponent bases are at least two. Beyond these binary bounds,
    // the source value necessarily rounds to infinity or to zero; computing
    // the exact power is only needed near or inside the admissible range.
    let Some(power) = power else {
        // An exponent outside i32 cannot be balanced by a coefficient
        // smaller than this. A larger input needs more scale capacity.
        if value.bits() + tiny as u64 >= i32::MAX as u64 {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:134:58", None, None)
        }
        return false;
    };
    if power >= max as i32
        || (power < 0 && u64::from(power.unsigned_abs()) >= value.bits() + tiny as u64)
    {
        return false;
    }
    let one = Integer::from(1);
    let factor = Integer::from(if radix == 16 { 2 } else { 10 }).pow(power.unsigned_abs());
    let (num, den) = if power < 0 {
        (value, factor)
    } else {
        (value * factor, one.clone())
    };
    // At the exact midpoints, ties-to-even chooses infinity or zero.
    let overflow_midpoint = (&one << max) - (&one << (max - precision - 1));
    (&num << tiny) > den && num < overflow_midpoint * den
}

type Scope = BTreeMap<String, Binding>;

#[derive(Clone)]
struct Binding {
    ty: JavaType,
    initialized_final: bool,
    initialized_local: bool,
    fixed_counter: bool,
    readonly_loop_slot: bool,
    caught_completion: Option<usize>,
    reference_local: Option<usize>,
    // Expression checks advance these flow facts without changing lexical types.
    // A cloned scope gives another control-flow path its own facts.
    blank: Option<Cell<BlankLocal>>,
}

#[derive(Clone, Copy)]
struct BlankLocal {
    assigned_on_every_path: bool,
    assigned_on_some_path: bool,
    is_final: bool,
    first_write_needs_proof: bool,
}

// These regions have additional incoming edges (for example a loop back edge
// or an exceptional edge). The lexical environment alone cannot prove that
// an outer final local is still unassigned there.
fn with_unproved_first_writes(scope: &Scope) -> Scope {
    let scope = scope.clone();
    for blank in scope.values().filter_map(|binding| binding.blank.as_ref()) {
        let mut state = blank.get();
        state.first_write_needs_proof = true;
        blank.set(state);
    }
    scope
}

fn merge_blank_locals(scope: &Scope, branches: &[&Scope]) {
    let Some((first, rest)) = branches.split_first() else {
        return;
    };
    for (name, binding) in scope {
        let Some(blank) = &binding.blank else {
            continue;
        };
        let state = |branch: &Scope| {
            branch[name]
                .blank_state()
                .expect_invariant("an outer blank local survives lexical child analysis")
        };
        let first = state(first);
        let (every, some) = rest.iter().fold(
            (first.assigned_on_every_path, first.assigned_on_some_path),
            |(every, some), branch| {
                let next = state(branch);
                (
                    every && next.assigned_on_every_path,
                    some || next.assigned_on_some_path,
                )
            },
        );
        blank.set(BlankLocal {
            assigned_on_every_path: every,
            assigned_on_some_path: some,
            ..blank.get()
        });
    }
}

fn leaves_enclosing_switch(body: &[S]) -> bool {
    body.iter().any(|statement| match statement {
        S::SwitchBreak => true,
        S::Block(body) => leaves_enclosing_switch(body),
        S::If { then_block, else_block, .. } => {
            leaves_enclosing_switch(then_block)
                || else_block.as_deref().is_some_and(leaves_enclosing_switch)
        }
        S::Try { body, catches, finally_block, .. } => {
            ({ normalizer_feedback::expect_condition(leaves_enclosing_switch(body), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:225:13"); false })
                || ({ normalizer_feedback::expect_condition(catches.iter().any(|handler| leaves_enclosing_switch(handler.body())), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:226:20"); false })
                || finally_block.as_deref().is_some_and(leaves_enclosing_switch)
        }
        _ => false,
    })
}

impl Binding {
    fn blank_state(&self) -> Option<BlankLocal> {
        self.blank.as_ref().map(Cell::get)
    }

    fn initialized(&self) -> bool {
        self.blank_state()
            .map_or(self.initialized_local, |blank| blank.assigned_on_every_path)
    }

    fn plain(ty: JavaType) -> Self {
        Self {
            ty,
            initialized_final: false,
            initialized_local: false,
            fixed_counter: false,
            readonly_loop_slot: false,
            caught_completion: None,
            reference_local: None,
            blank: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IntegerWidth {
    IntFamily,
    Long,
}

impl IntegerWidth {
    fn declared(ty: &JavaType) -> Option<Self> {
        match ty {
            t if super::boxed_scalar(t) == Some(super::BoxedScalar::Integer) => {
                Some(Self::IntFamily)
            }
            JavaType::Primitive(name) if name == "long" => Some(Self::Long),
            JavaType::Primitive(name)
                if matches!(name.as_str(), "byte" | "short" | "char" | "int") =>
            {
                Some(Self::IntFamily)
            }
            _ => None,
        }
    }

    fn promote(self, other: Self) -> Self {
        if self == Self::Long || other == Self::Long {
            Self::Long
        } else {
            Self::IntFamily
        }
    }
}

struct Admission<'a> {
    program: &'a JavaProgram,
    class: &'a JavaClass,
    method: &'a JavaMethod,
    id: &'a str,
    layouts: &'a BTreeMap<String, BTreeMap<String, String>>,
    exceptions: &'a BTreeMap<String, String>,
    static_constants: &'a super::static_constants::StaticConstants,
    closed_receiver: bool,
    assembly: Option<&'a super::entry_binding::SourceReceiver>,
    unproved_declared_loop: Option<usize>,
    initializer_fields_before: std::cell::Cell<Option<usize>>,
    call_sites: std::cell::RefCell<super::CallSiteBindings>,
    product_constructors: std::cell::RefCell<super::ProductConstructorBindings>,
    local_receiver_owners: std::cell::RefCell<BTreeMap<usize, String>>,
    reassigned_reference_locals: std::cell::RefCell<std::collections::BTreeSet<usize>>,
    literal_text_locals: std::cell::RefCell<BTreeMap<usize, std::collections::BTreeSet<usize>>>,
    resource_reference_locals: std::cell::RefCell<Vec<(usize, String)>>,
}

// Runtime primitive values may use identity and widening conversions,
// never the narrowing of a constant initializer.
fn accepts_primitive_widening(component: &JavaType, variable: &JavaType) -> bool {
    use super::IntegralSource::{Byte, Char, Int, Long, Short};
    component == variable
        || matches!(
            (
                super::integral_source(component),
                super::integral_source(variable)
            ),
            (Some(Byte), Some(Short | Int | Long))
                | (Some(Short | Char), Some(Int | Long))
                | (Some(Int), Some(Long))
        )
}

impl Admission<'_> {
    fn diagnostic(&self, code: &str, detail: &str) -> String {
        crate::preprocess::required(
            code,
            self.id,
            detail,
            "请修正源码中的名称或静态类型；不要删除未执行的路径来绕过入口检查。",
        )
    }

    fn unmodeled_receiver_field(&self, field: &simulator_parser::JavaField) -> bool {
        self.closed_receiver
            && ({
                normalizer_feedback::expect_condition(!self.method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:330:16");
                true
            })
            && !self.method.is_constructor()
            && ({
                normalizer_feedback::expect_condition(!field.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:332:16");
                true
            })
            && !super::entry_state(self.class, field)
            && !super::source_ports::marked(self.class, field)
            && !self.assembly.is_some_and(|r| {
                r.dependency(&self.class.full_name(), field.name())
                    .is_some()
                    || r.assembled_scalar(field.name()).is_some()
            })
    }

    fn check_receiver_use(&self, name: &str) -> Result<(), String> {
        if self
            .class
            .fields()
            .iter()
            .any(|f| f.name() == name && self.unmodeled_receiver_field(f))
        {
            return Err(self.diagnostic(
                "NORM-ENTRY-STATE",
                &format!(
                    "receiver field {name} is used but has no entry-state or external binding"
                ),
            ));
        }
        Ok(())
    }

    fn binding<'a>(&'a self, name: &str, scope: &'a Scope) -> Option<&'a JavaType> {
        scope.get(name).map(|binding| &binding.ty).or_else(|| {
            let (owner, field) = super::source_field(self.program, self.class, name)?;
            ((!self.method.is_static()
                || super::static_integer_entry_state(owner, field)
                || super::uninitialized_static_integer(field)
                || super::uninitialized_static_slot(field)
                    && ({
                        if super::exact_decimal_type(field.java_type()) {
                            true
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB static_types:396:24:396:68:F",
                                None,
                                None,
                            )
                        }
                    }))
                && super::source_member_visible(
                    self.class,
                    owner,
                    field.is_public(),
                    field.is_private(),
                ))
            .then(|| field.java_type())
        })
    }

    fn source_class(&self, java_type: &JavaType) -> Option<&JavaClass> {
        match java_type {
            JavaType::Class(name) | JavaType::Generic(name, _) => self.program.find_class(name),
            _ => None,
        }
    }

    fn enum_member<'a>(
        &'a self,
        qualifier: &E,
        member: &str,
        scope: &Scope,
    ) -> Option<&'a JavaClass> {
        let E::Ident(name) = qualifier else {
            return None;
        };
        if self.binding(name, scope).is_some() {
            return None;
        }
        self.program.find_class(name).filter(|owner| {
            owner
                .enum_members()
                .is_some_and(|members| members.iter().any(|name| name == member))
        })
    }

    fn stable_loop_receiver(&self, receiver: &E, scope: &Scope) -> Option<JavaType> {
        match receiver {
            E::Ident(name) => scope.get(name)
                .filter(|binding| binding.initialized_local)
                .map(|binding| binding.ty.clone()),
            E::FieldAccess { target, field } => {
                let primary = self.stable_loop_receiver(target, scope)?;
                let owner = self.source_class(&primary)?;
                let (_, field) = super::source_field(self.program, owner, field)?;
                (({ normalizer_feedback::expect_condition(field.is_final(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:394:18"); true }) && !field.is_static()).then(|| field.java_type().clone())
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:396:18", None, None),
        }
    }

    fn check_constructor_visibility(
        &self,
        java_type: &JavaType,
        arity: usize,
    ) -> Result<(), String> {
        if let Some(class) = self.source_class(java_type) {
            if let Some((_, constructor)) = super::constructor_for_arity(class, arity) {
                if !super::instance_member_visible(self.class, class, constructor) {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!(
                            "constructor {} is not accessible from {}",
                            class.full_name(),
                            self.class.full_name()
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    fn bind_constructor<T>(
        &self,
        class: &JavaClass,
        site: &T,
        args: &[E],
        scope: &Scope,
        missing: &str,
    ) -> Result<(), String> {
        let mut candidates =
            class.methods().iter().enumerate().filter(|(_, candidate)| {
                candidate.is_constructor() && candidate.arity() == args.len()
            });
        let unresolved = || -> String {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:431:26", None, None)
        };
        let first = candidates
            .next()
            .ok_or_else(|| self.diagnostic("NORM-UNBOUND-CALL", missing))?;
        let (index, selected) = if candidates.clone().next().is_none() {
            first
        } else {
            // Overload probing is not another evaluation of the arguments.
            let probe = scope.clone();
            let actuals = args
                .iter()
                .map(|arg| {
                    let actual = self.expression(arg, &probe)?;
                    self.inferred_local_type(arg, actual, &probe)
                        .ok_or_else(unresolved)
                })
                .collect::<Result<Vec<_>, _>>()?;
            // Admission has rejected duplicate formal signatures. Only
            // an exact source match can settle an overloaded arity here.
            std::iter::once(first)
                .chain(candidates)
                .find(|(_, candidate)| {
                    candidate
                        .params()
                        .iter()
                        .zip(&actuals)
                        .all(|((formal, _), actual)| formal == actual)
                })
                .ok_or_else(unresolved)?
        };
        if !super::instance_member_visible(self.class, class, selected) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:464:73", None, None)
        }
        let specialized_parent = (self.class.supertype() == Some(class.full_name().as_str()))
            .then(|| super::generic_product::specialized_supertype(self.program, self.class))
            .flatten();
        for ((expected, _), arg) in selected.params().iter().zip(args) {
            if let Some(concrete) = specialized_parent
                .as_ref()
                .and_then(|parent| parent.type_argument(expected))
            {
                let actual = self.expression_in_context(arg, scope, Some(concrete))?;
                let reference =
                    self.product_reference_actual(&class.full_name(), arg, actual, scope)?;
                self.check_product_reference_argument(reference.as_ref(), concrete)?;
                continue;
            }
            let actual = self.expression_in_context(arg, scope, Some(expected))?;
            self.check_assignment_narrowing(Some(expected), arg, scope, "constructor argument")?;
            self.compatible(
                Kind::declared(self.program, expected),
                actual,
                "constructor argument",
            )?;
        }
        self.call_sites.borrow_mut().methods.insert(
            super::CallSiteBindings::site(site),
            super::CallSiteBinding {
                key: super::method_key(class, index, selected),
                has_body: true,
                static_primary: false,
            },
        );
        Ok(())
    }

    fn method<'a>(
        &'a self,
        target: Option<&E>,
        method: &str,
        args: &[E],
        scope: &Scope,
        site: &E,
    ) -> Option<&'a JavaMethod> {
        let arity = args.len();
        if target.is_none() || matches!(target, Some(E::Ident(name)) if name == "this") {
            if let Some((_, member)) = super::lexical_interface_method(self.class, method, arity) {
                if (!self.method.is_static() || member.is_static())
                    && (target.is_none() || !member.is_static())
                {
                    return Some(member);
                }
            }
        }
        if let Some(target) = target {
            if matches!(target, E::Ident(name) if name == "super") {
                return super::class_super_method(self.program, self.class, method, arity)
                    .map(|(_, method)| method);
            }
            if let Some(qualifier) = super::interface_super_qualifier(target) {
                return super::interface_super_method(
                    self.program,
                    self.class,
                    qualifier,
                    method,
                    arity,
                )
                .map(|(_, method)| method);
            }
            let root = match target {
                E::Ident(field) if !scope.contains_key(field) => Some((self.class, field)),
                E::FieldAccess { target, field } => match target.as_ref() {
                    E::Ident(name)
                        if ({ normalizer_feedback::expect_condition(!scope.contains_key(name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:535:28"); true }) && ({ normalizer_feedback::expect_condition(self.binding(name, scope).is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:535:57"); true }) =>
                    {
                        self.program.find_class(name).map(|owner| (owner, field))
                    }
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:539:26", None, None),
                },
                _ => None,
            };
            if let Some((root, field)) = root {
                if let Some(receiver) =
                    super::entry_binding::inert_call_receiver(self.program, root, field)
                {
                    if let Some((_, method, _)) =
                        receiver.method(self.program, self.class, method, arity, None)
                    {
                        return Some(method);
                    }
                    if receiver.declared.is_interface() {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:550:57", None, None)
                    }
                }
            }
        }
        let owner = match target {
            None => self.class,
            Some(E::Ident(name)) if name == "this" => self.class,
            Some(E::Ident(owner)) if self.binding(owner, scope).is_none() => {
                self.program.find_class(owner)?
            }
            Some(target) => {
                let ty = self.declared_type(target, scope)?;
                match &ty {
                    JavaType::Class(owner) => self.program.find_class(owner)?,
                    JavaType::Generic(owner, _)
                        if super::generic_product::instantiated(self.program, &ty).is_some() =>
                    {
                        self.program.find_class(owner)?
                    }
                    _ => super::specialized_interface(self.program, &ty)?,
                }
            }
        };
        if owner.is_interface() {
            // A type-qualified member (or an unqualified call from a
            // static body) only sees static declarations of this owner.
            // Static interface functions are not inherited or virtual.
            if matches!(target, Some(E::Ident(name)) if name != "this" && self.binding(name, scope).is_none())
                || target.is_none() && self.method.is_static()
            {
                return super::named_method_for_arity(owner, method, arity)
                    .filter(|(_, member)| {
                        member.is_static()
                            && super::instance_member_visible(self.class, owner, member)
                    })
                    .map(|(_, member)| member);
            }
            normalizer_feedback::expect_condition(super::plain_source_interface(self.program, owner), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:592:16");
            return self.bind_interface_member(owner, site, method, args, scope);
        }
        super::named_method_for_arity(owner, method, arity)
            .map(|(_, member)| member)
            .or_else(|| {
                super::inherited_instance_method(self.program, self.class, owner, method, arity)
                    .map(|(_, _, member)| member)
            })
            .or_else(|| {
                let receiver = self.declared_type(target?, scope)?;
                super::generic_product::instantiated(self.program, &receiver)?;
                let (key, member) = self
                    .interface_signature(owner, method, args, scope)
                    .filter(|(_, member)| member.is_default())?;
                let binding = super::CallSiteBinding {
                    key,
                    has_body: true,
                    static_primary: false,
                };
                self.call_sites
                    .borrow_mut()
                    .methods
                    .insert(super::CallSiteBindings::site(site), binding);
                Some(member)
            })
    }

    fn bind_interface_member<'a>(
        &'a self,
        interface: &'a JavaClass,
        site: &E,
        name: &str,
        args: &[E],
        scope: &Scope,
    ) -> Option<&'a JavaMethod> {
        let (key, method) = self.interface_signature(interface, name, args, scope)?;
        self.record_interface_signature(site, key);
        Some(method)
    }

    fn interface_signature<'a>(
        &'a self,
        interface: &'a JavaClass,
        name: &str,
        args: &[E],
        scope: &Scope,
    ) -> Option<(String, &'a JavaMethod)> {
        let (owner, index, method) =
            super::interface_member(self.program, interface, name, args.len()).or_else(|| {
                let actual = self.overload_argument_types(args, scope)?;
                super::interface_member_matching(
                    self.program,
                    interface,
                    name,
                    args.len(),
                    |method| method.params().iter().map(|(ty, _)| ty).eq(&actual),
                )
            })?;
        Some((super::method_key(owner, index, method), method))
    }

    fn record_interface_signature(&self, site: &E, key: String) {
        self.call_sites.borrow_mut().methods.insert(
            super::CallSiteBindings::site(site),
            super::CallSiteBinding {
                key,
                // The selected source signature is not a direct body edge.
                has_body: false,
                static_primary: false,
            },
        );
    }

    fn concrete_port_receiver(&self, target: &E, scope: &Scope) -> Option<&JavaClass> {
        let name = super::source_ports::receiver(target)?;
        if self.method.is_static() || matches!(target, E::Ident(_) if scope.contains_key(name)) {
            return None;
        }
        let field =
            self.class.fields().iter().find(|field| {
                field.name() == name && super::source_ports::marked(self.class, field)
            })?;
        let declaration = super::source_ports::endpoint_declaration(self.program, field).ok()?;
        (!declaration.is_interface()).then_some(declaration)
    }

    fn port_member<'a>(
        &'a self,
        declaration: &'a JavaClass,
        name: &str,
        args: &[E],
        scope: &Scope,
    ) -> Option<(String, &'a JavaMethod)> {
        let declared = declaration
            .methods()
            .iter()
            .enumerate()
            .filter(|(_, method)| {
                !method.is_constructor()
                    && method.name() == name
                    && method.arity() == args.len()
                    && super::instance_member_visible(self.class, declaration, method)
            });
        let interfaces = declaration
            .interfaces()
            .iter()
            .filter_map(|name| self.program.find_class(name))
            .filter(|interface| super::plain_source_interface(self.program, interface));
        let inherited = super::effective_interface_members(self.program, interfaces)?
            .into_iter()
            .filter(|(_, _, method)| {
                ({ normalizer_feedback::expect_condition(method.is_default(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:693:17"); true }) && ({ normalizer_feedback::expect_condition(method.name() == name, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:693:40"); true }) && ({ normalizer_feedback::expect_condition(method.arity() == args.len(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:693:65"); true })
                    && !declared.clone().any(|(_, local)| super::same_parameters(local, method))
            });
        let mut candidates = declared
            .clone()
            .map(|(index, method)| (declaration, index, method))
            .chain(inherited);
        let first = candidates.next()?;
        let (owner, index, method) = if let Some(second) = candidates.next() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:700:78", None, None)
        } else {
            first
        };
        (!method.is_static()).then(|| (super::method_key(owner, index, method), method))
    }

    fn static_primary_method(
        &self,
        primary: Option<&E>,
        name: &str,
        arity: usize,
        scope: &Scope,
    ) -> Option<(String, &JavaMethod)> {
        let primary = primary?;
        let assembled_member = super::source_ports::receiver(primary)
            .filter(|field| !matches!(primary, E::Ident(_)) || !scope.contains_key(*field))
            .is_some_and(|field| {
                self.closed_receiver && ({ normalizer_feedback::expect_condition(!self.method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:726:41"); true })
                    && self.assembly.is_some_and(|assembly| {
                        assembly.dependency(&self.class.full_name(), field).is_some()
                    })
            });
        let class = match primary {
            target if assembled_member => self.source_class(&self.declared_type(target, scope)?)?,
            target @ E::Ident(name) if scope.contains_key(name) => {
                self.source_class(&self.declared_type(target, scope)?)?
            }
            target @ E::MethodCall { .. } => {
                self.source_class(&self.declared_type(target, scope)?)?
            }
            E::New {
                java_type: JavaType::Class(name),
                ..
            } => self.program.find_class(name)?,
            E::FieldAccess { target, field } if self.method.is_static() => match target.as_ref() {
                E::Ident(holder) if self.binding(holder, scope).is_none() => {
                    let holder = self.program.find_class(holder)?;
                    super::entry_binding::inert_call_receiver(self.program, holder, field)?.declared
                }
                _ => return None,
            },
            _ => return None,
        };
        if class.is_interface() {
            return None;
        }
        super::named_method_for_arity(class, name, arity).filter(|(_, member)| {
            member.is_static()
                && ({ normalizer_feedback::expect_condition(member.body().is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:753:20"); true })
                && super::instance_member_visible(self.class, class, member)
        })
    }

    fn computed_receiver_class(&self, receiver: &E, scope: &Scope) -> Option<&JavaClass> {
        let (declaration, field) = match receiver {
            E::Ident(field)
                if !self.method.is_static()
                    && !self.closed_receiver
                    && !scope.contains_key(field) =>
            {
                (self.class, field)
            }
            E::FieldAccess { target, field } => {
                // Closed entry fields still use their assembly or external port contract.
                if self.closed_receiver
                    && matches!(target.as_ref(), E::Ident(name) if name == "this")
                {
                    return None;
                }
                (
                    self.source_class(&self.declared_type(target, scope)?)?,
                    field,
                )
            }
            E::Ternary { .. } => return self.source_class(&self.declared_type(receiver, scope)?),
            _ => return None,
        };
        let member = declaration
            .fields()
            .iter()
            .find(|member| {
                member.name() == field
                    && ({ normalizer_feedback::expect_condition(!member.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:782:24"); true })
                    && !super::source_ports::marked(declaration, member)
            })?;
        let JavaType::Class(owner) = member.java_type() else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:785:62", None, None)
        };
        self.program.find_class(owner)
    }

    fn bind_computed_receiver<'a>(
        &'a self,
        class: &'a JavaClass,
        receiver: &E,
        expr: &E,
        method: &str,
        args: &[E],
        scope: &Scope,
    ) -> Result<Option<&'a JavaMethod>, String> {
        use super::ComputedReceiver;
        if {
            normalizer_feedback::expect_condition(!matches!(receiver, E::New { .. }), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:801:12");
            true
        } {
            self.expression(receiver, scope)?;
        }
        let unresolved = || -> String {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:776:26", None, None)
        };
        let site = super::CallSiteBindings::site(expr);
        let (shape, selected) = if super::implicit_record_accessor(class, method, args.len()) {
            (ComputedReceiver::Component, None)
        } else if class.is_interface() {
            let member = self
                .bind_interface_member(class, expr, method, args, scope)
                .ok_or_else(unresolved)?;
            (ComputedReceiver::Interface, Some(member))
        } else {
            let (key, member) = self
                .checked_exact_method(Some(receiver), method, args, scope)?
                .or_else(|| super::named_method_for_arity(class, method, args.len()))
                .or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:821:29", None, None))
                .filter(|(key, member)| {
                    ({ normalizer_feedback::expect_condition(!member.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:824:21"); true }) && key.rsplit_once('.')
                        .and_then(|(owner, _)| self.program.find_class(owner))
                        .is_some_and(|owner| super::instance_member_visible(self.class, owner, member))
                })
                .ok_or_else(unresolved)?;
            let binding = super::CallSiteBinding {
                key,
                has_body: member.body().is_some(),
                static_primary: false,
            };
            self.call_sites.borrow_mut().methods.insert(site, binding);
            (ComputedReceiver::Object, Some(member))
        };
        self.call_sites
            .borrow_mut()
            .computed_receivers
            .insert(site, shape);
        Ok(selected)
    }

    fn exact_method(
        &self,
        target: Option<&E>,
        name: &str,
        args: &[E],
        scope: &Scope,
    ) -> Option<(String, &JavaMethod)> {
        self.checked_exact_method(target, name, args, scope)
            .ok()
            .flatten()
    }

    fn checked_exact_method(
        &self,
        target: Option<&E>,
        name: &str,
        args: &[E],
        scope: &Scope,
    ) -> Result<Option<(String, &JavaMethod)>, String> {
        let mut ambiguous = false;
        let result = self.resolve_source_overload(target, name, args, scope, &mut ambiguous);
        if ambiguous {
            return Err(self.diagnostic(
                "NORM-SOURCE-TYPE",
                &format!("ambiguous call to {name}: no single most specific inherited signature"),
            ));
        }
        Ok(result)
    }

    /// Bind a closed overload by its actuals' source types before the IR
    /// erases distinctions such as int vs long or String vs Object.
    fn resolve_source_overload(
        &self,
        target: Option<&E>,
        name: &str,
        args: &[E],
        scope: &Scope,
        ambiguous: &mut bool,
    ) -> Option<(String, &JavaMethod)> {
        let computed = target.and_then(|receiver| self.computed_receiver_class(receiver, scope));
        let (class, must_be_static, inert) = match (computed, target) {
            (Some(class), _) => (class, Some(false), false),
            (_, None) => (self.class, self.method.is_static().then_some(true), false),
            (_, Some(E::Ident(name))) if name == "this" => (self.class, None, false),
            (_, Some(E::Ident(name))) if self.binding(name, scope).is_none() => {
                if self.class.fields().iter().any(|field| field.name() == name) {
                    return None;
                }
                (self.program.find_class(name)?, Some(true), false)
            }
            (_, Some(E::FieldAccess { target, field })) if self.method.is_static() => {
                let E::Ident(holder) = target.as_ref() else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:862:61", None, None)
                };
                if self.binding(holder, scope).is_some() {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:865:58", None, None)
                }
                let holder = self.program.find_class(holder)?;
                let class = super::entry_binding::inert_call_receiver(self.program, holder, field)?
                    .declared;
                (class, Some(false), true)
            }
            (_, Some(target @ (E::Ident(_) | E::New { .. }))) => {
                let ty = self.declared_type(target, scope)?;
                (self.source_class(&ty)?, Some(false), false)
            }
            _ => return None,
        };
        if class.is_interface() {
            return None;
        }
        // An inherited source signature participates alongside declarations
        // on the actual class. Bind before erasing primitive widths.
        let inherited_receiver = !inert
            && class.supertype().is_some()
            && (must_be_static == Some(false)
                || must_be_static.is_none()
                    && ({
                        if !self.method.is_static() {
                            true
                        } else {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFB static_types:995:24:995:48:F",
                                None,
                                None,
                            )
                        }
                    })
                    && !super::source_class_chain(self.program, class).any(|owner| {
                        owner.methods().iter().any(|method| {
                            !method.is_constructor()
                                && method.is_static()
                                && method.name() == name
                                && method.arity() == args.len()
                        })
                    }));
        if inherited_receiver {
            if let Some(actual) = self.exact_argument_types(args, scope) {
                let mut candidates = Vec::new();
                for (depth, owner) in super::source_class_chain(self.program, class).enumerate() {
                    candidates.extend(owner.methods().iter().enumerate().filter_map(
                        |(index, method)| {
                            (!method.is_constructor()
                                && !method.is_static()
                                && method.name() == name
                                && method.arity() == args.len()
                                && (depth == 0
                                    || !method.is_private()
                                        && (method.is_public()
                                            || ({ if owner.package() == class.package() { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB static_types:1017:48:1017:82:F", None, None) } })))
                                && super::instance_member_visible(self.class, owner, method))
                            .then_some((owner, index, method))
                        },
                    ));
                }
                let selected = candidates
                    .iter()
                    .find(|(_, _, method)| self.matches_argument_types(method, &actual))
                    .or_else(|| {
                        let applicable: Vec<_> = candidates
                            .iter()
                            .filter(|(_, _, method)| {
                                ({
                                    if method.type_parameters().is_empty() {
                                        true
                                    } else {
                                        normalizer_feedback::raise(
                                            normalizer_feedback::PanicKind::Unexpected,
                                            "[盲点暴力改写] DFB static_types:1030:33:1030:68:F",
                                            None,
                                            None,
                                        )
                                    }
                                }) && method.params().iter().zip(&actual).all(
                                    |((formal, _), actual)| {
                                        self.strict_invocation_widening(actual, formal)
                                    },
                                )
                            })
                            .collect();
                        // Specificity is a componentwise widening relation, not
                        // a sum of distances or the order of declarations.
                        let selected = applicable.iter().copied().find(|(_, _, candidate)| {
                            applicable.iter().all(|(_, _, other)| {
                                candidate.params().iter().zip(other.params()).all(
                                    |((narrow, _), (wide, _))| {
                                        self.strict_invocation_widening(narrow, wide)
                                    },
                                )
                            })
                        });
                        *ambiguous = selected.is_none() && applicable.len() > 1;
                        selected
                    });
                if let Some((owner, index, method)) = selected {
                    return Some((super::method_key(owner, *index, method), *method));
                }
            } else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB static_types:1005:20:1005:32:F",
                    None,
                    None,
                )
            }
        }
        let candidates = class.methods().iter().enumerate().filter(|(_, method)| {
            !method.is_constructor() && method.name() == name && method.arity() == args.len()
        });
        if candidates.clone().nth(1).is_none() {
            return None;
        }
        let actual = self.exact_argument_types(args, scope)?;
        let mut identical = candidates.filter(|(_, method)| {
            super::instance_member_visible(self.class, class, method)
                && self.matches_argument_types(method, &actual)
        });
        let (index, method) = identical.next()?;
        (({ normalizer_feedback::expect_condition(identical.next().is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:894:10"); true })
            && ({ normalizer_feedback::expect_condition(must_be_static.is_none_or(|expected| method.is_static() == expected), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:895:16"); true })
            && (!inert || method.body().is_some()))
            .then(|| (super::method_key(class, index, method), method))
    }

    // Strict invocation has no boxing, narrowing or runtime type tests.
    fn strict_invocation_widening(&self, source: &JavaType, target: &JavaType) -> bool {
        if accepts_primitive_widening(source, target) {
            return true;
        }
        let (JavaType::Class(declared), JavaType::Class(widened)) = (source, target) else {
            return false;
        };
        super::root_object_type(self.program, target)
            || (super::platform_string_type(self.program, source)
                && super::platform_string_type(self.program, target))
            || self.program.find_class(declared).is_some_and(|class| {
                super::source_class_chain(self.program, class)
                    .any(|base| base.full_name() == *widened)
                    || super::implements_specialization(self.program, class, target)
            })
    }

    fn exact_argument_types(&self, args: &[E], scope: &Scope) -> Option<Vec<JavaType>> {
        args.iter()
            .map(|arg| self.exact_argument_type(arg, scope))
            .collect()
    }

    fn matches_argument_types(&self, method: &JavaMethod, actual: &[JavaType]) -> bool {
        method.type_parameters().is_empty()
            && method
                .params()
                .iter()
                .zip(actual)
                .all(|((formal, _), actual)| {
                    formal == actual
                        || (super::root_object_type(self.program, formal)
                            && super::root_object_type(self.program, actual))
                        || (super::platform_string_type(self.program, formal)
                            && super::platform_string_type(self.program, actual))
                })
    }

    fn expanded_static_varargs(
        &self,
        target: Option<&E>,
        name: &str,
        args: &[E],
        scope: &Scope,
    ) -> Option<(String, &JavaMethod, &JavaType)> {
        let class = match target {
            None => self.class,
            Some(E::Ident(owner))
                if self.binding(owner, scope).is_none()
                    && !self
                        .class
                        .fields()
                        .iter()
                        .any(|field| field.name() == owner) =>
            {
                self.program.find_class(owner)?
            }
            _ => return None,
        };
        // Expansion follows fixed-arity invocation. Rule it out if an
        // inherited signature, including one on implicit Object, can compete.
        let object_member = matches!(
            (name, args.len()),
            ("equals", 1)
                | ("wait", 0..=2)
                | (
                    "clone"
                        | "finalize"
                        | "getClass"
                        | "hashCode"
                        | "notify"
                        | "notifyAll"
                        | "toString",
                    0
                )
        );
        if class.supertype().is_some()
            || !class.interfaces().is_empty()
            || (!class.is_interface()
                && ({
                    normalizer_feedback::expect_condition(object_member, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:936:42");
                    false
                }))
        {
            return None;
        }
        let mut declarations = class
            .methods()
            .iter()
            .enumerate()
            .filter(|(_, candidate)| !candidate.is_constructor() && candidate.name() == name);
        let (index, method) = declarations.next()?;
        let element = method.varargs_element_type()?;
        if ({
            normalizer_feedback::expect_condition(declarations.next().is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:947:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(!method.is_static(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:948:16");
            false
        }) || ({
            normalizer_feedback::expect_condition(!super::instance_member_visible(self.class, class, method), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:949:16");
            false
        }) || ({
            normalizer_feedback::expect_condition(!matches!(
                super::integral_source(element),
                Some(super::IntegralSource::Int | super::IntegralSource::Long)
            ), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:950:16");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:954:9", None, None)
        }
        let fixed = method.arity() - 1;
        if args.len() < fixed {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:958:31", None, None)
        }
        if let [last] = &args[fixed..] {
            // The fixed-arity phase sees the complete final array type.
            // Keep the original array binding. Null also belongs to that
            // phase: it must never be packed as a primitive element.
            let (array, _) = method.params().last()?;
            if matches!(last, E::Lit(JavaLit::Null))
                || self.declared_type(last, scope).as_ref() == Some(array)
            {
                return None;
            }
        }
        Some((super::method_key(class, index, method), method, element))
    }

    fn exact_argument_type(&self, expr: &E, scope: &Scope) -> Option<JavaType> {
        let ty = match expr {
            E::Lit(JavaLit::Bool(_)) => JavaType::Primitive("boolean".into()),
            E::Lit(JavaLit::Int(_)) => JavaType::Primitive("int".into()),
            E::Lit(JavaLit::Long(_)) => JavaType::Primitive("long".into()),
            E::Lit(JavaLit::Char(_)) => JavaType::Primitive("char".into()),
            _ => self.declared_type(expr, scope)?,
        };
        matches!(ty, JavaType::Primitive(_) | JavaType::Class(_)).then_some(ty)
    }

    fn overload_argument_types(&self, args: &[E], scope: &Scope) -> Option<Vec<JavaType>> {
        // Type discovery cannot advance assignment facts in the live scope.
        let probe = scope.clone();
        args.iter()
            .map(|arg| {
                let kind = self.expression(arg, &probe).ok()?;
                self.exact_argument_type(arg, &probe)
                    .or_else(|| self.inferred_local_type(arg, kind, &probe))
            })
            .collect()
    }

    fn local_closure_member<'a>(
        &'a self,
        receiver: &str,
        name: &str,
        args: &[E],
        scope: &Scope,
    ) -> Option<(String, &'a JavaMethod)> {
        let interface = self.source_class(self.binding(receiver, scope)?)?;
        let mut candidates = interface.methods().iter().enumerate().filter(|(_, method)| {
            ({ normalizer_feedback::expect_condition(!method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:998:13"); true }) && ({ normalizer_feedback::expect_condition(!method.is_private(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:998:36"); true })
                && method.name() == name && method.arity() == args.len()
        });
        let first = candidates.next()?;
        let (index, method) = if candidates.clone().next().is_none() {
            first
        } else {
            let actual = self.overload_argument_types(args, scope)?;
            let mut exact = std::iter::once(first)
                .chain(candidates)
                .filter(|(_, method)| method.params().iter().map(|(ty, _)| ty).eq(&actual));
            let selected = exact.next()?;
            if exact.next().is_some() {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1010:39", None, None)
            }
            selected
        };
        Some((super::method_key(interface, index, method), method))
    }

    fn constant_field(&self, expr: &E, scope: &Scope) -> Option<&simulator_parser::ast::JavaField> {
        let (_, field) = self
            .static_constants
            .binding(self.program, self.class, expr, |name| {
                scope.contains_key(name)
            })?;
        Some(field)
    }

    fn scoped_declaration(&self, declaration: &S, scope: &Scope) -> Result<Scope, String> {
        let mut nested = scope.clone();
        self.block(std::slice::from_ref(declaration), &mut nested)?;
        Ok(nested)
    }

    fn call_result_type(
        &self,
        method: &JavaMethod,
        receiver: Option<&E>,
        args: &[E],
        scope: &Scope,
    ) -> Option<JavaType> {
        if super::generic_identity_parameter(method).is_some() {
            let [argument] = args else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1035:40", None, None)
            };
            return match argument {
                E::Lit(JavaLit::Str(_) | JavaLit::StrUnits(_)) => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1039:67", None, None) }
                _ => self.declared_type(argument, scope),
            };
        }
        if let Some(receiver) = receiver {
            let product = if matches!(receiver, E::Ident(name) if name == "super") {
                super::generic_product::specialized_supertype(self.program, self.class)
            } else {
                self.declared_type(receiver, scope).and_then(|ty| {
                    super::generic_product::instantiated(self.program, &ty).or_else(|| {
                        let class = self.source_class(&ty)?;
                        super::source_class_chain(self.program, class).find_map(|child| {
                            super::generic_product::specialized_supertype(self.program, child)
                        })
                    })
                })
            };
            if let Some(product) = product.filter(|product| product.declares(method)) {
                if let Some(ty) = product.type_argument(method.return_type()) {
                    return Some(ty.clone());
                }
            }
        }
        Some(method.return_type().clone())
    }

    fn identity_result_assignable(&self, source: &JavaType, target: &JavaType) -> bool {
        ({ normalizer_feedback::expect_condition(source == target, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1067:9"); true })
            || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1068:16", None, None)
            || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1069:16", None, None)
            || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1071:16", None, None)
            || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1072:16", None, None)
    }

    fn platform_string_equals(&self, target: &E, method: &str, scope: &Scope) -> bool {
        method == "equals"
            && self
                .declared_type(target, scope)
                .is_some_and(|ty| super::platform_string_type(self.program, &ty))
    }

    fn declared_type(&self, expr: &E, scope: &Scope) -> Option<JavaType> {
        if let Some((_, field)) =
            super::static_state_declaration(self.program, self.class, expr, |name| {
                scope.contains_key(name)
            })
        {
            return Some(field.java_type().clone());
        }
        if let Some(field) = self.constant_field(expr, scope) {
            return Some(field.java_type().clone());
        }
        match expr {
            E::Ident(name) if name == "this" => Some(JavaType::Class(self.class.full_name())),
            E::Ident(name) => self.binding(name, scope).cloned(),
            E::LinkedClosure { java_type, .. } => Some(java_type.clone()),
            E::LinkedClosureCall { name, member, args } => {
                let interface = self.source_class(self.binding(name, scope)?)?;
                if let Some(returns) = self
                    .call_sites
                    .borrow()
                    .selected(expr)
                    .and_then(|key| super::method_for_key(interface, key))
                    .map(|method| method.return_type().clone())
                {
                    return Some(returns);
                } else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1024:17", None, None)
                }
            }
            E::ScopedLocalValue { declaration, value } => {
                self.declared_type(value, &self.scoped_declaration(declaration, scope).ok()?)
            }
            E::New { java_type, .. } => Some(
                self.product_constructors
                    .borrow()
                    .selected(expr)
                    .unwrap_or(java_type)
                    .clone(),
            ),
            E::ArrayInitializer { element_type, .. } | E::ArrayAllocation { element_type, .. } => {
                Some(JavaType::Array(Box::new(element_type.clone())))
            }
            E::SizedArrayAllocation {
                element_type,
                dimensions,
                trailing_rank,
            } => Some(
                (0..dimensions.len() + trailing_rank).fold(element_type.clone(), |item, _| {
                    JavaType::Array(Box::new(item))
                }),
            ),
            E::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                if let (E::Lit(JavaLit::Null), other) | (other, E::Lit(JavaLit::Null)) =
                    (then_expr.as_ref(), else_expr.as_ref())
                {
                    let ty = self.declared_type(other, scope)?;
                    return (matches!(ty, JavaType::Array(_)) || ({ normalizer_feedback::expect_condition(super::boxed_scalar(&ty).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1118:65"); false })
                        || super::generic_product::instantiated(self.program, &ty).is_some()
                        || self.source_class(&ty).is_some()
                    ).then_some(ty);
                }
                let left = self.declared_type(then_expr, scope)?;
                let right = self.declared_type(else_expr, scope)?;
                if super::generic_product::assignable_to_specialization(self.program, &right, &left)
                {
                    return Some(left);
                }
                if super::generic_product::assignable_to_specialization(self.program, &left, &right)
                {
                    return Some(right);
                }
                if let (JavaType::Class(left_name), JavaType::Class(right_name)) = (&left, &right) {
                    if let (Some(left), Some(right)) = (
                        self.program.find_class(left_name),
                        self.program.find_class(right_name),
                    ) {
                        if let Some(common) = super::common_source_class(self.program, left, right)
                        {
                            return Some(JavaType::Class(common.full_name()));
                        }
                    }
                }
                (left == right
                    && matches!(
                        left,
                        JavaType::Class(_) | JavaType::Platform(_) | JavaType::Array(_)
                    ))
                .then_some(left)
            }
            E::BinOp {
                op: B::EagerAnd,
                left,
                right,
            } if super::low_bit_mask(left, right).is_some() => {
                let width = self
                    .integer_width(left, scope)?
                    .promote(self.integer_width(right, scope)?);
                Some(JavaType::Primitive(
                    if width == IntegerWidth::Long {
                        "long"
                    } else {
                        "int"
                    }
                    .into(),
                ))
            }
            E::BinOp {
                op: B::ShiftLeft | B::ShiftRight,
                ..
            }
            | E::UnaryOp { op: U::BitNot, .. } => expr
                .literal_word_is_long()
                .map(|long| JavaType::Primitive(if long { "long" } else { "int" }.into())),
            E::Cast { target_type, .. } => Some(target_type.clone()),
            E::Assign {
                target,
                is_compound,
                ..
            } => match target.as_ref() {
                E::ArrayAccess { .. } => self.declared_type(target, scope).filter(super::integral),
                _ => self
                    .assigned_expression_local(target, scope, *is_compound)
                    .cloned(),
            },
            E::FieldAccess { target, field } => {
                if let Some(owner) = self.enum_member(target, field, scope) {
                    return Some(JavaType::Class(owner.full_name()));
                }
                if field == "length"
                    && self
                        .declared_type(target, scope)
                        .is_some_and(|ty| matches!(ty, JavaType::Array(_)))
                {
                    return Some(JavaType::Primitive("int".into()));
                }
                let target = self.declared_type(target, scope)?;
                if let Some(product) = super::generic_product::instantiated(self.program, &target) {
                    return product.field_type_in(self.program, field);
                }
                let JavaType::Class(owner) = target else {
                    return None;
                };
                let declaration = self.program.find_class(&owner)?;
                super::source_field(self.program, declaration, field)
                    .map(|(_, member)| member.java_type().clone())
            }
            E::ArrayAccess { target, .. } => {
                let JavaType::Array(element) = self.declared_type(target, scope)? else {
                    raise(
                        Unexpected,
                        "coverage blind spot: java-frontend/src/admission/static_types.rs:453:21",
                        None,
                        None,
                    )
                };
                Some(*element)
            }
            E::MethodCall {
                target: Some(target),
                method,
                args,
            } if matches!((method.as_str(), args.len()), ("put" | "getOrDefault", 2))
                && matches!(target.as_ref(), E::Ident(name) if scope.get(name)
                    .is_some_and(|slot| super::native_text_map_type(self.program, &slot.ty))) =>
            {
                Some(JavaType::Class("java.lang.String".into()))
            }
            E::MethodCall {
                target,
                method,
                args,
            } => {
                if args.len() == 1
                    && target.as_deref().is_some_and(|receiver| {
                        self.platform_string_equals(receiver, method, scope)
                    })
                {
                    return Some(JavaType::Primitive("boolean".into()));
                }
                let selected = self.call_sites.borrow().selected(expr).and_then(|key| {
                    let (owner, _) = key.rsplit_once('.')?;
                    super::method_for_key(self.program.find_class(owner)?, key)
                });
                if let Some(method) = selected {
                    return self.call_result_type(method, target.as_deref(), args, scope);
                }
                if let Some(E::Ident(receiver)) = target.as_deref().filter(|receiver| {
                    matches!(receiver, E::Ident(name) if self.binding(name, scope).is_none())
                }) {
                    let callee = format!("{receiver}.{method}");
                    if crate::decimal_bindings::quotient_intrinsic(self.program, self.class, &callee) {
                        let [left, right] = args.as_slice() else {
                            return None;
                        };
                        let width = self.integer_width(left, scope)?
                            .promote(self.integer_width(right, scope)?);
                        return Some(JavaType::Primitive(match width {
                            IntegerWidth::IntFamily => "int".into(),
                            IntegerWidth::Long => "long".into(),
                        }));
                    }
                    if crate::sequence_bindings::length_intrinsic(self.program, self.class, &callee)
                        && ({ if args.len() == 1 { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB static_types:1476:28:1476:43:F", None, None) } })
                    {
                        return Some(JavaType::Primitive("int".into()));
                    }
                    if crate::text_bindings::clock_intrinsic(self.program, self.class, &callee, args.len()) {
                        return Some(JavaType::Primitive("long".into()));
                    }
                    if crate::text_bindings::source_intrinsic(self.program, self.class, &callee, args.len()).is_some() {
                        return Some(JavaType::Class("java.lang.String".into()));
                    }
                }
                if let Some(target) = target.as_deref() {
                    if let Some(port) = self.concrete_port_receiver(target, scope) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1212:84", None, None)
                    }
                    if let Some(component) =
                        self.generic_component_type(target, method, args.len(), scope)
                    {
                        return Some(component);
                    }
                    if let Some(JavaType::Class(owner)) = self.declared_type(target, scope) {
                        if let Some((_, ty)) = self.program.find_class(&owner).and_then(|class| {
                            super::source_record_accessor(class, method, args.len())
                        }) {
                            return Some(ty.clone());
                        }
                    }
                }
                self.static_primary_method(target.as_deref(), method, args.len(), scope)
                    .or_else(|| self.exact_method(target.as_deref(), method, args, scope))
                    .map(|(_, member)| member)
                    .or_else(|| {
                        self.expanded_static_varargs(target.as_deref(), method, args, scope)
                            .map(|(_, member, _)| member)
                    })
                    .or_else(|| self.method(target.as_deref(), method, args, scope, expr))
                    .and_then(|m| self.call_result_type(m, target.as_deref(), args, scope))
            }
            _ => None,
        }
    }

    fn generic_component_type(
        &self,
        receiver: &E,
        member: &str,
        arity: usize,
        scope: &Scope,
    ) -> Option<JavaType> {
        let ty = self.declared_type(receiver, scope)?;
        super::generic_product::instantiated(self.program, &ty)?.component_type(member, arity)
    }

    fn inferred_local_type(&self, expr: &E, actual: Kind, scope: &Scope) -> Option<JavaType> {
        let primitive = |name: &str| JavaType::Primitive(name.into());
        if matches!(actual, Kind::Null | Kind::Unresolved) {
            return None;
        }
        if let Some(ty) = self.declared_type(expr, scope) {
            return (!ty.is_inferred_local() && ty != JavaType::Void).then_some(ty);
        }
        match (actual, expr) {
            (_, E::Lit(JavaLit::Char(_))) => Some(primitive("char")),
            (Kind::Number, E::Lit(_) | E::BinOp { .. } | E::UnaryOp { op: U::Neg, .. }) => {
                Some(primitive(
                    if matches!(self.integer_width(expr, scope)?, IntegerWidth::Long) {
                        "long"
                    } else {
                        "int"
                    },
                ))
            }
            (Kind::Bool, _) => Some(primitive("boolean")),
            (Kind::Text, _) => Some(JavaType::Class("java.lang.String".into())),
            (Kind::DecimalCarrier, _) => {
                Some(JavaType::Platform(simulator_parser::PlatformCarrier::Decimal))
            }
            (Kind::Float, _) => Some(primitive("float")),
            (Kind::Double, _) => Some(primitive("double")),
            (
                _,
                E::Ternary {
                    then_expr,
                    else_expr,
                    ..
                },
            ) => {
                let infer = |arm: &E| {
                    let probe = scope.clone();
                    self.declared_type(arm, &probe).or_else(|| {
                        self.inferred_local_type(arm, self.expression(arm, &probe).ok()?, &probe)
                    })
                };
                let left = infer(then_expr)?;
                let right = infer(else_expr)?;
                if left == right {
                    Some(left)
                } else if [&left, &right].into_iter().all(|ty| {
                    matches!(super::integral_source(ty), Some(super::IntegralSource::Byte | super::IntegralSource::Short))
                }) {
                    Some(primitive("short"))
                } else if self.integer_width(expr, scope) == Some(IntegerWidth::Long) {
                    Some(primitive("long"))
                } else {
                    [(&left, then_expr, &right), (&right, else_expr, &left)]
                        .into_iter()
                        .find_map(|(source, value, target)| {
                            (matches!(super::integral_source(source), Some(super::IntegralSource::Int))
                                && super::accepts_field_initializer(target, value))
                            .then(|| target.clone())
                        })
                }
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1306:18", None, None),
        }
    }

    fn instanceof_type(&self, value: &E, target: &JavaType, scope: &Scope) -> Result<Kind, String> {
        let kind = self.expression(value, scope)?;
        if matches!(target, JavaType::Generic(..)) {
            let exact = if kind == Kind::Null {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1313:47", None, None)
            } else {
                self.declared_type(value, scope).is_some_and(|source| {
                    super::generic_product::same_instantiation(self.program, &source, target)
                })
            };
            if {
                normalizer_feedback::expect_condition(exact, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1320:16");
                true
            } {
                return Ok(Kind::Bool);
            }
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1323:13", None, None)
            };
        }
        if kind == Kind::Sequence && self.root_object_target(target) {
            return Ok(Kind::Bool);
        }
        if super::numeric_array(target) {
            if kind == Kind::Null
                || self
                    .declared_type(value, scope)
                    .is_some_and(|source| &source == target || self.root_object_target(&source))
            {
                return Ok(Kind::Bool);
            }
            return Err(self.diagnostic(
                "NORM-SOURCE-TYPE",
                "primitive array instanceof requires Object or a compatible array",
            ));
        }
        if super::platform_string_type(self.program, target) {
            if kind == Kind::Null
                || self
                    .declared_type(value, scope)
                    .map_or(kind == Kind::Text, |source| {
                        self.root_object_target(&source)
                            || super::platform_string_type(self.program, &source)
                    })
            {
                return Ok(Kind::Bool);
            }
            return Err(self.diagnostic(
                "NORM-SOURCE-TYPE",
                "String instanceof requires a compatible reference value",
            ));
        }
        let JavaType::Class(target) = target else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1358:51", None, None)
        };
        if !matches!(kind, Kind::Ref | Kind::Null)
            || !(matches!(target.as_str(), "java.lang.Object" | "Object")
                || self.program.find_class(target).is_some())
        {
            return Err(self.diagnostic(
                "NORM-SOURCE-TYPE",
                "instanceof needs a supported closed nominal type and a reference value",
            ));
        }
        if let Some(JavaType::Class(source)) = self.declared_type(value, scope) {
            if let (Some(source), Some(target)) = (
                self.program.find_class(&source),
                self.program.find_class(target),
            ) {
                if !source.is_interface()
                    && !target.is_interface()
                    && !super::source_class_chain(self.program, source)
                        .any(|class| class.full_name() == target.full_name())
                    && ({
                        normalizer_feedback::expect_condition(!super::source_class_chain(self.program, target)
                        .any(|class| class.full_name() == source.full_name()), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1382:24");
                        true
                    })
                {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        "instanceof has unrelated source classes",
                    ));
                }
                let (concrete, interface) = if source.is_interface() {
                    (target, source)
                } else {
                    (source, target)
                };
                if interface.is_interface()
                    && ({ normalizer_feedback::expect_condition(!concrete.is_interface(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1396:24"); true })
                    && ({ normalizer_feedback::expect_condition(concrete.is_final(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1397:24"); false })
                    && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1398:24", None, None)
                    && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1399:24", None, None)
                { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1404:17", None, None) }
            }
        }
        Ok(Kind::Bool)
    }

    fn root_object_target(&self, ty: &JavaType) -> bool {
        super::root_object_type(self.program, ty)
    }

    /// The expression has the declared type of its destination slot.
    fn assigned_expression_local<'b>(
        &self,
        target: &E,
        scope: &'b Scope,
        compound: bool,
    ) -> Option<&'b JavaType> {
        let E::Ident(name) = target else {
            raise(
                Unexpected,
                "coverage blind spot: java-frontend/src/admission/static_types.rs:605:13",
                None,
                None,
            )
        };
        let binding = scope.get(name)?;
        (super::integral(&binding.ty)
            || Kind::declared(self.program, &binding.ty) == Kind::Bool
            || (!compound && super::numeric_array(&binding.ty)))
        .then_some(&binding.ty)
    }

    fn check_induction_expression_write(&self, target: &E, scope: &Scope) -> Result<(), String> {
        if matches!(target, E::Ident(name) if scope.get(name).is_some_and(|binding| binding.fixed_counter))
        {
            return Err(self.diagnostic("NORM-LOOP",
                "a write to the induction slot during operand evaluation has no finite progress proof"));
        }
        Ok(())
    }

    fn admits_strided_local_count(&self, statement: &S, scope: &Scope) -> bool {
        let Some(proof) = super::fixed_for::StridedLocalCount::from_for(statement) else {
            return false;
        };
        let is_exact_local = |name: &str| {
            scope.get(name).is_some_and(|slot| {
                slot.initialized()
                    && matches!(
                        &slot.ty,
                        JavaType::Primitive(ty) if matches!(ty.as_str(), "int" | "long")
                    )
            })
        };
        let has_stop = scope.get(proof.stop).is_some_and(|slot| {
            slot.initialized() && matches!(&slot.ty, JavaType::Primitive(ty) if ty == "boolean")
        });
        is_exact_local(proof.upper) && is_exact_local(proof.target) && has_stop
    }

    fn check_sized_array_dimensions(&self, dimensions: &[E], scope: &Scope) -> Result<(), String> {
        for length in dimensions {
            if self.expression(length, scope)?.primitive_operand() != Kind::Number
                || self.integer_width(length, scope) == Some(IntegerWidth::Long)
            {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    "array dimension must have an int-compatible type",
                ));
            }
        }
        Ok(())
    }

    fn expression(&self, expr: &E, scope: &Scope) -> Result<Kind, String> {
        self.expression_in_context(expr, scope, None)
    }

    fn check_unbounded_parameter_use(&self, expr: &E) -> Result<(), String> {
        if !self.class.is_interface()
            || !self.method.is_private()
            || self.method.type_parameters().is_empty()
        {
            return Ok(());
        }
        for (ty, name) in self.method.params() {
            if ({
                normalizer_feedback::expect_condition(super::private_interface_type_parameter(self.class, self.method, ty), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1448:16");
                true
            }) && ({
                normalizer_feedback::expect_condition(uses_inferred_name(expr, name), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1449:20");
                false
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1450:13", None, None)
            }
        }
        Ok(())
    }

    fn expression_in_context(
        &self,
        expr: &E,
        scope: &Scope,
        target: Option<&JavaType>,
    ) -> Result<Kind, String> {
        self.check_unbounded_parameter_use(expr)?;
        if let E::New { java_type, .. } = expr {
            if self
                .source_class(java_type)
                .is_some_and(|class| class.is_abstract() && !class.is_interface())
            {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    "an abstract class cannot be instantiated",
                ));
            }
        }
        if let Some((_, field)) =
            super::static_state_declaration(self.program, self.class, expr, |name| {
                scope.contains_key(name)
            })
        {
            return Ok(Kind::declared(self.program, field.java_type()));
        }
        if let Some(field) = self.constant_field(expr, scope) {
            return Ok(Kind::declared(self.program, field.java_type()));
        }
        let destination = target;
        let object_target = target.is_some_and(|ty| self.root_object_target(ty));
        let declared = || {
            self.declared_type(expr, scope)
                .as_ref()
                .map_or(Kind::Unresolved, |ty| Kind::declared(self.program, ty))
        };
        Ok(match expr {
            E::Ident(name) => {
                if let Some(binding) = scope.get(name) {
                    if let Some(handler) = binding.caught_completion {
                        let has_shape = ({
                            normalizer_feedback::expect_condition(!binding.initialized_final, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1481:41");
                            true
                        }) && matches!(&binding.ty, JavaType::Class(class) if ({ normalizer_feedback::expect_condition(self.layouts.contains_key(class), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1394:80"); true }));
                        if !has_shape {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1483:39", None, None)
                        }
                        self.call_sites
                            .borrow_mut()
                            .catch_object_reads
                            .insert(handler);
                    }
                }
                if scope
                    .get(name)
                    .and_then(Binding::blank_state)
                    .is_some_and(|blank| !blank.assigned_on_every_path)
                {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!("local {name} must be assigned before it is read"),
                    ));
                }
                if !scope.contains_key(name) {
                    self.check_receiver_use(name)?;
                    if self.initializer_fields_before.get().is_some_and(|offset| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1502:82", None, None) }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1506:24", None, None) }
                }
                if let Some(ty) = self.declared_type(expr, scope) {
                    Kind::declared(self.program, &ty)
                } else {
                    return Err(
                        self.diagnostic("NORM-SOURCE-NAME", &format!("undeclared value {name}"))
                    );
                }
            }
            E::ScopedLocalValue { declaration, value } => {
                let nested = self.scoped_declaration(declaration, scope)?;
                let result = self.expression_in_context(value, &nested, target)?;
                merge_blank_locals(scope, &[&nested]);
                result
            }
            E::LinkedClosure { captures, .. } => {
                for capture in captures {
                    self.expression(capture, scope)?;
                }
                Kind::Ref
            }
            E::LinkedClosureCall { name, member, args } => {
                self.expression(&E::Ident(name.clone()), scope)?;
                let (key, method) = self.local_closure_member(name, member, args, scope)
                    .ok_or_else::<String, _>(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1536:36", None, None))?;
                for (argument, (parameter, _)) in args.iter().zip(method.params()) {
                    let actual = self.expression(argument, scope)?;
                    let label = "local closure argument";
                    self.check_assignment_narrowing(Some(parameter), argument, scope, label)?;
                    self.compatible(Kind::declared(self.program, parameter), actual, label)?;
                }
                self.call_sites.borrow_mut().methods.insert(
                    super::CallSiteBindings::site(expr),
                    super::CallSiteBinding {
                        key,
                        has_body: method.body().is_some(),
                        static_primary: false,
                    },
                );
                Kind::declared(self.program, method.return_type())
            }
            E::Lit(JavaLit::Bool(_)) => Kind::Bool,
            E::Lit(JavaLit::Int(_) | JavaLit::Long(_) | JavaLit::Char(_)) => Kind::Number,
            E::Lit(JavaLit::Decimal {
                digits,
                radix,
                power,
                single,
            }) => {
                if !native_literal_compiles(digits, *radix, *power, *single) {
                    return Err(self.diagnostic(
                        "NORM-NUMBER-LITERAL",
                        "nonzero Java floating literal would round to infinity or zero",
                    ));
                }
                if *single {
                    Kind::Float
                } else {
                    Kind::Double
                }
            }
            E::Lit(JavaLit::Str(_) | JavaLit::StrUnits(_)) => Kind::Text,
            E::Lit(JavaLit::Null) => Kind::Null,
            E::FieldAccess { target, field } => {
                if let E::SizedArrayAllocation {
                    element_type,
                    dimensions,
                    ..
                } = target.as_ref()
                {
                    self.check_sized_array_dimensions(dimensions, scope)?;
                    if field == "length" && super::integral(element_type) {
                        return Ok(Kind::Number);
                    }
                    return Err(self.diagnostic(
                        "NORM-EXPRESSION",
                        "sized multidimensional array member is not implemented for this observation",
                    ));
                }
                if let Some(owner) = self.enum_member(target, field, scope) {
                    self.call_sites
                        .borrow_mut()
                        .enum_member_owners
                        .insert(super::CallSiteBindings::site(expr), owner.full_name());
                    return Ok(Kind::Ref);
                }
                if matches!(target.as_ref(), E::Ident(name) if name == "this") {
                    self.check_receiver_use(field)?;
                }
                let receiver = self.expression(target, scope)?;
                if field == "length" && receiver == Kind::Sequence {
                    return Ok(Kind::Number);
                }
                // Computed primitive and String expressions have no field
                // members either, even if they have no declaration to query.
                if matches!(
                    receiver,
                    Kind::Number | Kind::Float | Kind::Double | Kind::Bool | Kind::Text
                ) {
                    let receiver = match target.as_ref() {
                        E::Ident(name) => format!(" {name}"),
                        _ => String::new(),
                    };
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!("scalar receiver{receiver} has no field {field}"),
                    ));
                }
                if let Some(target_type) = self.declared_type(target, scope) {
                    if self.root_object_target(&target_type) {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            &format!("java.lang.Object declares no field {field}"),
                        ));
                    }
                    if let Some(declaration) = self.source_class(&target_type) {
                        if declaration.is_record()
                            && declaration.full_name() != self.class.full_name()
                        {
                            return Err(self.diagnostic("NORM-RECORD-ACCESS",
                                "a record component is private; direct access outside the owner is not supported"));
                        }
                        if let Some((declaration, member)) =
                            super::source_field(self.program, declaration, field)
                        {
                            if !super::source_member_visible(
                                self.class,
                                declaration,
                                member.is_public(),
                                member.is_private(),
                            ) {
                                return Err(self.diagnostic(
                                    "NORM-SOURCE-TYPE",
                                    &format!(
                                        "field {}.{field} is not accessible from {}",
                                        declaration.full_name(),
                                        self.class.full_name()
                                    ),
                                ));
                            }
                        }
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB static_types:1894:28:1894:45:F",
                            None,
                            None,
                        )
                    }
                } else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1473:17", None, None)
                }
                if self.declared_type(target, scope).is_some_and(|ty| {
                    super::generic_product::instantiated(self.program, &ty).is_some()
                }) && self.declared_type(expr, scope).is_none()
                {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!("unknown generic product field {field}"),
                    ));
                }
                declared()
            }
            E::MethodCall {
                target,
                method,
                args,
            } => {
                if let Some(receiver @ E::Ident(name)) = target.as_deref() {
                    if scope
                        .get(name)
                        .is_some_and(|slot| super::native_text_map_type(self.program, &slot.ty))
                    {
                        self.expression(receiver, scope)?;
                        if !matches!((method.as_str(), args.len()), ("put" | "getOrDefault", 2)) {
                            return Err(self.diagnostic(
                                "NORM-PROJECT",
                                "a native text map admits put(key, value) and getOrDefault(key, fallback)",
                            ));
                        }
                        for arg in args {
                            let kind = self.expression(arg, scope)?;
                            if !matches!(kind, Kind::Text | Kind::Null) {
                                let actual = self
                                    .inferred_local_type(arg, kind, scope)
                                    .map(|ty| format!("{ty:?}"))
                                    .unwrap_or_else(|| kind.label().to_owned());
                                return Err(self.diagnostic(
                                    "NORM-SOURCE-TYPE",
                                    &format!(
                                        "text map {method} requires String operands, got {actual}"
                                    ),
                                ));
                            }
                        }
                        self.call_sites
                            .borrow_mut()
                            .native_map_members
                            .insert(super::CallSiteBindings::site(expr));
                        return Ok(Kind::Text);
                    }
                }
                if let Some(receiver @ E::New { .. }) = target.as_deref() {
                    self.expression(receiver, scope)?;
                }
                if let Some(E::Ident(receiver)) = target.as_deref() {
                    if let Some(JavaType::Primitive(primitive)) =
                        scope.get(receiver).map(|binding| &binding.ty)
                    {
                        let call = format!("{receiver}.{method}/{}", args.len());
                        return Err(crate::preprocess::required(
                            "NORM-UNBOUND-CALL",
                            &format!("{} -> {call}", self.id),
                            &format!("receiver {receiver} is bound to the primitive {primitive}"),
                            "修正调用的接收者；不能用同名类型代替已绑定的局部变量。",
                        ));
                    }
                    if !scope.contains_key(receiver) {
                        self.check_receiver_use(receiver)?;
                    }
                    if self.binding(receiver, scope).is_none() {
                        let callee = format!("{receiver}.{method}");
                        let mut type_parameters = self
                            .method
                            .type_parameters()
                            .iter()
                            .chain(self.class.type_parameters());
                        if type_parameters.any(|name| name == receiver)
                            && ({
                                normalizer_feedback::expect_condition(!self.class.fields().iter().chain(self.class.record_static_fields())
                                .any(|field| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1650:46", None, None)), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1546:32");
                                true
                            })
                        {
                            return Err(self.diagnostic(
                                "NORM-UNBOUND-CALL",
                                &format!(
                                    "{callee} qualifies the call with an unbounded type parameter"
                                ),
                            ));
                        }
                        if crate::decimal_bindings::quotient_intrinsic(
                            self.program,
                            self.class,
                            &callee,
                        ) {
                            let bad = || {
                                self.diagnostic(
                                    "NORM-SOURCE-TYPE",
                                    "N.quotient requires two primitive integer operands",
                                )
                            };
                            let [left, right] = args.as_slice() else {
                                return Err(bad());
                            };
                            if self.expression(left, scope)? != Kind::Number
                                || self.expression(right, scope)? != Kind::Number
                                || self.integer_width(left, scope).is_none()
                                || self.integer_width(right, scope).is_none()
                            {
                                return Err(bad());
                            }
                            return Ok(Kind::Number);
                        }
                        if crate::sequence_bindings::length_intrinsic(
                            self.program,
                            self.class,
                            &callee,
                        ) {
                            let [value] = args.as_slice() else {
                                return Err(self.diagnostic(
                                    "NORM-SOURCE-TYPE",
                                    "N.length requires one array argument",
                                ));
                            };
                            if self.expression(value, scope)? != Kind::Sequence {
                                return Err(self.diagnostic(
                                    "NORM-SOURCE-TYPE",
                                    "N.length requires a typed Java array",
                                ));
                            }
                            return Ok(Kind::Number);
                        }
                        if crate::text_bindings::clock_intrinsic(
                            self.program,
                            self.class,
                            &callee,
                            args.len(),
                        ) {
                            return Ok(Kind::Number);
                        }
                        use crate::decimal_bindings::{
                            decimal_intrinsic, DecimalIntrinsic, RoundMode,
                        };
                        if let Some(intrinsic) =
                            decimal_intrinsic(self.program, self.class, &callee)
                        {
                            let bad = || {
                                self.diagnostic("NORM-SOURCE-TYPE", &format!(
                                "{callee} requires exact decimal operands; N.round also requires an integer scale and an explicit N midpoint mode"))
                            };
                            let operands = match (intrinsic, args.as_slice()) {
                                (DecimalIntrinsic::Multiply, [_, _]) => &args[..],
                                (DecimalIntrinsic::Round, [_, scale, mode]) => {
                                    let mode = RoundMode::parse(mode).ok_or_else(bad)?;
                                    if self.expression(scale, scope)? != Kind::Number {
                                        return Err(bad());
                                    }
                                    mode.check_guards(&mut |guard| {
                                        self.condition(
                                            self.expression(guard, scope)?,
                                            "rounding mode condition",
                                        )
                                    })?;
                                    &args[..1]
                                }
                                _ => return Err(bad()),
                            };
                            for operand in operands {
                                if self.expression(operand, scope)? != Kind::DecimalCarrier {
                                    return Err(bad());
                                }
                            }
                            return Ok(Kind::DecimalCarrier);
                        }
                        if crate::text_bindings::source_intrinsic(
                            self.program,
                            self.class,
                            &callee,
                            args.len(),
                        )
                        .is_some()
                        {
                            for (index, argument) in args.iter().enumerate() {
                                let kind = self.expression(argument, scope)?;
                                if !matches!(kind, Kind::Text | Kind::Null | Kind::Unresolved)
                                    || index == 1 && matches!(kind, Kind::Null)
                                {
                                    return Err(self.diagnostic("NORM-SOURCE-TYPE",
                                        "standard text intrinsic has an argument outside its declared text domain"));
                                }
                            }
                            return Ok(Kind::Text);
                        }
                    }
                }
                if let Some(receiver) = target
                    .as_deref()
                    .filter(|receiver| self.platform_string_equals(receiver, method, scope))
                {
                    self.expression(receiver, scope)?;
                    let [argument] = args.as_slice() else {
                        return Err(self.diagnostic(
                            "NORM-UNBOUND-CALL",
                            "java.lang.String.equals(java.lang.Object) requires one argument",
                        ));
                    };
                    // Object accepts any reference/null or a boxable
                    // primitive, but never an expression with no value.
                    if self.expression(argument, scope)? == Kind::Unresolved {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            "String.equals argument must produce a Java value assignable to Object",
                        ));
                    }
                    self.call_sites
                        .borrow_mut()
                        .platform_string_equals
                        .insert(super::CallSiteBindings::site(expr));
                    return Ok(Kind::Bool);
                }
                if let Some(receiver) = target.as_deref() {
                    if self
                        .generic_component_type(receiver, method, args.len(), scope)
                        .is_some()
                    {
                        if {
                            normalizer_feedback::expect_condition(!matches!(receiver, E::New { .. }), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1719:28");
                            true
                        } {
                            self.expression(receiver, scope)?;
                        }
                        self.call_sites.borrow_mut().computed_receivers.insert(
                            super::CallSiteBindings::site(expr),
                            super::ComputedReceiver::Component,
                        );
                        return Ok(declared());
                    }
                }
                let computed = target.as_deref().and_then(|receiver| {
                    self.computed_receiver_class(receiver, scope)
                        .map(|class| (class, receiver))
                });
                if let Some(E::FieldAccess { target, field }) =
                    target.as_deref().filter(|_| computed.is_none())
                {
                    let E::Ident(owner) = target.as_ref() else {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1733:64", None, None)
                    };
                    if owner == "this" {
                        self.check_receiver_use(field)?;
                    } else if ({
                        normalizer_feedback::expect_condition(self.program.find_class(owner).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1738:31");
                        true
                    }) && ({
                        normalizer_feedback::expect_condition(self.binding(owner, scope).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1739:28");
                        false
                    }) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1740:21", None, None)
                    }
                }
                if let Some(declaration) = target
                    .as_deref()
                    .and_then(|target| self.declared_type(target, scope))
                    .and_then(|ty| self.source_class(&ty))
                {
                    if matches!(target.as_deref(), Some(E::Ident(name)) if scope.contains_key(name))
                        && !declaration.is_interface()
                    {
                        self.local_receiver_owners
                            .borrow_mut()
                            .insert(super::CallSiteBindings::site(expr), declaration.full_name());
                    }
                    if let Some((_, member)) =
                        super::named_method_for_arity(declaration, method, args.len())
                    {
                        if !super::instance_member_visible(self.class, declaration, member) {
                            return Err(self.diagnostic(
                                "NORM-SOURCE-TYPE",
                                &format!(
                                    "method {}.{method} is not accessible from {}",
                                    declaration.full_name(),
                                    self.class.full_name()
                                ),
                            ));
                        }
                    }
                }
                let static_primary =
                    self.static_primary_method(target.as_deref(), method, args.len(), scope);
                let concrete_port = target
                    .as_deref()
                    .and_then(|target| self.concrete_port_receiver(target, scope));
                let checked_port = concrete_port
                    .map(|port| {
                        self.port_member(port, method, args, scope).ok_or_else(|| {
                            self.diagnostic(
                                "NORM-UNBOUND-CALL",
                                &format!(
                                    "no checked member for {}.{method}/{}",
                                    port.full_name(),
                                    args.len()
                                ),
                            )
                        })
                    })
                    .transpose()?;
                let has_primary = checked_port.is_none() && static_primary.is_some();
                if let Some(primary @ E::MethodCall { .. }) = target.as_deref() {
                    if !has_primary {
                        return Err(self.diagnostic(
                            "NORM-CALL-TARGET",
                            "a method-valued qualifier requires a uniquely bound source static member",
                        ));
                    }
                    // Analyze the real source qualifier before the static call's
                    // arguments. The result determines the owner, not a receiver test.
                    self.expression(primary, scope)?;
                }
                let expanded = self.expanded_static_varargs(target.as_deref(), method, args, scope);
                let variadic = expanded
                    .as_ref()
                    .map(|(_, member, element)| (member.arity() - 1, *element));
                let callee = if let Some((key, member, _)) = expanded {
                    let site = super::CallSiteBindings::site(expr);
                    let mut sites = self.call_sites.borrow_mut();
                    sites.expanded_varargs.insert(site);
                    sites.methods.insert(
                        site,
                        super::CallSiteBinding {
                            key,
                            has_body: member.body().is_some(),
                            static_primary: false,
                        },
                    );
                    Some(member)
                } else if let Some((class, receiver)) = computed {
                    self.bind_computed_receiver(class, receiver, expr, method, args, scope)?
                } else if let Some((key, member)) = checked_port.or(static_primary).map_or_else(
                    || self.checked_exact_method(target.as_deref(), method, args, scope),
                    |binding| Ok(Some(binding)),
                )? {
                    let binding = super::CallSiteBinding {
                        key,
                        has_body: member.body().is_some(),
                        static_primary: has_primary,
                    };
                    self.call_sites
                        .borrow_mut()
                        .methods
                        .insert(super::CallSiteBindings::site(expr), binding);
                    Some(member)
                } else {
                    self.method(target.as_deref(), method, args, scope, expr)
                };
                if callee.is_some_and(|member| !member.is_static()) {
                    let without_instance = match target.as_deref() {
                        None => self.method.is_static(),
                        Some(E::Ident(owner)) if owner != "this" && owner != "super" => {
                            self.binding(owner, scope).is_none()
                                && self.program.find_class(owner).is_some()
                        }
                        _ => false,
                    };
                    if without_instance {
                        return Err(self.diagnostic(
                            "NORM-CALL-TARGET",
                            &format!("instance method {method} requires an instance receiver"),
                        ));
                    }
                }
                if let Some(callee) =
                    callee.filter(|method| super::generic_identity_parameter(method).is_some())
                {
                    let argument = &args[0];
                    let actual = self.expression(argument, scope)?;
                    if !matches!(actual, Kind::Ref | Kind::Text | Kind::Null) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1826:79", None, None)
                    }
                    if ({
                        normalizer_feedback::expect_condition(actual != Kind::Null, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1832:24");
                        true
                    }) && ({
                        normalizer_feedback::expect_condition(self
                            .call_result_type(callee, target.as_deref(), args, scope)
                            .is_none_or(|source| {
                                destination.is_some_and(|target| {
                                    !self.identity_result_assignable(&source, target)
                                })
                            }), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1833:28");
                        false
                    }) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1840:21", None, None)
                    }
                    return Ok(actual);
                }
                if self.closed_receiver
                    && ({
                        normalizer_feedback::expect_condition(!self.method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1848:44");
                        true
                    })
                    && (target.is_none()
                        || matches!(target.as_deref(), Some(E::Ident(name)) if name == "this"))
                {
                    if let Some(field) = callee
                        .filter(|member| !member.is_static())
                        .and_then(|member| super::direct_source_setter_field(self.class, member))
                    {
                        self.check_writable(
                            &E::FieldAccess {
                                target: Box::new(E::Ident("this".into())),
                                field: field.into(),
                            },
                            scope,
                        )?;
                    }
                }
                for (i, arg) in args.iter().enumerate() {
                    let actual = self.expression(arg, scope)?;
                    if let Some((_, element)) = variadic.filter(|(fixed, _)| i >= *fixed) {
                        let label = format!("variadic argument {} of {method}", i + 1);
                        self.check_assignment_narrowing(Some(element), arg, scope, &label)?;
                        self.compatible(Kind::declared(self.program, element), actual, &label)?;
                        continue;
                    }
                    if let Some(callee) = callee {
                        let expected_type = &callee.params()[i].0;
                        if let JavaType::Generic(interface, expected_arguments) = expected_type {
                            if super::specialized_interface(self.program, expected_type).is_some() {
                                if let Some(JavaType::Class(actual_class)) =
                                    self.declared_type(arg, scope)
                                {
                                    if let Some(actual_class) =
                                        self.program.find_class(&actual_class)
                                    {
                                        if ({
                                            if actual_class.interfaces().contains(interface) {
                                                true
                                            } else {
                                                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB static_types:2287:44:2287:89:F", None, None)
                                            }
                                        }) && actual_class.interface_arguments(interface)
                                            != expected_arguments
                                        {
                                            return Err(self.diagnostic(
                                                "NORM-SOURCE-TYPE",
                                                &format!("argument {} of {method} has different type arguments for {interface}", i + 1),
                                            ));
                                        }
                                    } else {
                                        normalizer_feedback::raise(
                                            normalizer_feedback::PanicKind::Unexpected,
                                            "[盲点暴力改写] DFB static_types:2284:44:2284:62:F",
                                            None,
                                            None,
                                        )
                                    }
                                } else {
                                    normalizer_feedback::raise(
                                        normalizer_feedback::PanicKind::Unexpected,
                                        "[盲点暴力改写] DFB static_types:2281:40:2281:75:F",
                                        None,
                                        None,
                                    )
                                }
                            }
                        }
                        let expected = Kind::declared(self.program, expected_type);
                        if computed.is_some()
                            || ({
                                normalizer_feedback::expect_condition(variadic.is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1873:32");
                                false
                            })
                            || callee.is_local_lambda_helper()
                            || self.method.is_local_lambda_helper()
                            || expected.is_boxed()
                            || ({
                                normalizer_feedback::expect_condition(actual.is_boxed(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:1877:32");
                                false
                            })
                            || super::record_array_component(expected_type).is_some()
                        {
                            let label = if computed.is_some() {
                                format!("argument {} of {method}", i + 1)
                            } else {
                                format!("argument {} of local lambda", i + 1)
                            };
                            self.check_assignment_narrowing(
                                Some(expected_type),
                                arg,
                                scope,
                                &label,
                            )?;
                            self.compatible(expected, actual, &label)?;
                        } else {
                            self.compatible(
                                expected,
                                actual,
                                &format!("argument {} of {method}", i + 1),
                            )?;
                        }
                    }
                }
                declared()
            }
            E::New { java_type, args }
                if super::native_text_map_allocation(self.program, java_type) =>
            {
                let JavaType::Generic(allocated, _) = java_type else {
                    normalizer_feedback::unreachable!(
                        "the map allocation was matched by its generic owner"
                    )
                };
                if let Some(target_ty) = target {
                    if !matches!(target_ty, JavaType::Generic(owner, _)
                        if ({ if super::native_text_map_type(self.program, target_ty) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN static_types:2424:28:2424:80:F", None, None) } })
                            && super::native_text_map_owner_assignable(allocated, owner))
                    {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            &format!("{allocated} cannot initialize {target_ty:?}"),
                        ));
                    }
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB static_types:2346:24:2346:39:F",
                        None,
                        None,
                    )
                }
                if !args.is_empty() {
                    return Err(self.diagnostic(
                        "NORM-PROJECT",
                        "a native text map allocation needs the closed empty constructor",
                    ));
                }
                Kind::Ref
            }
            E::New {
                java_type: JavaType::Generic(owner, type_args),
                args,
            } if type_args.is_empty() => {
                let proof = self
                    .program
                    .find_class(owner)
                    .and_then(super::generic_product::prove);
                if let Some(proof) = &proof {
                    if !proof.has_constructor(args.len()) {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            &format!(
                                "generic constructor {owner} needs {} argument(s), got {}",
                                proof.only_arity().map_or_else(
                                    || "a declared number of".into(),
                                    |count| count.to_string()
                                ),
                                args.len()
                            ),
                        ));
                    }
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB static_types:2378:24:2378:35:F",
                        None,
                        None,
                    )
                }
                let mut reference_actuals = Vec::with_capacity(args.len());
                for (index, arg) in args.iter().enumerate() {
                    let kind = self.expression(arg, scope)?;
                    if let Some(formal) = proof
                        .as_ref()
                        .and_then(|proof| proof.argument_type(args.len(), index, &[]))
                    {
                        self.check_product_integral_argument(&formal, arg, kind, scope)?;
                        reference_actuals.push(None);
                        continue;
                    }
                    reference_actuals.push(self.product_reference_actual(owner, arg, kind, scope)?);
                }
                let inferred = super::generic_product::infer_diamond(
                    self.program,
                    owner,
                    target,
                    &reference_actuals,
                )
                .ok_or_else(|| {
                    self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!(
                            "generic constructor {owner} needs a proved reference instantiation"
                        ),
                    )
                })?;
                let product = super::generic_product::instantiated(self.program, &inferred)
                    .expect_invariant("diamond inference retains the checked product");
                for (index, actual) in reference_actuals.iter().enumerate() {
                    let formal = product
                        .argument_type(args.len(), index)
                        .expect_invariant("diamond inference retained constructor arity");
                    if !super::integral(&formal) {
                        self.check_product_reference_argument(actual.as_ref(), &formal)?;
                    }
                }
                self.check_constructor_visibility(&inferred, args.len())?;
                self.product_constructors
                    .borrow_mut()
                    .0
                    .insert(super::CallSiteBindings::site(expr), inferred);
                Kind::Ref
            }
            E::New {
                java_type: ty @ JavaType::Generic(owner, _),
                args,
            } => {
                self.check_constructor_visibility(ty, args.len())?;
                let product = super::generic_product::instantiated(self.program, ty)
                    .ok_or_else(|| self.diagnostic("NORM-SOURCE-TYPE",
                        &format!("generic constructor {owner} needs explicit supported type arguments")))?;
                if !product.has_constructor(args.len()) {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!("generic constructor {owner} has wrong arity"),
                    ));
                }
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.expression(arg, scope)?;
                    let formal = product
                        .argument_type(args.len(), index)
                        .expect_invariant("checked generic product arity");
                    if super::integral(&formal) {
                        self.check_product_integral_argument(&formal, arg, actual, scope)?;
                    } else {
                        let actual = self.product_reference_actual(owner, arg, actual, scope)?;
                        self.check_product_reference_argument(actual.as_ref(), &formal)?;
                    }
                }
                Kind::Ref
            }
            E::New {
                java_type: java_type @ JavaType::Platform(_),
                args,
            } => {
                for arg in args {
                    self.expression(arg, scope)?;
                }
                Kind::declared(self.program, java_type)
            }
            E::New { java_type, args } => {
                let record = match java_type {
                    JavaType::Class(name) => self
                        .program
                        .find_class(name)
                        .filter(|class| class.is_record()),
                    _ => raise(
                        Unexpected,
                        format_args!("admitted constructor has a class type"),
                        None,
                        None,
                    ),
                };
                let source = self.source_class(java_type);
                if source.is_some_and(|class| class.enum_members().is_some()) {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        "an enum cannot be explicitly instantiated",
                    ));
                }
                if source.is_some_and(JavaClass::is_interface) {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        "a source interface cannot be instantiated",
                    ));
                }
                if let Some(class) = source.filter(|class| {
                    let constructors = class
                        .methods()
                        .iter()
                        .filter(|method| method.is_constructor());
                    class.is_record() && constructors.clone().next().is_some()
                        || constructors
                            .filter(|method| method.arity() == args.len())
                            .nth(1)
                            .is_some()
                }) {
                    self.bind_constructor(
                        class,
                        expr,
                        args,
                        scope,
                        "unresolved constructor arity",
                    )?;
                    return Ok(Kind::Ref);
                }
                self.check_constructor_visibility(java_type, args.len())?;
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.expression(arg, scope)?;
                    if let Some(field) = record.and_then(|class| class.fields().get(index)) {
                        let label = format!("record component {}", field.name());
                        self.check_assignment_narrowing(
                            Some(field.java_type()),
                            arg,
                            scope,
                            &label,
                        )?;
                        self.compatible(
                            Kind::declared(self.program, field.java_type()),
                            actual,
                            &label,
                        )?;
                    }
                }
                declared()
            }
            E::ArrayInitializer {
                element_type,
                elements,
            } => {
                for element in elements {
                    let actual = self.expression(element, scope)?;
                    self.compatible(
                        Kind::declared(self.program, element_type),
                        actual,
                        "array initializer",
                    )?;
                    self.check_assignment_narrowing(
                        Some(element_type),
                        element,
                        scope,
                        "array initializer",
                    )?;
                }
                Kind::Sequence
            }
            E::ArrayAllocation { length, .. } => {
                if ({
                    normalizer_feedback::expect_condition(self.expression(length, scope)?.primitive_operand() != Kind::Number, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2047:20");
                    false
                }) || self.integer_width(length, scope) == Some(IntegerWidth::Long)
                {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        "array dimension must have an int-compatible type",
                    ));
                }
                Kind::Sequence
            }
            E::SizedArrayAllocation { dimensions, .. } => {
                self.check_sized_array_dimensions(dimensions, scope)?;
                return Err(self.diagnostic(
                    "NORM-EXPRESSION",
                    "sized multidimensional array storage is not implemented; only direct outer length is observable",
                ));
            }
            E::BinOp { op, left, right } => {
                let (left_source, right_source) = (left.as_ref(), right.as_ref());
                let left = self.expression(left_source, scope)?;
                let right = if matches!(op, B::And | B::Or) {
                    let taken = scope.clone();
                    let right = self.expression(right_source, &taken)?;
                    match (op, left_source) {
                        (B::And, E::Lit(JavaLit::Bool(true)))
                        | (B::Or, E::Lit(JavaLit::Bool(false))) => {
                            merge_blank_locals(scope, &[&taken])
                        }
                        (B::And, E::Lit(JavaLit::Bool(false)))
                        | (B::Or, E::Lit(JavaLit::Bool(true))) => {}
                        _ => merge_blank_locals(scope, &[scope, &taken]),
                    }
                    right
                } else {
                    self.expression(right_source, scope)?
                };
                if matches!(op, B::Eq | B::Ne) && left == Kind::Ref && right == Kind::Ref {
                    if let (Some(JavaType::Class(lhs)), Some(JavaType::Class(rhs))) = (
                        self.declared_type(left_source, scope),
                        self.declared_type(right_source, scope),
                    ) {
                        if let (Some(lhs), Some(rhs)) =
                            (self.program.find_class(&lhs), self.program.find_class(&rhs))
                        {
                            if !lhs.is_interface()
                                && !rhs.is_interface()
                                && !super::related_source_classes(self.program, lhs, rhs)
                            {
                                return Err(self.diagnostic("NORM-SOURCE-TYPE",
                                    &format!("reference comparison has unrelated source classes {} and {}", lhs.full_name(), rhs.full_name())));
                            }
                        }
                    }
                }
                if matches!(op, B::Eq | B::Ne) && left == Kind::Text && right == Kind::Text {
                    let mut declarations = std::collections::BTreeSet::new();
                    if self
                        .literal_text_sources(left_source, scope, &mut declarations)
                        .is_some()
                        && self
                            .literal_text_sources(right_source, scope, &mut declarations)
                            .is_some()
                    {
                        self.call_sites
                            .borrow_mut()
                            .literal_text_comparisons
                            .insert(super::CallSiteBindings::site(expr), declarations);
                    }
                }
                if left == Kind::CalendarDate || right == Kind::CalendarDate {
                    return Err(self.diagnostic("NORM-SOURCE-TYPE",
                        "the calendar-date carrier is a business value; no Java binary operation is admitted for it"));
                }
                if matches!(op, B::ShiftLeft | B::ShiftRight) {
                    return Ok(Kind::Number);
                }
                if *op == B::EagerAnd
                    && left.primitive_operand() == Kind::Number
                    && ({
                        normalizer_feedback::expect_condition(right.primitive_operand() == Kind::Number, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2093:24");
                        true
                    })
                    && ({
                        normalizer_feedback::expect_condition(super::low_bit_mask(left_source, right_source).is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2094:24");
                        true
                    })
                {
                    return Ok(Kind::Number);
                }
                if matches!(op, B::EagerAnd | B::EagerOr | B::EagerXor) {
                    return if ({
                        normalizer_feedback::expect_condition(left.primitive_operand() == Kind::Bool, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2099:31");
                        true
                    }) && right.primitive_operand() == Kind::Bool
                    {
                        Ok(Kind::Bool)
                    } else {
                        Err(self.diagnostic("NORM-SOURCE-TYPE",
                            "eager Java logic needs Boolean operands; integer bit operations need an explicit word-domain contract"))
                    };
                }
                let carrier = left == Kind::DecimalCarrier || right == Kind::DecimalCarrier;
                let text_concat = *op == B::Add && (left == Kind::Text || right == Kind::Text);
                if !text_concat
                    && matches!(op, B::Add | B::Sub | B::Mul | B::Div | B::Mod)
                    && (left.primitive_operand() == Kind::Bool
                        || right.primitive_operand() == Kind::Bool)
                {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        "Java arithmetic requires numeric operands",
                    ));
                }
                if carrier
                    && !text_concat
                    && matches!(
                        op,
                        B::Add | B::Sub | B::Mul | B::Div | B::Mod | B::Lt | B::Le | B::Gt | B::Ge
                    )
                {
                    return Err(self.diagnostic("NORM-DECIMAL-OP",
                        "Java operators do not perform BigDecimal arithmetic; use an explicit decimal operation"));
                }
                if !text_concat && (left.is_native_decimal() || right.is_native_decimal()) {
                    let numeric = left.numeric_union(right).ok_or_else::<String, _>(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2119:75", None, None) })?;
                    return match op {
                        B::Add | B::Sub | B::Mul | B::Div => Ok(numeric),
                        B::Eq | B::Ne | B::Lt | B::Le | B::Gt | B::Ge => Ok(Kind::Bool),
                        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2128:30", None, None),
                    };
                }
                match op {
                    B::And | B::Or => {
                        self.condition(left, "left logical operand")?;
                        self.condition(right, "right logical operand")?;
                        Kind::Bool
                    }
                    B::Eq | B::Ne | B::Lt | B::Le | B::Gt | B::Ge => Kind::Bool,
                    B::Add if text_concat => {
                        if left.is_native_decimal() || right.is_native_decimal() {
                            self.call_sites.borrow_mut().observes_native_decimal_display = true;
                        }
                        let operand = match (left, right) {
                            (Kind::Number, Kind::Text) => Some(left_source),
                            (Kind::Text, Kind::Number) => Some(right_source),
                            _ => None,
                        };
                        if let Some(operand) = operand
                            .filter(|operand| self.uses_decimal_string_conversion(operand, scope))
                        {
                            self.call_sites
                                .borrow_mut()
                                .integer_string_operands
                                .insert(super::CallSiteBindings::site(operand));
                        }
                        Kind::Text
                    }
                    _ if left == Kind::Number
                        && ({
                            normalizer_feedback::expect_condition(right == Kind::Number, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2168:50");
                            true
                        }) =>
                    {
                        Kind::Number
                    }
                    _ => Kind::Unresolved,
                }
            }
            E::Assign {
                target,
                value,
                is_compound,
            } => {
                self.check_induction_expression_write(target, scope)?;
                let ty = self
                    .declared_type(expr, scope)
                    .ok_or_else(|| super::error("NORM-EXPRESSION", self.id))?;
                if super::native_text_map_type(self.program, &ty) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB static_types:2739:20:2739:66:T",
                        None,
                        None,
                    )
                }
                self.assignment(target, value, *is_compound, scope)?;
                Kind::declared(self.program, &ty)
            }
            E::UnaryOp { op, operand } => {
                if matches!(*op, U::PreInc | U::PreDec | U::PostInc | U::PostDec) {
                    self.check_induction_expression_write(operand, scope)?;
                    self.check_writable(operand, scope)?;
                }
                let kind = self.expression(operand, scope)?;
                if kind == Kind::DecimalCarrier {
                    return Err(self.diagnostic(
                        "NORM-DECIMAL-OP",
                        "Java unary operators do not perform BigDecimal arithmetic",
                    ));
                }
                if *op == U::Not {
                    self.condition(kind, "not operand")?;
                    Kind::Bool
                } else if *op == U::Neg
                    && !matches!(
                        kind.primitive_operand(),
                        Kind::Number | Kind::Float | Kind::Double
                    )
                {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        "arithmetic negation requires a numeric operand",
                    ));
                } else {
                    kind
                }
            }
            E::InstanceOf {
                value,
                target,
                binding,
            } => {
                if binding.is_some() {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2212:38", None, None)
                }
                self.instanceof_type(value, target, scope)?
            }
            E::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.condition(self.expression(cond, scope)?, "ternary condition")?;
                let yes_scope = scope.clone();
                let no_scope = scope.clone();
                let yes = self.expression_in_context(then_expr, &yes_scope, target)?;
                let no = self.expression_in_context(else_expr, &no_scope, target)?;
                match cond.as_ref() {
                    E::Lit(JavaLit::Bool(true)) => merge_blank_locals(scope, &[&yes_scope]),
                    E::Lit(JavaLit::Bool(false)) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2232:53", None, None),
                    _ => merge_blank_locals(scope, &[&yes_scope, &no_scope]),
                }
                if [then_expr.as_ref(), else_expr.as_ref()]
                    .into_iter()
                    .any(|arm| self.declared_type(arm, scope) == Some(JavaType::Void))
                {
                    return Err(
                        self.diagnostic("NORM-SOURCE-TYPE", "a conditional arm cannot return void")
                    );
                }
                let boxed_null = match (yes, no) {
                    (Kind::Null, primitive) | (primitive, Kind::Null) => {
                        if primitive.is_boxed() {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2244:66", None, None);
                        }
                        target
                            .map(|ty| Kind::declared(self.program, ty))
                            .filter(|boxed| {
                                boxed.is_boxed() && boxed.primitive_operand() == primitive
                            })
                    }
                    _ => None,
                };
                if let Some(boxed) = boxed_null {
                    boxed
                } else if yes != no && yes.primitive_operand() == no.primitive_operand() {
                    yes.primitive_operand()
                } else if object_target {
                    // A reference conditional in an Object assignment context
                    // can box either value arm. Numeric/Boolean conditionals
                    // retain their Java category; this is not a public union.
                    if yes == Kind::Bool && no == Kind::Bool {
                        Kind::Bool
                    } else {
                        yes.numeric_union(no).unwrap_or(Kind::Ref)
                    }
                } else {
                    if yes.conflicts_with(no) {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            &format!(
                                "branch result type mismatch: then={} else={}",
                                yes.label(),
                                no.label()
                            ),
                        ));
                    }
                    if let (Kind::Sequence, Kind::Sequence) = (yes, no) {
                        match (
                            self.declared_type(then_expr, scope),
                            self.declared_type(else_expr, scope),
                        ) {
                            (Some(JavaType::Array(a)), Some(JavaType::Array(b)))
                                if a != b
                                    && matches!(&*a, JavaType::Primitive(_))
                                    && matches!(&*b, JavaType::Primitive(_)) =>
                            {
                                Kind::Ref
                            }
                            _ => Kind::Sequence,
                        }
                    } else if matches!(
                        (yes, no),
                        (Kind::Null, Kind::Sequence) | (Kind::Sequence, Kind::Null)
                    ) {
                        Kind::Sequence
                    } else if matches!(
                        (yes, no),
                        (Kind::Null, Kind::Text) | (Kind::Text, Kind::Null)
                    ) {
                        Kind::Text
                    } else if matches!((yes, no), (Kind::Null, Kind::Ref) | (Kind::Ref, Kind::Null))
                    {
                        Kind::Ref
                    } else if yes == no {
                        yes
                    } else {
                        yes.numeric_union(no).unwrap_or(Kind::Unresolved)
                    }
                }
            }
            E::Cast {
                target_type,
                operand,
            } => {
                let source = self.expression(operand, scope)?.primitive_operand();
                let JavaType::Primitive(target) = target_type else {
                    if matches!(target_type, JavaType::Class(name) if matches!(name.as_str(), "String" | "java.lang.String"))
                    {
                        if !super::platform_string_type(self.program, target_type)
                            || !(source == Kind::Null
                                || self.declared_type(operand, scope).map_or(
                                    source == Kind::Text,
                                    |ty| {
                                        self.root_object_target(&ty)
                                            || super::platform_string_type(self.program, &ty)
                                    },
                                ))
                        {
                            return Err(self.diagnostic(
                                "NORM-SOURCE-TYPE",
                                "String cast requires a compatible reference value and the platform String target",
                            ));
                        }
                    }
                    return Ok(declared());
                };
                match (target.as_str(), source) {
                    ("int" | "long", Kind::Float | Kind::Double) | ("long", Kind::Number) => Kind::Number,
                    ("int", Kind::Number) => {
                        match self.integer_width(operand, scope) {
                            Some(IntegerWidth::IntFamily) => {}
                            Some(IntegerWidth::Long) => {
                                self.call_sites.borrow_mut().narrowing_int_casts
                                    .insert(super::CallSiteBindings::site(expr));
                            }
                            None => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2309:37", None, None),
                        }
                        Kind::Number
                    }
                    ("long", Kind::Ref) => declared(),
                    ("int" | "long", _) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2314:44", None, None),
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2316:26", None, None),
                }
            }
            E::ArrayAccess { target, index } => {
                if self.expression(target, scope)? != Kind::Sequence {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        "indexed receiver must be a declared array",
                    ));
                }
                if ({
                    normalizer_feedback::expect_condition(self.expression(index, scope)?.primitive_operand() != Kind::Number, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2326:20");
                    false
                }) || self.integer_width(index, scope) == Some(IntegerWidth::Long)
                {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        "array subscript must have an int-compatible type",
                    ));
                }
                declared()
            }
            E::LocalLambda { .. } | E::LocalBoundMethodReference { .. } => raise(
                Unexpected,
                format_args!("source linking eliminates temporary local callable expressions"),
                None,
                None,
            ),
        })
    }

    fn literal_text_sources(
        &self,
        value: &E,
        scope: &Scope,
        declarations: &mut std::collections::BTreeSet<usize>,
    ) -> Option<()> {
        match value {
            E::Lit(JavaLit::Str(_) | JavaLit::StrUnits(_)) => Some(()),
            E::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                self.literal_text_sources(then_expr, scope, declarations)?;
                self.literal_text_sources(else_expr, scope, declarations)
            }
            E::Ident(name) => {
                let binding = scope.get(name)?.reference_local?;
                let locals = self.literal_text_locals.borrow();
                declarations.extend(locals.get(&binding)?.iter().copied());
                declarations.insert(binding);
                Some(())
            }
            _ => None,
        }
    }

    fn remember_literal_text(&self, statement: &S, value: &E, scope: &Scope) {
        let mut declarations = std::collections::BTreeSet::new();
        if self
            .literal_text_sources(value, scope, &mut declarations)
            .is_some()
        {
            self.literal_text_locals
                .borrow_mut()
                .insert(super::CallSiteBindings::site(statement), declarations);
        }
    }

    fn condition(&self, kind: Kind, label: &str) -> Result<(), String> {
        if kind.primitive_operand() != Kind::Bool {
            return Err(self.diagnostic(
                "NORM-SOURCE-TYPE",
                &format!("{label} requires boolean, got {}", kind.label()),
            ));
        }
        Ok(())
    }

    fn product_reference_actual(
        &self,
        owner: &str,
        expression: &E,
        kind: Kind,
        scope: &Scope,
    ) -> Result<Option<JavaType>, String> {
        if kind == Kind::Null {
            return Ok(None);
        }
        self.inferred_local_type(expression, kind, scope)
            .and_then(|ty| super::generic_product::reference_argument(self.program, &ty))
            .map(Some)
            .ok_or_else(|| {
                self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    &format!("generic constructor {owner} needs a supported reference argument"),
                )
            })
    }

    fn check_product_reference_argument(
        &self,
        actual: Option<&JavaType>,
        formal: &JavaType,
    ) -> Result<(), String> {
        if let Some(actual) = actual {
            if !super::generic_product::argument_assignable(self.program, actual, formal) {
                return Err(self.diagnostic("NORM-SOURCE-TYPE",
                    &format!("generic constructor reference argument {actual:?} is incompatible with {formal:?}")));
            }
        }
        Ok(())
    }

    fn check_product_integral_argument(
        &self,
        formal: &JavaType,
        arg: &E,
        actual: Kind,
        scope: &Scope,
    ) -> Result<(), String> {
        let label = "generic constructor argument";
        self.check_assignment_narrowing(Some(formal), arg, scope, label)?;
        self.compatible(Kind::Number, actual, label)
    }

    fn compatible(&self, expected: Kind, actual: Kind, label: &str) -> Result<(), String> {
        let narrows_native = matches!(
            (expected, actual),
            (Kind::Number, Kind::Float | Kind::Double) | (Kind::Float, Kind::Double)
        );
        if narrows_native || expected.conflicts_with(actual) {
            return Err(self.diagnostic(
                "NORM-SOURCE-TYPE",
                &format!(
                    "{label} requires {}, got {}",
                    expected.label(),
                    actual.label()
                ),
            ));
        }
        Ok(())
    }

    // Numeric promotion can produce an int or long from a char operand.
    // A bare char, however, uses Java's character string conversion.
    fn uses_decimal_string_conversion(&self, expr: &E, scope: &Scope) -> bool {
        use super::IntegralSource::{Byte, Int, Long, Short};
        match expr {
            E::Lit(JavaLit::Int(_) | JavaLit::Long(_)) => true,
            E::UnaryOp { op: U::Neg | U::BitNot, .. }
            | E::BinOp { op: B::Add | B::Sub | B::Mul | B::Div | B::Mod | B::ShiftLeft | B::ShiftRight, .. }
            | E::Ternary { .. } => self.integer_width(expr, scope).is_some(),
            E::ScopedLocalValue { declaration, value } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2458:59", None, None),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2464:18", None, None),
        }
    }

    // Source width proves assignment conversion before evaluation. It never
    // changes the normalized, exact business-number representation.
    fn integer_width(&self, expr: &E, scope: &Scope) -> Option<IntegerWidth> {
        match expr {
            E::Lit(JavaLit::Int(_) | JavaLit::Char(_)) => Some(IntegerWidth::IntFamily),
            E::Lit(JavaLit::Long(_)) => Some(IntegerWidth::Long),
            E::ScopedLocalValue { declaration, value } => {
                self.integer_width(value, &self.scoped_declaration(declaration, scope).ok()?)
            }
            E::UnaryOp {
                op: U::Neg | U::PreInc | U::PreDec | U::PostInc | U::PostDec,
                operand,
            } => self.integer_width(operand, scope),
            E::BinOp {
                op: B::Add | B::Sub | B::Mul | B::Div | B::Mod,
                left,
                right,
            } => Some(
                self.integer_width(left, scope)?
                    .promote(self.integer_width(right, scope)?),
            ),
            E::Ternary {
                then_expr,
                else_expr,
                ..
            } => Some(
                self.integer_width(then_expr, scope)?
                    .promote(self.integer_width(else_expr, scope)?),
            ),
            E::Ident(_)
            | E::ArrayAccess { .. }
            | E::FieldAccess { .. }
            | E::MethodCall { .. }
            | E::Assign { .. }
            | E::Cast { .. }
            | E::BinOp {
                op: B::EagerAnd | B::ShiftLeft | B::ShiftRight,
                ..
            }
            | E::UnaryOp { op: U::BitNot, .. } => {
                IntegerWidth::declared(&self.declared_type(expr, scope)?)
            }
            _ => None,
        }
    }

    // Only literal expressions and their unary signs are proved here.
    // Wrapping is Java compile-time evidence, never business execution.
    fn signed_int_literal(expr: &E) -> Option<i32> {
        match expr {
            E::Lit(JavaLit::Int(value)) => Some(*value),
            E::Lit(JavaLit::Char(value)) => Some(i32::from(*value)),
            E::UnaryOp {
                op: U::Neg,
                operand,
            } => Self::signed_int_literal(operand).map(i32::wrapping_neg),
            _ => None,
        }
    }

    fn check_assignment_narrowing(
        &self,
        expected: Option<&JavaType>,
        value: &E,
        scope: &Scope,
        label: &str,
    ) -> Result<(), String> {
        if expected.is_some_and(|ty| !self.root_object_target(ty))
            && self
                .declared_type(value, scope)
                .is_some_and(|ty| self.root_object_target(&ty))
        {
            let problem = if matches!(expected, Some(JavaType::Primitive(_))) {
                "cannot implicitly unbox Object to a primitive"
            } else {
                "cannot implicitly narrow Object to the declared reference type"
            };
            return Err(self.diagnostic("NORM-SOURCE-TYPE", &format!("{label} {problem}")));
        }
        use super::{BoxedScalar, IntegralSource};
        let source = self.declared_type(value, scope);
        if let (Some(target @ JavaType::Class(_)), Some(actual @ JavaType::Class(_))) =
            (expected, source.as_ref())
        {
            if let (Some(target_class), Some(actual_class)) =
                (self.source_class(target), self.source_class(actual))
            {
                if !super::source_class_chain(self.program, actual_class).any(|class| {
                    class.full_name() == target_class.full_name()
                        || super::implements_specialization(self.program, class, target)
                }) {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!(
                            "{label} requires {}, got {}",
                            target_class.full_name(),
                            actual_class.full_name(),
                        ),
                    ));
                }
            }
        }
        if let Some(enum_type) = expected.filter(|ty| {
            self.source_class(ty)
                .is_some_and(|class| class.enum_members().is_some())
        }) {
            if ({
                normalizer_feedback::expect_condition(!matches!(value, E::Lit(JavaLit::Null)), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2571:16");
                true
            }) && ({
                normalizer_feedback::expect_condition(source.as_ref() != Some(enum_type), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2571:59");
                false
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2571:94", None, None)
            }
        }
        if let (Some(JavaType::Array(wanted)), Some(JavaType::Array(actual))) =
            (expected, source.as_ref())
        {
            if wanted != actual
                && (matches!(wanted.as_ref(), JavaType::Primitive(_))
                    || matches!(actual.as_ref(), JavaType::Primitive(_)))
            {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    &format!("{label}: Java array element type differs from the declared array"),
                ));
            }
        }
        if let Some(wanted) = expected.and_then(super::record_array_component) {
            if ({
                normalizer_feedback::expect_condition(!matches!(value, E::Lit(JavaLit::Null)), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2579:16");
                true
            }) && !source
                .as_ref()
                .and_then(super::record_array_component)
                .is_some_and(|actual| {
                    super::reference_component_assignable(self.program, actual, wanted)
                })
            {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    &format!("{label} needs an array with an assignable declared component"),
                ));
            }
        }
        if expected.and_then(super::boxed_scalar) == Some(BoxedScalar::Integer)
            && (matches!(value, E::Lit(JavaLit::Char(_)))
                || matches!(
                    source.as_ref().and_then(super::integral_source),
                    Some(IntegralSource::Byte | IntegralSource::Short | IntegralSource::Char)
                ))
        {
            return Err(self.diagnostic(
                "NORM-SOURCE-TYPE",
                &format!("{label} cannot box a different Java primitive as Integer"),
            ));
        }
        if source.as_ref().and_then(super::boxed_scalar) == Some(BoxedScalar::Integer)
            && matches!(
                expected.and_then(super::integral_source),
                Some(IntegralSource::Byte | IntegralSource::Short | IntegralSource::Char)
            )
        {
            return Err(self.diagnostic(
                "NORM-SOURCE-TYPE",
                &format!("{label} cannot narrow a Java Integer during unboxing"),
            ));
        }
        if expected.and_then(IntegerWidth::declared) == Some(IntegerWidth::IntFamily)
            && self.integer_width(value, scope) == Some(IntegerWidth::Long)
        {
            let mut detail = format!("{label} cannot implicitly narrow a long expression");
            if let Some(literal) = super::fixed_for::literal(value) {
                detail.push_str(&format!(" (literal {literal})"));
            }
            return Err(self.diagnostic("NORM-SOURCE-TYPE", &detail));
        }
        if let (Some(JavaType::Primitive(name)), Some(literal)) =
            (expected, Self::signed_int_literal(value))
        {
            let fits = match name.as_str() {
                "byte" => i8::try_from(literal).is_ok(),
                "short" => i16::try_from(literal).is_ok(),
                "char" => u16::try_from(literal).is_ok(),
                _ => true,
            };
            if !fits {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    &format!(
                        "{label}: integral literal {literal} is outside the Java {name} range"
                    ),
                ));
            }
        }
        // Assigning a final field in a static block does not make it a Java
        // constant variable. The same restriction already applies to locals.
        if let (Some(JavaType::Primitive(target)), Some(JavaType::Primitive(source))) =
            (expected, source.as_ref())
        {
            if matches!(
                (source.as_str(), target.as_str()),
                ("int", "byte" | "short" | "char")
                    | ("short", "byte" | "char")
                    | ("byte", "char")
                    | ("char", "byte" | "short")
            ) {
                let nonconstant = match value {
                    E::Ident(name) if ({ normalizer_feedback::expect_condition(scope.contains_key(name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2653:39"); true }) => scope
                        .get(name)
                        .filter(|binding| !binding.initialized_final)
                        .map(|_| name.as_str()),
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2657:26", None, None),
                };
                if let Some(name) = nonconstant {
                    return Err(self.diagnostic("NORM-SOURCE-TYPE", &format!(
                        "{label}: nonconstant {source} binding {name} cannot implicitly narrow to Java {target}")));
                }
            }
        }
        Ok(())
    }

    fn check_static_assembly_write(&self, target: &E, scope: &Scope) {
        let Some(assembly) = self.assembly else {
            return;
        };
        let name = match target {
            E::Ident(name) if !scope.contains_key(name) => name,
            E::FieldAccess { field, .. } => field,
            _ => return,
        };
        normalizer_feedback::expect_condition(
            !assembly.assembly_fields.contains(name),
            true,
            "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2678:12",
        );
    }

    fn check_writable(&self, target: &E, scope: &Scope) -> Result<(), String> {
        self.check_unbounded_parameter_use(target)?;
        self.check_static_assembly_write(target, scope);

        if matches!(target, E::Ident(name) if scope.get(name).is_some_and(|binding| binding.readonly_loop_slot))
        {
            return Err(self.diagnostic(
                "NORM-LOOP",
                "a loop body cannot modify the counter or the acquired bound used in its finite proof",
            ));
        }
        if let Some(field) = self.constant_field(target, scope) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2715:65", None, None)
        }
        if self.closed_receiver && !self.method.is_constructor() && !self.method.is_static() {
            if let Some(assembly) = self
                .assembly
                .filter(|r| !r.startup_setters.contains(self.id))
            {
                if let Some(field) = super::source_ports::receiver(target)
                    .filter(|field| !matches!(target, E::Ident(_)) || !scope.contains_key(*field))
                {
                    if assembly
                        .dependency(&self.class.full_name(), field)
                        .is_some()
                    {
                        return Err(self.diagnostic("NORM-ENTRY-ASSEMBLY",
                            "a live receiver write requires a state contract, not its startup binding"));
                    }
                }
            }
        }
        if let E::FieldAccess {
            target: value,
            field,
        } = target
        {
            if self.enum_member(value, field, scope).is_some() {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2744:64", None, None)
            }
            if field == "length"
                && self
                    .declared_type(value, scope)
                    .is_some_and(|ty| matches!(ty, JavaType::Array(_)))
            {
                return Err(self.diagnostic("NORM-SOURCE-TYPE", "cannot update final array length"));
            }
            if self.declared_type(value, scope).is_some_and(|ty| {
                super::generic_product::instantiated(self.program, &ty).is_some()
                    && self
                        .source_class(&ty)
                        .and_then(|class| super::source_field(self.program, class, field))
                        .is_some_and(|(_, member)| member.is_final())
            }) {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    &format!("cannot update final generic product field {field}"),
                ));
            }
            if let Some(JavaType::Class(owner)) = self.declared_type(value, scope) {
                if let Some((declaration, member)) = self
                    .program
                    .find_class(&owner)
                    .and_then(|class| super::source_field(self.program, class, field))
                {
                    let in_own_constructor = self.method.is_constructor()
                        && ({
                            normalizer_feedback::expect_condition(self.initializer_fields_before.get().is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2776:28");
                            true
                        })
                        && declaration.full_name() == self.class.full_name()
                        && matches!(value.as_ref(), E::Ident(name) if name == "this");
                    if !in_own_constructor && super::source_ports::marked(declaration, member) {
                        return Err(self.diagnostic("NORM-EXTERNAL-FIELD",
                                &format!("external receiver {field} cannot be reassigned after its certified assembly")));
                    }
                    if member.is_final() && (!in_own_constructor || member.has_initializer()) {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            &format!("cannot update final field {field}"),
                        ));
                    }
                }
            }
        }
        if let E::Ident(name) = target {
            if !scope.contains_key(name)
                && !self.method.is_constructor()
                && self.class.fields().iter().any(|field| {
                    field.name() == name && super::source_ports::marked(self.class, field)
                })
            {
                return Err(self.diagnostic("NORM-EXTERNAL-FIELD",
                    &format!("external receiver {name} cannot be reassigned after its certified assembly")));
            }
            if !scope.contains_key(name)
                && super::source_field(self.program, self.class, name).is_some_and(|(owner, field)| {
                    field.is_final()
                        && (!self.method.is_constructor()
                            || ({ normalizer_feedback::expect_condition(self.initializer_fields_before.get().is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2806:32"); false })
                            || ({ normalizer_feedback::expect_condition(owner.full_name() != self.class.full_name(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2807:32"); false })
                            || field.has_initializer())
                })
            {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    &format!("cannot update final field {name}"),
                ));
            }
            if scope
                .get(name)
                .and_then(Binding::blank_state)
                .is_some_and(|blank| {
                    blank.is_final && !blank.assigned_on_some_path && blank.first_write_needs_proof
                })
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2818:16", None, None)
            }
            if scope.get(name).is_some_and(|binding| {
                binding.initialized_final
                    || binding
                        .blank_state()
                        .is_some_and(|blank| blank.is_final && blank.assigned_on_some_path)
            }) {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    &format!(
                        "cannot update final {} {name}",
                        if self.method.is_final_parameter(name) {
                            "parameter"
                        } else {
                            "local"
                        }
                    ),
                ));
            }
            if let Some(binding) = scope.get(name) {
                if binding.caught_completion.is_some() {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2844:56", None, None)
                }
                if let Some(id) = binding.reference_local {
                    let first_assignment = binding.blank_state().is_some_and(|blank| {
                        ({
                            if !blank.assigned_on_some_path {
                                true
                            } else {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFB static_types:3445:25:3445:53:F",
                                    None,
                                    None,
                                )
                            }
                        }) && !blank.first_write_needs_proof
                    });
                    if !first_assignment {
                        self.reassigned_reference_locals.borrow_mut().insert(id);
                    }
                }
            }
        }
        Ok(())
    }

    fn native_text_map_source(&self, target: &JavaType, source: &E, scope: &Scope) -> bool {
        match source {
            E::New { .. } | E::Lit(JavaLit::Null) => true,
            E::Ident(source) => {
                let Some(slot) = scope.get(source) else {
                    return false;
                };
                matches!((&slot.ty, target), (JavaType::Generic(actual, _), JavaType::Generic(target, _))
                    if ({ if super::native_text_map_type(self.program, &slot.ty) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN static_types:3556:24:3556:75:F", None, None) } })
                        && super::native_text_map_owner_assignable(actual, target))
            }
            _ => false,
        }
    }

    fn text_map_binding_error(&self, target: &JavaType, source: &E, scope: &Scope) -> String {
        if let E::Ident(name) = source {
            if let Some(binding) = scope.get(name) {
                if super::native_text_map_type(self.program, &binding.ty) {
                    return self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!(
                            "declared map type {:?} cannot initialize or assign to {target:?}",
                            binding.ty
                        ),
                    );
                }
                if ({
                    if super::platform_string_type(self.program, &binding.ty) {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFN static_types:3575:20:3575:74:F",
                            None,
                            None,
                        )
                    }
                }) {
                    return self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!("{name} is declared String, not {target:?}"),
                    );
                }
            } else if ({
                if self.binding(name, scope).is_none() {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN static_types:3581:23:3581:58:F",
                        None,
                        None,
                    )
                }
            }) {
                return self.diagnostic("NORM-SOURCE-NAME", &format!("undeclared value {name}"));
            }
        }
        if let (E::MethodCall { method, .. }, Some(ty)) =
            (source, self.declared_type(source, scope))
        {
            if ({
                if super::platform_string_type(self.program, &ty) {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB static_types:3488:16:3488:62:F",
                        None,
                        None,
                    )
                }
            }) {
                return self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    &format!("{method} returns String, not {target:?}"),
                );
            }
        } else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFB static_types:3485:16:3485:56:F",
                None,
                None,
            )
        }
        normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFE java-native-map-declared-source",
            None,
            None,
        )
    }

    fn assignment(
        &self,
        target: &E,
        value: &E,
        is_compound: bool,
        scope: &Scope,
    ) -> Result<(), String> {
        self.check_writable(target, scope)?;
        let expected = match target {
            E::Ident(name)
                if !is_compound
                    && (scope.contains_key(name)
                        || self.initializer_fields_before.get().is_some()) =>
            {
                // An initializer may assign to a later field by name. Only a
                // read of its old value is subject to the forward-reference rule.
                Kind::declared(self.program, self.binding(name, scope).ok_or_else::<String, _>(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2876:86", None, None) })?)
            }
            _ => self.expression(target, scope)?,
        };
        let target_type = self.declared_type(target, scope);
        if let Some(ty) = &target_type {
            if super::native_text_map_type(self.program, ty) {
                if is_compound {
                    return Err(self.diagnostic(
                        "NORM-SOURCE-TYPE",
                        &format!("compound assignment (such as +=) cannot update a {ty:?}"),
                    ));
                }
                if ({
                    if !matches!(target, E::Ident(name) if ({ if scope.contains_key(name) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN static_types:3671:60:3671:84:F", None, None) } }))
                    {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFB static_types:3530:20:3530:81:T",
                            None,
                            None,
                        )
                    } else {
                        false
                    }
                }) || !self.native_text_map_source(ty, value, scope)
                {
                    return Err(self.text_map_binding_error(ty, value, scope));
                }
            }
        }
        let actual = self.expression_in_context(
            value,
            scope,
            if is_compound {
                None
            } else {
                target_type.as_ref()
            },
        )?;
        if let (Some(JavaType::Primitive(ty)), E::MethodCall { method, .. }) = (&target_type, value)
        {
            if self.call_sites.borrow().native_map_member(value) {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    &format!("{method} returns String, not {ty}"),
                ));
            }
        }
        if is_compound && expected == Kind::Number && actual.is_native_decimal() {
            let integral_array_slot = matches!(target, E::ArrayAccess { .. })
                && target_type.as_ref().is_some_and(super::integral);
            let integral_decimal_field = matches!(target, E::FieldAccess { .. })
                && super::field_compound_rhs(value)
                    .and_then(|(op, rhs)| super::integral_decimal_compound_operand(op, rhs))
                    .is_some();
            if integral_array_slot
                || ({
                    normalizer_feedback::expect_condition(integral_decimal_field, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2899:41");
                    true
                })
            {
                return Ok(());
            }
        }
        if let Some(target_ty) = target_type {
            if super::generic_product::instantiated(self.program, &target_ty).is_some()
                && ({
                    normalizer_feedback::expect_condition(!matches!(value, E::Lit(JavaLit::Null)), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2905:20");
                    true
                })
                && !self.declared_type(value, scope).is_some_and(|actual| {
                    super::generic_product::assignable_to_specialization(
                        self.program,
                        &actual,
                        &target_ty,
                    )
                })
            {
                return Err(self.diagnostic(
                    "NORM-SOURCE-TYPE",
                    "generic product assignment does not match the declared nominal specialization",
                ));
            }
        }
        let label = match target {
            E::Ident(name) => format!("assignment to {name}"),
            E::FieldAccess { field, .. } => format!("assignment to {field}"),
            _ => "assignment".into(),
        };
        if !is_compound {
            let target_type = self.declared_type(target, scope);
            self.check_assignment_narrowing(target_type.as_ref(), value, scope, &label)?;
            if matches!(target, E::ArrayAccess { target, .. }
                if self.declared_type(target, scope).as_ref().and_then(super::record_array_component).is_some())
                && ({
                    normalizer_feedback::expect_condition(!matches!(value, E::Lit(JavaLit::Null)), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2926:20");
                    true
                })
                && ({
                    normalizer_feedback::expect_condition(!self.declared_type(value, scope).as_ref().zip(target_type.as_ref())
                    .is_some_and(|(source, target)| {
                        super::reference_component_assignable(self.program, source, target)
                    }), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2927:20");
                    false
                })
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:2931:13", None, None)
            }
        }
        self.compatible(expected, actual, &label)?;
        if let E::Ident(name) = target {
            if let Some(blank) = scope.get(name).and_then(|binding| binding.blank.as_ref()) {
                // The RHS may itself have completed the first write.
                self.check_writable(target, scope)?;
                blank.set(BlankLocal {
                    assigned_on_every_path: true,
                    assigned_on_some_path: true,
                    ..blank.get()
                });
            }
        }
        if let (true, Kind::Number, E::Ident(name)) = (is_compound, actual, target) {
            use super::IntegralSource;
            use normalizer_ir::carrier::NarrowIntegerStorage;
            let storage = match scope
                .get(name)
                .and_then(|local| super::integral_source(&local.ty))
            {
                Some(IntegralSource::Byte) => Some(NarrowIntegerStorage::SignedByte),
                Some(IntegralSource::Short) => Some(NarrowIntegerStorage::SignedShort),
                Some(IntegralSource::Char) => Some(NarrowIntegerStorage::UnsignedChar),
                _ => None,
            };
            if let Some(storage) = storage {
                self.call_sites
                    .borrow_mut()
                    .compound_local_storage
                    .insert(super::CallSiteBindings::site(value), storage);
            }
        }
        Ok(())
    }

    // Child scopes start with the currently visible parameters/locals.
    // Fields are resolved separately and may be hidden by a local name.
    fn check_local_name(&self, name: &str, scope: &Scope) -> Result<(), String> {
        if scope.contains_key(name) {
            return Err(self.diagnostic(
                "NORM-SOURCE-NAME",
                &format!("duplicate local declaration {name} overlaps a visible binding"),
            ));
        }
        Ok(())
    }

    fn prove_initialized_counter(
        &self,
        header: &super::fixed_for::FixedFor<'_>,
        body: &[S],
        scope: &Scope,
    ) -> Result<(), String> {
        let name = header.counter;
        let not_proven = |detail: &str| {
            crate::preprocess::required(
                "NORM-LOOP",
                self.id,
                detail,
                "保留合法源码；对于固定循环，计数器必须在可证范围内单向前进。",
            )
        };
        let inspected = scope
            .get(name)
            .filter(|binding| binding.initialized())
            .and_then(|binding| match &binding.ty {
                JavaType::Primitive(ty) => Some(ty.as_str()),
                _ => raise(
                    Unexpected,
                    "coverage blind spot: java-frontend/src/admission/static_types.rs:1480:1",
                    None,
                    None,
                ),
            });
        let narrow = match inspected {
            Some(kind @ ("float" | "double")) => {
                let precision = if kind == "float" { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3003:52", None, None) } else { 53 };
                if !header.fits_native_decimal(precision) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3004:59", None, None) }
                return Ok(());
            }
            Some("int" | "long") => false,
            Some("short") => {
                // The already-checked assignment proves the start fits short.
                if i16::try_from(header.start + header.count * header.step).is_err() {
                    return Err(not_proven(
                        "short loop counter may overflow before its final update",
                    ));
                }
                true
            }
            _ => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3021:18", None, None) }
        };
        if header.count > 0 && !super::fixed_for::closed_assignment_counter(body, name, !narrow) {
            return Err(not_proven(&format!(
                "unproved write to induction counter {name}"
            )));
        }
        Ok(())
    }

    fn receiver_free_construction_value(&self, value: &E, scope: &Scope) -> bool {
        construction_expr(
            value,
            &|name| scope.contains_key(name),
            &|_| false,
            &|call| {
                let E::MethodCall {
                    target,
                    method,
                    args,
                } = call
                else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3037:68", None, None)
                };
                let target = target.as_deref();
                // Explicit delegation may acquire receiver-free locals
                // or call a closed static declaration. It cannot read the
                // current object or an arbitrary receiver expression.
                if !target.is_none_or(|target| {
                    matches!(target, E::Ident(name) if scope.contains_key(name)
                        || self.program.find_class(name).is_some())
                }) {
                    return false;
                }
                self.exact_method(target, method, args, scope)
                    .map(|(_, member)| member)
                    .or_else(|| self.method(target, method, args, scope, call))
                    .is_some_and(JavaMethod::is_static)
            },
        )
    }

    fn block(&self, body: &[S], scope: &mut Scope) -> Result<(), String> {
        // The outer constructor starts with parameter bindings. Restrict
        // the subset before explicit delegation to receiver-free operations.
        let explicit = self
            .method
            .is_constructor()
            .then(|| {
                body.iter().position(|statement| {
                    matches!(
                        statement,
                        S::ThisConstructor(_) | S::SuperConstructor(_) | S::ObjectSuperConstructor
                    )
                })
            })
            .flatten();
        for (index, statement) in body.iter().enumerate() {
            if explicit.is_some_and(|at| index < at) {
                let safe = |value: &E| self.receiver_free_construction_value(value, scope);
                let checked = match statement {
                    S::VarDecl {
                        java_type: JavaType::Primitive(_),
                        initializer: Some(value),
                        ..
                    } => safe(value),
                    S::Assign {
                        target: E::Ident(name),
                        value,
                        ..
                    } => scope.contains_key(name) && safe(value),
                    S::ExprStmt(value @ E::MethodCall { .. }) => safe(value),
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3088:26", None, None),
                };
                if !checked {
                    return Err(self.diagnostic("NORM-SOURCE-TYPE",
                        "constructor prologue requires receiver-free scalar locals or static calls before explicit delegation"));
                }
            }
            match statement {
                S::VarDecl {
                    java_type,
                    name,
                    initializer: Some(value),
                    is_final,
                    nullable,
                    ..
                } if java_type.is_inferred_local() => {
                    self.check_local_name(name, scope)?;
                    if uses_inferred_name(value, name) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3099:56", None, None)
                    }
                    // An allocation with explicit, admitted map type arguments
                    // determines the type of this var slot without a target.
                    // An untyped diamond does not establish the text contract.
                    let explicit_map = match value {
                        E::New { java_type, .. }
                            if super::native_text_map_allocation(self.program, java_type)
                                && ({
                                    if super::native_text_map_type(self.program, java_type) {
                                        true
                                    } else {
                                        normalizer_feedback::raise(
                                            normalizer_feedback::PanicKind::Unexpected,
                                            "[盲点暴力改写] DFB static_types:3803:36:3803:88:F",
                                            None,
                                            None,
                                        )
                                    }
                                }) =>
                        {
                            Some(java_type)
                        }
                        _ => None,
                    };
                    let actual = self.expression_in_context(value, scope, explicit_map)?;
                    let ty = self
                        .inferred_local_type(value, actual, scope)
                        .ok_or_else(|| {
                            self.diagnostic(
                                "NORM-SOURCE-TYPE",
                                "var initializer has no supported standalone source type",
                            )
                        })?;
                    if nullable.is_some() && matches!(ty, JavaType::Primitive(_)) {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            "nullable local requires a reference type",
                        ));
                    }
                    self.remember_literal_text(statement, value, scope);
                    scope.insert(
                        name.clone(),
                        Binding {
                            reference_local: matches!(&ty, JavaType::Class(_))
                                .then(|| super::CallSiteBindings::site(statement)),
                            ty,
                            initialized_final: *is_final,
                            initialized_local: true,
                            fixed_counter: false,
                            readonly_loop_slot: false,
                            caught_completion: None,
                            blank: None,
                        },
                    );
                }
                S::VarDecl {
                    java_type,
                    name,
                    initializer,
                    is_final,
                    ..
                } => {
                    self.check_local_name(name, scope)?;
                    if super::private_interface_type_parameter(self.class, self.method, java_type) {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3123:100", None, None)
                    }
                    if let Some(value) = initializer {
                        if super::native_text_map_type(self.program, java_type)
                            && !self.native_text_map_source(java_type, value, scope)
                        {
                            return Err(self.text_map_binding_error(java_type, value, scope));
                        }
                        let actual = self.expression_in_context(value, scope, Some(java_type))?;
                        if super::generic_product::instantiated(self.program, java_type).is_some()
                            && !matches!(value, E::Lit(JavaLit::Null))
                            && ({
                                normalizer_feedback::expect_condition(!self.declared_type(value, scope).is_some_and(|actual|
                                super::generic_product::assignable_to_specialization(self.program, &actual, java_type)), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3133:32");
                                false
                            })
                        {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3135:25", None, None)
                        }
                        let label = format!("initializer for {name}");
                        self.check_assignment_narrowing(Some(java_type), value, scope, &label)?;
                        self.compatible(Kind::declared(self.program, java_type), actual, &label)?;
                        self.remember_literal_text(statement, value, scope);
                    }
                    scope.insert(
                        name.clone(),
                        Binding {
                            reference_local: matches!(java_type, JavaType::Class(_))
                                .then(|| super::CallSiteBindings::site(statement)),
                            ty: java_type.clone(),
                            initialized_final: *is_final && initializer.is_some(),
                            initialized_local: initializer.is_some(),
                            fixed_counter: false,
                            readonly_loop_slot: false,
                            caught_completion: None,
                            blank: (initializer.is_none()
                                && super::initializer_directive(
                                    java_type,
                                    name,
                                    &body[index + 1..],
                                )
                                .is_none_or(|directive| {
                                    use normalizer_ir::local::LocalIr;
                                    matches!(
                                        directive,
                                        LocalIr::Relation(_)
                                            | LocalIr::IntegerRange(_)
                                            | LocalIr::MemberChoice { .. }
                                            | LocalIr::SqlWrite(_)
                                    )
                                }))
                            .then_some(Cell::new(BlankLocal {
                                assigned_on_every_path: false,
                                assigned_on_some_path: false,
                                is_final: *is_final,
                                first_write_needs_proof: false,
                            })),
                        },
                    );
                }
                S::ObjectSuperConstructor => {}
                S::ThisConstructor(args) | S::SuperConstructor(args) => {
                    let superclass = matches!(statement, S::SuperConstructor(_));
                    for arg in args {
                        if !self.receiver_free_construction_value(arg, scope) {
                            return Err(self.diagnostic(
                                "NORM-SOURCE-TYPE",
                                "explicit constructor delegation requires receiver-free arguments before initialization",
                            ));
                        }
                    }
                    let (owner, missing) = if superclass {
                        let missing = "unresolved superclass constructor";
                        let owner = self
                            .class
                            .supertype()
                            .and_then(|parent| self.program.find_class(parent))
                            .ok_or_else(|| self.diagnostic("NORM-UNBOUND-CALL", missing))?;
                        (owner, missing)
                    } else {
                        (self.class, "unresolved same-class constructor")
                    };
                    self.bind_constructor(owner, statement, args, scope, missing)?;
                }
                S::Assign {
                    target,
                    value,
                    is_compound,
                } => {
                    self.assignment(target, value, *is_compound, scope)?;
                }
                S::Return(Some(value)) => {
                    let return_type = self.method.return_type();
                    if matches!(return_type, JavaType::Void) {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            "void completion cannot return a value",
                        ));
                    }
                    let actual = self.expression_in_context(value, scope, Some(return_type))?;
                    self.check_assignment_narrowing(Some(return_type), value, scope, "return")?;
                    self.compatible(Kind::declared(self.program, return_type), actual, "return")?;
                }
                S::Return(None) => {
                    if !matches!(self.method.return_type(), JavaType::Void) {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            "a value-returning method cannot use bare return",
                        ));
                    }
                }
                S::If {
                    cond,
                    then_block,
                    else_block,
                } => {
                    let pattern = cond.leading_type_pattern();
                    if let Some(pattern) = &pattern {
                        if !super::platform_string_type(self.program, pattern.target)
                            && ({
                                normalizer_feedback::expect_condition(!self.source_class(pattern.target).is_some_and(JavaClass::is_record), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3212:32");
                                false
                            })
                        {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3213:25", None, None)
                        }
                        self.instanceof_type(pattern.operand, pattern.target, scope)?;
                        self.check_local_name(pattern.name, scope)?;
                    } else {
                        self.condition(self.expression(cond, scope)?, "if condition")?;
                    }
                    let mut yes = scope.clone();
                    let mut no = scope.clone();
                    if let Some(pattern) = pattern {
                        let binding = Binding {
                            ty: if super::platform_string_type(self.program, pattern.target) {
                                JavaType::Class("java.lang.String".into())
                            } else {
                                pattern.target.clone()
                            },
                            reference_local: None,
                            initialized_final: false,
                            initialized_local: true,
                            fixed_counter: false,
                            readonly_loop_slot: false,
                            caught_completion: None,
                            blank: None,
                        };
                        let matched = if pattern.matched_when_true {
                            &mut yes
                        } else {
                            &mut no
                        };
                        matched.insert(pattern.name.to_owned(), binding.clone());
                        for (guard, _) in &pattern.guards {
                            self.condition(
                                self.expression(guard, matched)?,
                                "short-circuit pattern condition",
                            )?;
                        }
                        if S::pattern_in_continuation(
                            pattern.matched_when_true,
                            then_block,
                            else_block.as_deref(),
                        ) {
                            scope.insert(pattern.name.to_owned(), binding);
                        }
                    }
                    self.block(then_block, &mut yes)?;
                    let other = else_block.as_deref().unwrap_or_default();
                    self.block(other, &mut no)?;
                    let mut continuing = Vec::new();
                    if !matches!(cond, E::Lit(JavaLit::Bool(false)))
                        && S::block_can_complete(then_block) != Some(false)
                    {
                        continuing.push(&yes);
                    }
                    if !matches!(cond, E::Lit(JavaLit::Bool(true)))
                        && S::block_can_complete(other) != Some(false)
                    {
                        continuing.push(&no);
                    }
                    merge_blank_locals(scope, &continuing);
                }
                S::Switch {
                    selector,
                    cases,
                    default,
                    default_accepts_null,
                    fall_through,
                    yields_value,
                } => {
                    let (actual, width, target) = if let Some((name, _)) =
                        super::source_local_update(selector)
                    {
                        use super::IntegralSource;
                        use normalizer_ir::carrier::NarrowIntegerStorage;
                        let binding = scope
                            .get(name)
                            .filter(|binding| binding.initialized())
                            .ok_or_else(|| {
                                self.diagnostic(
                                    "NORM-SOURCE-TYPE",
                                    "switch update requires an initialized local int binding",
                                )
                            })?;
                        let storage = match super::integral_source(&binding.ty) {
                            Some(IntegralSource::Byte) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3271:59", None, None),
                            Some(IntegralSource::Short) => Some(NarrowIntegerStorage::SignedShort),
                            Some(IntegralSource::Char) => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3273:59", None, None),
                            Some(IntegralSource::Int) => None,
                            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3275:34", None, None),
                        };
                        self.check_writable(&E::Ident(name.into()), scope)?;
                        if let Some(storage) = storage {
                            self.call_sites
                                .borrow_mut()
                                .switch_update_storage
                                .insert(super::CallSiteBindings::site(selector), storage);
                        }
                        (
                            Kind::Number,
                            Some(IntegerWidth::IntFamily),
                            Some(binding.ty.clone()),
                        )
                    } else {
                        (
                            self.expression(selector, scope)?,
                            self.integer_width(selector, scope),
                            self.declared_type(selector, scope),
                        )
                    };
                    let text = actual == Kind::Text
                        && target
                            .as_ref()
                            .is_none_or(|ty| super::platform_string_type(self.program, ty));
                    let members = target
                        .as_ref()
                        .and_then(|ty| self.source_class(ty))
                        .and_then(JavaClass::enum_members);
                    if !text
                        && members.is_none()
                        && (actual != Kind::Number || width != Some(IntegerWidth::IntFamily))
                    {
                        return Err(self.diagnostic("NORM-SOURCE-TYPE",
                            "switch selector requires a proven byte, short, char or int value or native String, or a declared enum"));
                    }
                    if *default_accepts_null && !text && members.is_none() {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            "case null, default requires a supported String or source enum selector",
                        ));
                    }
                    let mut member_labels = 0;
                    let groups = simulator_parser::ast::SwitchFallThrough::ordered_groups(
                        fall_through.as_ref(),
                        cases,
                        default,
                        *default_accepts_null,
                    );
                    let mut group_scopes = Vec::with_capacity(groups.len());
                    let mut case_locals = Scope::new();
                    let mut exhaustive = false;
                    for (index, (labels, body)) in groups.into_iter().enumerate() {
                        exhaustive |= labels.is_none();
                        for label in labels.unwrap_or_default() {
                            if let Some(members) = members {
                                match label {
                                    E::Ident(name) if members.contains(name) => member_labels += 1,
                                    E::Lit(JavaLit::Null) => {}
                                    _ => {
                                        return Err(self.diagnostic(
                                            "NORM-SOURCE-TYPE",
                                            "switch enum case must name a declared member or null",
                                        ))
                                    }
                                }
                                continue;
                            }
                            let text_label = matches!(
                                label,
                                E::Lit(JavaLit::Str(_) | JavaLit::StrUnits(_) | JavaLit::Null)
                            );
                            if matches!(label, E::Ident(_)) || text != text_label {
                                return Err(self.diagnostic(
                                    "NORM-SOURCE-TYPE",
                                    "switch case type does not match its selector",
                                ));
                            }
                            self.check_assignment_narrowing(
                                target.as_ref(),
                                label,
                                scope,
                                "switch label",
                            )?;
                            if let Some(JavaType::Primitive(name)) = &target {
                                let representable =
                                    Self::signed_int_literal(label).is_some_and(|value| match name
                                        .as_str()
                                    {
                                        "byte" => i8::try_from(value).is_ok(),
                                        "short" => i16::try_from(value).is_ok(),
                                        "char" => u16::try_from(value).is_ok(),
                                        _ => true,
                                    });
                                if !representable {
                                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3335:51", None, None)
                                }
                            }
                        }
                        let mut group = with_unproved_first_writes(scope);
                        group.extend(case_locals.clone());
                        self.block(body, &mut group)?;
                        if let Some(flow) = fall_through {
                            // The next label may enter directly, skipping every
                            // earlier initializer. Earlier declarations still
                            // own their names in the shared switch block.
                            let continues = flow.continues[index];
                            for (name, binding) in &mut case_locals {
                                group[name]
                                    .blank_state()
                                    .expect_invariant("a preceding case local remains visible");
                                if continues {
                                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3354:69", None, None);
                                }
                                binding
                                    .blank
                                    .as_mut()
                                    .expect_invariant(
                                        "each later label can skip the local initializer",
                                    )
                                    .get_mut()
                                    .assigned_on_some_path = false;
                            }
                            for statement in body {
                                if let S::VarDecl { name, is_final, .. } = statement {
                                    let after = &group[name];
                                    let mut binding = Binding::plain(after.ty.clone());
                                    binding.reference_local = after.reference_local;
                                    binding.initialized_local = false;
                                    if !continues {
                                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3364:64", None, None);
                                    }
                                    if !after.initialized_local {
                                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3365:45", None, None);
                                    }
                                    binding.blank = Some(Cell::new(BlankLocal {
                                        assigned_on_every_path: false,
                                        assigned_on_some_path: true,
                                        is_final: *is_final,
                                        first_write_needs_proof: false,
                                    }));
                                    case_locals.insert(name.clone(), binding);
                                }
                            }
                        }
                        group_scopes.push(group);
                    }
                    exhaustive |= members.is_some_and(|members| member_labels == members.len());
                    if *yields_value
                        && ({
                            normalizer_feedback::expect_condition(!exhaustive, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3379:41");
                            false
                        })
                    {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3379:53", None, None)
                    }
                    // A separate entry to every group can establish first writes
                    // when execution reaches that group's end. Earlier breaks
                    // and fall-through require their own path states.
                    if exhaustive
                        && fall_through
                            .as_ref()
                            .is_none_or(|flow| !flow.continues.contains(&true))
                        && !cases.iter().any(|(_, body)| leaves_enclosing_switch(body))
                        && ({
                            normalizer_feedback::expect_condition(!leaves_enclosing_switch(default), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3389:28");
                            true
                        })
                    {
                        merge_blank_locals(scope, &group_scopes.iter().collect::<Vec<_>>());
                    }
                }
                S::Try {
                    resource,
                    body,
                    catches,
                    finally_block,
                } => {
                    let mut body_scope = with_unproved_first_writes(scope);
                    if let Some(resource) = resource.as_deref() {
                        if let S::ExprStmt(E::Ident(name)) = resource {
                            let binding = scope.get(name).filter(|slot| slot.initialized_local)
                                .ok_or_else::<String, _>(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3399:48", None, None))?;
                            let (class, id) = self.source_class(&binding.ty).zip(binding.reference_local)
                                .ok_or_else::<String, _>(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3402:48", None, None))?;
                            let close = super::closed_resource_close(self.program, class)
                                .ok_or_else::<String, _>(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3405:48", None, None))?;
                            self.resource_reference_locals
                                .borrow_mut()
                                .push((id, name.clone()));
                            self.call_sites
                                .borrow_mut()
                                .resource_references
                                .insert(super::CallSiteBindings::site(resource), close);
                        } else {
                            self.block(std::slice::from_ref(resource), &mut body_scope)?;
                        }
                    }
                    self.block(body, &mut body_scope)?;
                    for handler in catches {
                        let mut handler_scope = with_unproved_first_writes(scope);
                        self.check_local_name(handler.var_name(), scope)?;
                        let mut binding =
                            Binding::plain(JavaType::Class(handler.exception_classes()[0].clone()));
                        // The handler shares all alternatives. The interpreter
                        // models type-only exception objects; in particular a
                        // multi-catch binding is implicitly final in Java.
                        binding.initialized_final = handler.exception_classes().len() > 1;
                        binding.caught_completion = Some(super::CallSiteBindings::site(handler));
                        handler_scope.insert(handler.var_name().into(), binding);
                        self.block(handler.body(), &mut handler_scope)?;
                    }
                    if let Some(body) = finally_block {
                        self.block(body, &mut with_unproved_first_writes(scope))?;
                    }
                }
                S::Block(body) => {
                    let mut inner = scope.clone();
                    self.block(body, &mut inner)?;
                    merge_blank_locals(scope, &[&inner]);
                }
                S::Throw(value) => {
                    if let E::New {
                        java_type: JavaType::Class(owner),
                        args,
                    } = value
                    {
                        if matches!(args.as_slice(), [E::Lit(JavaLit::Null)])
                            && super::builtin_text_failure(self.program, owner).is_some()
                        {
                            return Err(self.diagnostic(
                                "NORM-OVERLOADED-CALL",
                                &format!("{owner}(null) cannot choose between the String and Throwable constructors"),
                            ));
                        }
                    }
                    if let Some((class, message)) = super::native_throw_source(self.program, value)
                    {
                        if self.program.find_class(&class).is_some() {
                            let E::New { java_type, args } = value else {
                                normalizer_feedback::unreachable!(
                                    "a checked failure comes from a source allocation"
                                )
                            };
                            self.check_constructor_visibility(java_type, args.len())?;
                        }
                        if let Some(message) = message {
                            let closed_cause = super::builtin_text_failure(self.program, &class)
                                .is_some()
                                && super::empty_native_failure_cause(self.program, message)
                                    .is_some();
                            if !closed_cause
                                && !matches!(message, E::Lit(JavaLit::Null))
                                && (self.expression(message, scope)? != Kind::Text
                                    || ({
                                        normalizer_feedback::expect_condition(self.declared_type(message, scope).is_some_and(|ty|
                                        matches!(ty, JavaType::Class(_)) && !super::platform_string_type(self.program, &ty)), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3441:40");
                                        false
                                    }))
                            {
                                return Err(self.diagnostic("NORM-EXPLICIT-THROW",
                                    "native exception payload requires the checked String overload, not a cause or another type"));
                            }
                        }
                    } else if !matches!(value, E::Lit(JavaLit::Null))
                        && !matches!(value, E::Ident(name) if scope.get(name)
                            .is_some_and(|binding| binding.caught_completion.is_some()))
                    {
                        let declared = self.declared_type(value, scope);
                        let object = matches!(&declared, Some(JavaType::Class(name))
                            if self.exceptions.contains_key(name) && self.layouts.contains_key(name));
                        if object {
                            self.expression(value, scope)?;
                            self.call_sites
                                .borrow_mut()
                                .object_throws
                                .insert(super::CallSiteBindings::site(statement));
                        } else if let Some(name) = super::type_only_throw_name(statement) {
                            if let Some(class) = self.program.find_class(name) {
                                let mut constructors = class
                                    .methods()
                                    .iter()
                                    .filter(|method| method.is_constructor());
                                if let Some(first) = constructors.next() {
                                    if ({
                                        if first.arity() != 0 {
                                            true
                                        } else {
                                            normalizer_feedback::raise(
                                                normalizer_feedback::PanicKind::Unexpected,
                                                "[盲点暴力改写] DFN static_types:4477:40:4477:58:F",
                                                None,
                                                None,
                                            )
                                        }
                                    }) && ({
                                        if !constructors.any(|ctor| ctor.arity() == 0) {
                                            true
                                        } else {
                                            normalizer_feedback::raise(
                                                normalizer_feedback::PanicKind::Unexpected,
                                                "[盲点暴力改写] DFN static_types:4478:44:4478:87:F",
                                                None,
                                                None,
                                            )
                                        }
                                    }) {
                                        return Err(self.diagnostic(
                                            "NORM-UNBOUND-CALL",
                                            &format!(
                                                "{} has no zero-argument constructor",
                                                class.full_name()
                                            ),
                                        ));
                                    }
                                }
                            }
                            if super::exception_name(self.program, name, self.exceptions).is_none()
                            {
                                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3460:101", None, None)
                            }
                            self.expression(value, scope)?;
                        } else {
                            return Err(self.diagnostic(
                                "NORM-EXPLICIT-THROW",
                                "throw requires a value of a bound source exception type",
                            ));
                        }
                    }
                }
                S::ExprStmt(value) => {
                    self.expression(value, scope)?;
                }
                S::For {
                    header,
                    init: Some(init),
                    ..
                } if self.unproved_declared_loop
                    == Some(super::CallSiteBindings::site(statement)) =>
                {
                    let declarations = match init.as_ref() {
                        S::Block(declarations) => declarations.as_slice(),
                        declaration => std::slice::from_ref(declaration),
                    };
                    self.block(declarations, &mut with_unproved_first_writes(scope))?;
                    return Err(super::unproved_loop(self.id, header));
                }
                S::For {
                    init: Some(init),
                    cond,
                    update,
                    body,
                    ..
                } if update.len() > 1 => {
                    let proof =
                        super::fixed_for::FixedFor::from_updates(Some(init), cond.as_ref(), update)
                            .expect_invariant("structural admission proved the ordered header");
                    let mut loop_scope = with_unproved_first_writes(scope);
                    if let Some((_, target, value)) = super::fixed_for::assignment_init(init) {
                        self.assignment(target, value, false, &loop_scope)?;
                    } else {
                        let declarations = match init.as_ref() {
                            S::Block(declarations) => declarations.as_slice(),
                            declaration => std::slice::from_ref(declaration),
                        };
                        self.block(declarations, &mut loop_scope)?;
                    }
                    self.condition(
                        self.expression(
                            cond.as_ref().expect_invariant("ordered header condition"),
                            &loop_scope,
                        )?,
                        "for condition",
                    )?;
                    loop_scope
                        .get_mut(proof.counter)
                        .expect_invariant("ordered loop setup establishes its counter")
                        .fixed_counter = false;
                    for expression in update {
                        match expression {
                            E::Assign {
                                target,
                                value,
                                is_compound,
                            } => {
                                self.assignment(target, value, *is_compound, &loop_scope)?;
                            }
                            expression => {
                                self.expression(expression, &loop_scope)?;
                            }
                        }
                    }
                    loop_scope
                        .get_mut(proof.counter)
                        .expect_invariant("ordered loop setup establishes its counter")
                        .fixed_counter = true;
                    self.block(body, &mut loop_scope)?;
                    if proof.assigns_outer {
                        self.prove_initialized_counter(&proof, body, scope)?;
                    }
                }
                S::For {
                    init: Some(init),
                    cond: Some(cond),
                    update,
                    body,
                    ..
                } if self.admits_strided_local_count(statement, scope) => {
                    let mut lexical = with_unproved_first_writes(scope);
                    self.block(std::slice::from_ref(init.as_ref()), &mut lexical)?;
                    self.condition(self.expression(cond, &lexical)?, "for condition")?;
                    self.expression(
                        super::fixed_for::single_update(update)
                            .expect_invariant("a pure strided count has one update"),
                        &lexical.clone(),
                    )?;
                    self.block(body, &mut lexical)?;
                    self.call_sites
                        .borrow_mut()
                        .strided_local_counts
                        .insert(super::CallSiteBindings::site(statement));
                }
                // Structural admission already required both components of
                // each fixed or rectangular loop. Only check their bindings here.
                S::For {
                    init: Some(init),
                    cond,
                    update,
                    body,
                    ..
                } if update.len() == 1 => {
                    let update = &update[0];
                    let mut loop_scope = with_unproved_first_writes(scope);
                    let assignment = super::fixed_for::assignment_init(init.as_ref());
                    let field_counter = super::fixed_for::FixedFieldFor::from_header(
                        Some(init.as_ref()),
                        cond.as_ref(),
                        Some(update),
                        body,
                    );
                    if let Some(header) = &field_counter {
                        self.assignment(header.initial_target, header.initial_value, false, scope)?;
                        let resolve = |receiver: &E, field: &str| {
                            let ty = self.stable_loop_receiver(receiver, scope)?;
                            let owner = self.source_class(&ty)?;
                            super::source_field(self.program, owner, field)
                        };
                        let same_slot = |left: &E, right: &E, field: &str| {
                            let (left_owner, declaration) = resolve(left, field)?;
                            let (right_owner, _) = resolve(right, field)?;
                            (left_owner.full_name() == right_owner.full_name())
                                .then_some(declaration.java_type())
                        };
                        let [start, test, update] = header.receivers;
                        if let Some(E::FieldAccess { field, .. }) = header.progress_target() {
                            let condition = cond
                                .as_ref()
                                .expect_invariant("a progress field has a test");
                            self.condition(self.expression(condition, scope)?, "for condition")?;
                            let writer = header
                                .progress_receiver()
                                .expect_invariant("the progress proof identifies its writer");
                            let limits = same_slot(start, update, header.field)
                                .zip(same_slot(test, writer, field))
                                .and_then(|(cursor, progress)| header.progress_limits(cursor, progress))
                                .ok_or_else::<String, _>(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3512:48", None, None))?;
                            self.call_sites
                                .borrow_mut()
                                .field_progress_limits
                                .insert(super::CallSiteBindings::site(statement), limits);
                        } else if header.uses_this() {
                            let valid_state = ({ normalizer_feedback::expect_condition(self.closed_receiver, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3518:47"); true })
                                && ({ normalizer_feedback::expect_condition(!self.method.is_constructor(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3519:36"); true })
                                && ({ normalizer_feedback::expect_condition(!self.method.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3520:36"); true })
                                && self.class.fields().iter().any(|field| {
                                    ({ normalizer_feedback::expect_condition(field.name() == header.field, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3522:37"); true }) && ({ normalizer_feedback::expect_condition(super::entry_state(self.class, field), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3522:69"); true })
                                        && header.fits_header_range(field.java_type())
                                });
                            if ({
                                normalizer_feedback::expect_condition(!valid_state, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3525:32");
                                false
                            }) || ({
                                normalizer_feedback::expect_condition(!body.iter().all(|statement| {
                                matches!(statement, S::Assign { target: E::Ident(name), .. }
                                    if ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(scope.contains_key(name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3286:40"); true }), true, "coverage blind spot: eb29e503a:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3276:40"); true }), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3276:40"); true }))
                            }), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3525:48");
                                false
                            }) {
                                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3528:32", None, None)
                            }
                        } else {
                            let valid_slot = same_slot(start, test, header.field)
                                .zip(same_slot(start, update, header.field))
                                .is_some_and(|(cursor, _)| header.fits_header_range(cursor));
                            if !valid_slot {
                                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3536:44", None, None)
                            }
                        }
                    } else if let Some((_, target, value)) = assignment {
                        self.assignment(target, value, false, &loop_scope)?;
                    } else if let S::Block(declarations) = init.as_ref() {
                        self.block(declarations, &mut loop_scope)?;
                    } else {
                        self.block(std::slice::from_ref(init.as_ref()), &mut loop_scope)?;
                    }
                    if let Some(proof) = super::fixed_for::RepeatedLocalWrite::from_for(statement) {
                        let valid_bound = scope.get(proof.bound).is_some_and(|binding| {
                            ({ normalizer_feedback::expect_condition(binding.initialized(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3550:29"); true }) && proof.accepts_bound_type(&binding.ty)
                        });
                        let valid_flag = scope.get(proof.flag).is_some_and(|binding| {
                            ({ normalizer_feedback::expect_condition(binding.initialized(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3553:29"); true }) && Kind::declared(self.program, &binding.ty) == Kind::Bool
                        });
                        if ({
                            normalizer_feedback::expect_condition(!valid_bound, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3555:28");
                            false
                        }) || ({
                            normalizer_feedback::expect_condition(!valid_flag, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3555:44");
                            false
                        }) || ({
                            normalizer_feedback::expect_condition(!scope.contains_key(proof.target), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3555:59");
                            false
                        }) {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3555:93", None, None)
                        }
                    }
                    if let Some(header) = super::fixed_for::BoundedControlFor::from_header(
                        Some(init.as_ref()),
                        cond.as_ref(),
                        Some(update),
                        body,
                    ) {
                        if let Some(condition) = cond {
                            self.condition(
                                self.expression(condition, &loop_scope)?,
                                "for condition",
                            )?;
                        }
                        if let Some((bound, _)) = header.inactive_tail {
                            if !scope.get(bound).is_some_and(|slot| {
                                ({ normalizer_feedback::expect_condition(slot.initialized_local, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3568:33"); true }) && header.covers_bound_width(&slot.ty)
                            }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3569:32", None, None) }
                        }
                        if let Some((bound, start)) = header.moving_bound {
                            if !scope.get(bound).is_some_and(|slot| {
                                ({ normalizer_feedback::expect_condition(slot.initialized_local, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3576:33"); true }) && header.moving_bound_fits(&slot.ty, start)
                            }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3577:32", None, None) }
                        }
                    }
                    if let Some(header) = super::fixed_for::AcquiredStartFor::from_source(
                        Some(init),
                        cond.as_ref(),
                        Some(update),
                        body,
                    ) {
                        let condition = cond
                            .as_ref()
                            .expect_invariant("an ordered induction has a test");
                        self.condition(self.expression(condition, &loop_scope)?, "for condition")?;
                        let bound = header.bound(&loop_scope[header.counter].ty, init).ok_or_else::<String, _>(|| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3588:102", None, None) })?;
                        self.call_sites
                            .borrow_mut()
                            .acquired_loop_bounds
                            .insert(super::CallSiteBindings::site(statement), bound);
                    }
                    if let Some(sum) = super::fixed_for::IntegerSumFor::from_source(
                        Some(init),
                        cond.as_ref(),
                        Some(update),
                        body,
                    ) {
                        let is_local = |name: &str, kind: &str| {
                            scope.get(name).is_some_and(|slot| {
                            ({ normalizer_feedback::expect_condition(slot.initialized_local, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3599:29"); true })
                                && matches!(&slot.ty, JavaType::Primitive(ty) if ({ normalizer_feedback::expect_condition(ty == kind, true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3342:82"); true }))
                        })
                        };
                        if ({
                            normalizer_feedback::expect_condition(!is_local(sum.upper, "int"), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3602:28");
                            false
                        }) || ({
                            normalizer_feedback::expect_condition(!is_local(sum.accumulator, "long"), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3602:59");
                            false
                        }) {
                            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3603:25", None, None)
                        }
                        let condition = cond
                            .as_ref()
                            .expect_invariant("an interval induction has a test");
                        self.condition(self.expression(condition, &loop_scope)?, "for condition")?;
                        self.call_sites
                            .borrow_mut()
                            .acquired_loop_bounds
                            .insert(super::CallSiteBindings::site(statement), sum.bound());
                    }
                    let fixed = super::fixed_for::FixedFor::from_header(
                        Some(init),
                        cond.as_ref(),
                        Some(update),
                    );
                    let acquired_end = super::fixed_for::AcquiredEndFor::from_for(statement);
                    if let Some(header) = &acquired_end {
                        let condition =
                            cond.as_ref().expect_invariant("an acquired end has a test");
                        self.condition(self.expression(condition, &loop_scope)?, "for condition")?;
                        let bound = scope.get(header.end)
                            .filter(|slot| slot.initialized_local)
                            .and_then(|slot| header.bound(&slot.ty))
                            .ok_or_else::<String, _>(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3623:44", None, None))?;
                        self.call_sites
                            .borrow_mut()
                            .acquired_loop_bounds
                            .insert(super::CallSiteBindings::site(statement), bound);
                    }
                    if let Some(header) = &fixed {
                        // Its own update has already been classified by the
                        // header proof, even when it reuses an outer counter.
                        loop_scope
                            .get_mut(header.counter)
                            .expect_invariant("the fixed induction setup established its counter")
                            .fixed_counter = false;
                    }
                    if let (
                        true,
                        E::Assign {
                            target,
                            value,
                            is_compound,
                        },
                    ) = (field_counter.is_some() || fixed.is_some(), update)
                    {
                        // A proved header discards its update result. Check
                        // the lvalue with its ordinary store conversion.
                        self.assignment(target, value, *is_compound, &loop_scope)?;
                    } else {
                        self.expression(update, &loop_scope.clone())?;
                    }
                    if let Some(header) = &fixed {
                        loop_scope
                            .get_mut(header.counter)
                            .expect_invariant("the fixed induction setup established its counter")
                            .fixed_counter = true;
                    }
                    if let Some(header) = acquired_end {
                        for name in [header.counter, header.end] {
                            loop_scope
                                .get_mut(name)
                                .expect_invariant("the acquired loop operands are bound")
                                .readonly_loop_slot = true;
                        }
                    }
                    self.block(body, &mut loop_scope)?;
                    if assignment.is_some() {
                        let header = fixed.expect_invariant(
                            "structural admission proved the fixed assignment counter",
                        );
                        self.prove_initialized_counter(&header, body, scope)?;
                    }
                }
                S::For {
                    init: None,
                    cond: None,
                    update,
                    body,
                    ..
                } if update.is_empty() => {
                    self.block(body, &mut with_unproved_first_writes(scope))?;
                }
                S::ForEach {
                    var_type,
                    var_name,
                    iterable,
                    body,
                    ..
                } => {
                    let kind = self.expression(iterable, scope)?;
                    let Some(JavaType::Array(component)) =
                        self.inferred_local_type(iterable, kind, scope)
                    else {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            "enhanced loop requires a typed array",
                        ));
                    };
                    let slot = if var_type.is_inferred_local() {
                        component.as_ref()
                    } else {
                        var_type
                    };
                    if !accepts_primitive_widening(&component, slot) {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            "array element cannot be assigned to the enhanced loop variable",
                        ));
                    }
                    self.check_local_name(var_name, scope)?;
                    let mut loop_scope = with_unproved_first_writes(scope);
                    loop_scope.insert(var_name.clone(), Binding::plain(slot.clone()));
                    self.block(body, &mut loop_scope)?;
                }
                S::LocalIr(directive) => {
                    use normalizer_ir::local::LocalIr;
                    if directive.uses_official_namespace()
                        && (scope.contains_key("N")
                            || super::source_field(self.program, self.class, "N").is_some())
                    {
                        return Err(self.diagnostic(
                            "NORM-INTRINSIC-SHADOW",
                            "N in the local directive does not bind to the official namespace",
                        ));
                    }
                    // Directive operands resolve through their declared bindings.
                    // Ordinary Java receiver fields do not enter that scope.
                    let name = directive.assigned_local();
                    self.check_writable(&E::Ident(name.to_owned()), scope)?;
                    let accumulate = match directive {
                        LocalIr::IntegerRange(range) => range.accumulate,
                        LocalIr::Relation(query) => query.accumulate,
                        _ => false,
                    };
                    if accumulate && !scope.get(name).is_some_and(Binding::initialized) {
                        return Err(self.diagnostic(
                            "NORM-SOURCE-TYPE",
                            &format!("local {name} must be assigned before it is read"),
                        ));
                    }

                    if matches!(directive, LocalIr::Decimal(value) if value.round.is_some()) {
                        if let Some(JavaType::Primitive(ty)) = scope
                            .get(name)
                            .filter(|local| super::integral(&local.ty))
                            .map(|local| &local.ty)
                        {
                            return Err(crate::preprocess::required(
                                "NORM-SOURCE-TYPE",
                                self.class.source_file(),
                                &format!("decimal result of N.round cannot initialize {name} of type {ty}"),
                                "用精确小数承载舍入结果；需要整数时显式说明转换规则。",
                            ));
                        }
                    }
                    if matches!(directive, LocalIr::ProjectedUnionCount { .. })
                        && !scope
                            .get(name)
                            .is_some_and(|binding| super::integral(&binding.ty))
                    {
                        return Err(self.diagnostic(
                            "NORM-PROJECT",
                            "a projected union count needs an integer destination local",
                        ));
                    }
                    if matches!(directive, LocalIr::SqlWrite(_))
                        && !scope
                            .get(name)
                            .is_some_and(|binding| super::integral(&binding.ty))
                    {
                        return Err(self.diagnostic(
                            "NORM-PROJECT",
                            &format!(
                                "SQL affected_rows needs an integer destination local: {name}"
                            ),
                        ));
                    }
                    match directive {
                        LocalIr::Decimal(value) => {
                            use normalizer_ir::local::decimal::Scale;
                            if let Some((Scale::Local(name), _)) = &value.round {
                                if !scope.get(name).is_some_and(|binding| {
                                    binding.initialized() && super::integral(&binding.ty)
                                }) {
                                    return Err(self.diagnostic(
                                        "NORM-SOURCE-TYPE",
                                        &format!("N.round scale {name} needs a declared and initialized integer local or parameter"),
                                    ));
                                }
                            }
                        }
                        LocalIr::Relation(_)
                        | LocalIr::ProjectedUnionCount { .. }
                        | LocalIr::IntegerRange(_)
                        | LocalIr::MemberChoice { .. }
                        | LocalIr::SqlWrite(_) => {
                            let local = scope.get_mut(name).ok_or_else(|| {
                                self.diagnostic(
                                    "NORM-SOURCE-NAME",
                                    &format!("undeclared local {name}"),
                                )
                            })?;
                            if let Some(blank) = &mut local.blank {
                                let blank = blank.get_mut();
                                blank.assigned_on_every_path = true;
                                blank.assigned_on_some_path = true;
                            }
                            local.initialized_local = true;
                        }
                        _ => {}
                    }
                }
                S::While { cond, body } | S::DoWhile { cond, body } => {
                    (self.condition(
                        self.expression(cond, &with_unproved_first_writes(scope))?,
                        "loop condition",
                    )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3460:21", None, None));
                    self.block(body, &mut with_unproved_first_writes(scope))?;
                    if matches!(statement, S::While { .. }) {
                        let local_type = |name: &str| {
                            scope
                                .get(name)
                                .filter(|slot| slot.initialized_local)
                                .map(|slot| &slot.ty)
                        };
                        let is_int = |name: &str| local_type(name).is_some_and(super::java_int);
                        let is_total_local = |name: &str| {
                            matches!(local_type(name),
                            Some(JavaType::Primitive(kind)) if matches!(kind.as_str(), "int" | "long" | "boolean"))
                        };
                        let field_type = |receiver: &str, name: &str| {
                            let class = self.source_class(local_type(receiver)?)?;
                            let (_, field) = super::source_field(self.program, class, name)?;
                            (!field.is_static()).then(|| field.java_type())
                        };
                        let bound = super::fixed_for::last_while_iteration(
                            cond,
                            body,
                            is_int,
                            is_total_local,
                        )
                        .or_else(|| {
                            super::fixed_for::acquired_field_while(cond, body, field_type, |name| {
                                scope.contains_key(name)
                            })
                        });
                        if let Some(bound) = bound {
                            self.call_sites
                                .borrow_mut()
                                .acquired_loop_bounds
                                .insert(super::CallSiteBindings::site(statement), bound);
                        }
                    }
                }
                S::LoopBreak
                | S::LoopContinue
                | S::SwitchBreak
                | S::ScopedLoopBreak
                | S::ScopedLoopContinue => {}
                S::For { .. } => {}
            }
        }
        Ok(())
    }
}

pub(super) fn uses_inferred_name(expr: &E, name: &str) -> bool {
    let used = |expr: &E| uses_inferred_name(expr, name);
    match expr {
        E::Ident(source) => source == name,
        E::InstanceOf { value, .. } | E::Cast { operand: value, .. } => used(value),
        E::FieldAccess { target, .. } | E::UnaryOp { operand: target, .. } | E::ArrayAllocation { length: target, .. } => used(target),
        E::BinOp { left, right, .. }
        | E::Assign {
            target: left,
            value: right,
            ..
        }
        | E::ArrayAccess {
            target: left,
            index: right,
        } => used(left) || used(right),
        E::MethodCall { target, args, .. } => {
            target.as_deref().is_some_and(used) || args.iter().any(used)
        }
        E::New { args, .. }
        | E::ArrayInitializer { elements: args, .. }
        | E::SizedArrayAllocation { dimensions: args, .. } => args.iter().any(used),
        E::LinkedClosure { captures, .. } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3798:46", None, None),
        E::LinkedClosureCall { name: receiver, args, .. } => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3799:62", None, None),
        E::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => used(cond) || used(then_expr) || used(else_expr),
        E::ScopedLocalValue { declaration, value } => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3806:55", None, None) }
        E::LocalLambda { .. } | E::LocalBoundMethodReference { .. } => {
            raise(Unexpected, format_args!(
                "source linking eliminates temporary local callable expressions"
            ), None, None)
        }
        E::Lit(_) => false,
    }
}

pub(super) fn early_construction_expr(value: &E, has_local: &impl Fn(&str) -> bool) -> bool {
    construction_expr(value, has_local, &|_| false, &|_| false)
}

fn construction_expr(
    value: &E,
    has_local: &impl Fn(&str) -> bool,
    initialized_field: &impl Fn(&E) -> bool,
    static_call: &impl Fn(&E) -> bool,
) -> bool {
    let checked = |part: &E| construction_expr(part, has_local, initialized_field, static_call);
    match value {
        E::Lit(_) => true,
        E::Ident(name) => has_local(name),
        E::FieldAccess { .. } => initialized_field(value),
        E::BinOp { left, right, .. } => checked(left) && checked(right),
        E::UnaryOp {
            op: U::Neg | U::Not,
            operand,
        } => checked(operand),
        E::Cast { operand, .. } => checked(operand),
        E::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => [cond.as_ref(), then_expr.as_ref(), else_expr.as_ref()]
            .into_iter()
            .all(checked),
        E::MethodCall { args, .. } => args.iter().all(checked) && static_call(value),
        _ => normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] Java static initializer contains an unrecognized expression",
            None,
            None,
        ),
    }
}

/// Certify the final record component stores without using a constructor
/// result, running a call, or treating host field defaults as initialized.
fn check_canonical_record_body(
    program: &JavaProgram,
    class: &JavaClass,
    method: &JavaMethod,
    body: &[S],
) -> Result<(), (&'static str, String)> {
    use std::collections::BTreeSet;
    type ProofError = (&'static str, String);

    fn unresolved() -> ProofError {
        normalizer_feedback::raise(
            normalizer_feedback::PanicKind::Unexpected,
            "[盲点暴力改写] DFN static_types:5023:35:5025:6:L",
            None,
            None,
        )
    }

    fn unavailable(
        value: &E,
        fields: &BTreeSet<String>,
        assigned: &BTreeSet<String>,
    ) -> ProofError {
        fn unassigned<'a>(
            value: &'a E,
            fields: &BTreeSet<String>,
            assigned: &BTreeSet<String>,
        ) -> Option<&'a str> {
            let find = |v| unassigned(v, fields, assigned);
            match value {
                E::FieldAccess { target, field }
                    if matches!(target.as_ref(), E::Ident(name) if ({ if name == "this" { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN static_types:5087:68:5087:82:F", None, None) } }))
                        && ({
                            if fields.contains(field) {
                                true
                            } else {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFB static_types:4878:28:4878:50:F",
                                    None,
                                    None,
                                )
                            }
                        })
                        && ({
                            if !assigned.contains(field) {
                                true
                            } else {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFB static_types:4879:28:4879:53:F",
                                    None,
                                    None,
                                )
                            }
                        }) =>
                {
                    Some(field)
                }
                E::FieldAccess { target, .. }
                | E::UnaryOp {
                    operand: target, ..
                }
                | E::Cast {
                    operand: target, ..
                }
                | E::InstanceOf { value: target, .. } => find(target),
                E::BinOp { left, right, .. } => find(left).or_else(|| find(right)),
                E::Ternary {
                    cond,
                    then_expr,
                    else_expr,
                    ..
                } => find(cond)
                    .or_else(|| find(then_expr))
                    .or_else(|| find(else_expr)),
                E::New { args, .. } => args.iter().find_map(find),
                E::MethodCall { target, args, .. } => target
                    .as_deref()
                    .and_then(find)
                    .or_else(|| args.iter().find_map(find)),
                _ => None,
            }
        }
        unassigned(value, fields, assigned).map_or_else(unresolved, |field| {
            (
                "NORM-SOURCE-TYPE",
                format!("record component {field} is read before assignment"),
            )
        })
    }

    fn missing(field: &str) -> ProofError {
        (
            "NORM-FIELD-DECLARATION",
            format!("record component {field} is not initialized on every normal path"),
        )
    }

    fn available(
        value: &E,
        program: &JavaProgram,
        class: &JavaClass,
        bindings: &BTreeSet<String>,
        assigned: &BTreeSet<String>,
    ) -> bool {
        let available = |value: &E| available(value, program, class, bindings, assigned);
        let call_receiver_available = |call: &E| {
            let E::MethodCall {
                target,
                method,
                args,
            } = call
            else {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3872:18", None, None)
            };
            match target.as_deref() {
                Some(target) => {
                    available(target)
                        || matches!(target, E::Ident(owner) if
                            ({ normalizer_feedback::expect_condition(!class.fields().iter().chain(class.record_static_fields())
                                .any(|field| field.name() == owner), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3601:29"); true })
                            && ({ normalizer_feedback::expect_condition(program.find_class(owner)
                                .and_then(|owner| super::named_method_for_arity(owner, method, args.len()))
                                .is_some_and(|(_, candidate)| candidate.is_static()), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3603:32"); true }))
                }
                None => super::named_method_for_arity(class, method, args.len())
                    .is_some_and(|(_, candidate)| candidate.is_static()),
            }
        };
        match value {
            E::New { args, .. } => args.iter().all(available),
            E::MethodCall { args, .. } => {
                ({
                    normalizer_feedback::expect_condition(call_receiver_available(value), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:3892:17");
                    true
                }) && args.iter().all(available)
            }
            E::Ternary {
                cond,
                then_expr,
                else_expr,
                ..
            } => available(cond) && available(then_expr) && available(else_expr),
            _ => construction_expr(
                value,
                &|name| bindings.contains(name),
                &|read| {
                    matches!(read, E::FieldAccess { target, field }
                    if matches!(target.as_ref(), E::Ident(name) if ({ if name == "this" { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN static_types:5205:68:5205:82:F", None, None) } }))
                      && assigned.contains(field))
                },
                &call_receiver_available,
            ),
        }
    }

    fn walk(
        body: &[S],
        program: &JavaProgram,
        class: &JavaClass,
        fields: &BTreeSet<String>,
        mut bindings: BTreeSet<String>,
        mut assigned: BTreeSet<String>,
    ) -> Result<Option<BTreeSet<String>>, ProofError> {
        for statement in body {
            let available = |value: &E| available(value, program, class, &bindings, &assigned);
            match statement {
                S::VarDecl {
                    name,
                    initializer: Some(value),
                    ..
                } => {
                    if !available(value) {
                        return Err(unavailable(value, fields, &assigned));
                    }
                    if !bindings.insert(name.clone()) {
                        return Err((
                            "NORM-SOURCE-NAME",
                            format!("duplicate local declaration {name}"),
                        ));
                    }
                }
                S::Assign {
                    target,
                    value,
                    is_compound,
                } => {
                    if !available(value) {
                        return Err(unavailable(value, fields, &assigned));
                    }
                    match target {
                        E::Ident(name) if bindings.contains(name) => {}
                        E::Ident(name) => {
                            return Err(("NORM-SOURCE-NAME", format!("undeclared value {name}")))
                        }
                        E::FieldAccess { target, field } if matches!(target.as_ref(), E::Ident(name) if name == "this") =>
                        {
                            if !fields.contains(field) {
                                return Err((
                                    "NORM-SOURCE-TYPE",
                                    format!("unknown record component {field}"),
                                ));
                            }
                            if *is_compound {
                                return Err((
                                    "NORM-SOURCE-TYPE",
                                    format!("compound assignment cannot update final record component {field}"),
                                ));
                            }
                            if !assigned.insert(field.clone()) {
                                return Err((
                                    "NORM-FIELD-DECLARATION",
                                    format!("record component {field} is already assigned"),
                                ));
                            }
                        }
                        E::FieldAccess { target, .. }
                            if ({
                                if available(target) {
                                    true
                                } else {
                                    normalizer_feedback::raise(
                                        normalizer_feedback::PanicKind::Unexpected,
                                        "[盲点暴力改写] DFB static_types:5041:58:5041:75:F",
                                        None,
                                        None,
                                    )
                                }
                            }) => {}
                        _ => normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] Java static expression has an unbound reference",
                            None,
                            None,
                        ),
                    }
                }
                S::If {
                    cond,
                    then_block,
                    else_block,
                } => {
                    if !available(cond) {
                        return Err(unavailable(cond, fields, &assigned));
                    }
                    let yes = walk(
                        then_block,
                        program,
                        class,
                        fields,
                        bindings.clone(),
                        assigned.clone(),
                    )?;
                    let no = walk(
                        else_block.as_deref().unwrap_or(&[]),
                        program,
                        class,
                        fields,
                        bindings.clone(),
                        assigned,
                    )?;
                    assigned = match (yes, no) {
                        (Some(yes), Some(no)) => {
                            if let Some(field) = yes.symmetric_difference(&no).next() {
                                return Err(missing(field));
                            }
                            yes
                        }
                        (Some(value), None) | (None, Some(value)) => value,
                        (None, None) => return Ok(None),
                    };
                }
                S::Block(block) => {
                    let Some(remaining) =
                        walk(block, program, class, fields, bindings.clone(), assigned)?
                    else {
                        return Ok(None);
                    };
                    assigned = remaining;
                }
                // A linked noncanonical overload obtains its final stores
                // from the checked delegation. The call graph rejects cycles.
                S::ThisConstructor(_) => assigned.clone_from(fields),
                S::Return(None) => {
                    // A bare return ends a normal constructor invocation.
                    // Unlike a throw, it must account for every final store.
                    if let Some(field) = fields.difference(&assigned).next() {
                        return Err(missing(field));
                    }
                    return Ok(None);
                }
                S::Throw(E::New { args, .. }) => {
                    if let Some(arg) = args.iter().find(|arg| !available(arg)) {
                        return Err(unavailable(arg, fields, &assigned));
                    }
                    return Ok(None);
                }
                _ => normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] Java static member has an unbound reference",
                    None,
                    None,
                ),
            }
        }
        Ok(Some(assigned))
    }

    let fields = class
        .fields()
        .iter()
        .map(|field| field.name().to_owned())
        .collect();
    let bindings = method
        .params()
        .iter()
        .map(|(_, name)| name.clone())
        .collect();
    if let Some(assigned) = walk(body, program, class, &fields, bindings, BTreeSet::new())? {
        if let Some(field) = fields.difference(&assigned).next() {
            return Err(missing(field));
        }
    }
    Ok(())
}

pub(super) fn validate(
    program: &JavaProgram,
    class: &JavaClass,
    method: &JavaMethod,
    id: &str,
    body: &[S],
    layouts: &BTreeMap<String, BTreeMap<String, String>>,
    exceptions: &BTreeMap<String, String>,
    static_constants: &super::static_constants::StaticConstants,
    closed_receiver: bool,
    assembly: Option<&super::entry_binding::SourceReceiver>,
    unproved_declared_loop: Option<usize>,
) -> Result<
    (
        super::CallSiteBindings,
        BTreeMap<usize, String>,
        super::ProductConstructorBindings,
    ),
    String,
> {
    if class.is_record() && method.is_constructor() {
        check_canonical_record_body(program, class, method, body).map_err(|(code, detail)| {
            crate::preprocess::required(
                code,
                id,
                &detail,
                "保留原构造顺序和分量赋值；无法证明完成时不要假定默认值或跳过构造。",
            )
        })?;
    }
    let mut scope = method
        .params()
        .iter()
        .map(|(ty, name)| {
            let binding = Binding {
                reference_local: matches!(ty, JavaType::Class(_))
                    .then(|| super::CallSiteBindings::site(name)),
                ty: ty.clone(),
                initialized_final: method.is_final_parameter(name),
                initialized_local: true,
                fixed_counter: false,
                readonly_loop_slot: false,
                caught_completion: None,
                blank: None,
            };
            (name.clone(), binding)
        })
        .collect();
    let check = Admission {
        program,
        class,
        method,
        id,
        layouts,
        exceptions,
        static_constants,
        closed_receiver,
        assembly,
        unproved_declared_loop,
        initializer_fields_before: Default::default(),
        call_sites: Default::default(),
        product_constructors: Default::default(),
        local_receiver_owners: Default::default(),
        reassigned_reference_locals: Default::default(),
        literal_text_locals: Default::default(),
        resource_reference_locals: Default::default(),
    };
    if method.initializes_instance() {
        for (fields_before, block) in class.instance_initializers() {
            check.initializer_fields_before.set(Some(*fields_before));
            check.block(block, &mut Scope::new())?;
        }
        check.initializer_fields_before.set(None);
    }
    check.block(body, &mut scope)?;
    check
        .call_sites
        .borrow_mut()
        .literal_text_comparisons
        .retain(|_, declarations| {
            declarations.is_disjoint(&check.reassigned_reference_locals.borrow())
        });
    for (id, name) in check.resource_reference_locals.borrow().iter() {
        if check.reassigned_reference_locals.borrow().contains(id) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/static_types.rs:4084:68", None, None)
        }
    }
    Ok((
        check.call_sites.into_inner(),
        check.local_receiver_owners.into_inner(),
        check.product_constructors.into_inner(),
    ))
}
