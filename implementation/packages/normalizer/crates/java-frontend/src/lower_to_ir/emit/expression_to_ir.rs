//! Translate source expressions into IR operands without acquiring values.
use super::*;
use crate::decimal_bindings::RoundMode;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use normalizer_ir::carrier::{NarrowIntegerStorage, SignedShift, WordWidth};

fn literal_word_width(expression: &J) -> Option<WordWidth> {
    Some(if expression.literal_word_is_long()? {
        WordWidth::Int64
    } else {
        WordWidth::Int32
    })
}

impl<'a> Lowering<'a> {
    fn array_operands(
        &mut self,
        target: &J,
        index: &J,
        scope: &Scope,
    ) -> Option<(Domain, Node, Node)> {
        let (domain, array) = self.expression(target, scope)?;
        let (Domain::Integer, index) = self.primitive_expression(index, scope)? else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:18:86", None, None)
        };
        Some((domain, array, index))
    }

    fn sized_array_length(&mut self, dimensions: &[J], scope: &Scope) -> Option<(Domain, Node)> {
        let args = dimensions
            .iter()
            .map(|length| {
                let (Domain::Integer, value) = self.primitive_expression(length, scope)? else {
                    return None;
                };
                Some(value)
            })
            .collect::<Option<Vec<_>>>()?;
        let function = format!("{}#array-length:{}", self.owner.full_name(), args.len());
        if !self.functions.contains_key(&function) {
            let params = (0..args.len())
                .map(|index| Parameter {
                    name: format!("dimension_{index}"),
                    typ: Domain::Integer.wire().into(),
                })
                .collect::<Vec<_>>();
            let operand = |param: &Parameter| Node::Var {
                name: param.name.clone(),
            };
            let mut steps = params
                .iter()
                .map(|param| Action::Guarded {
                    condition: Node::Lt {
                        left: Box::new(operand(param)),
                        right: Box::new(Self::constant(Domain::Integer, b::lit_int(0)).1),
                    },
                    body: vec![Action::Throw {
                        class: "java.lang.NegativeArraySizeException".into(),
                        payload: None,
                        cause: None,
                    }],
                })
                .collect::<Vec<_>>();
            steps.push(Action::Return {
                value: operand(params.first()?),
            });
            self.functions.insert(
                function.clone(),
                Function {
                    params,
                    returns: Domain::Integer.wire().into(),
                    origin: Origin {
                        path: self.source.into(),
                        excerpt: "sized array length".into(),
                    },
                    body: Node::Action {
                        returns: Ty::Integer,
                        steps,
                    },
                },
            );
        }
        // Arguments acquire every specified dimension in source order before
        // the helper may check any value for negativity. The length is the
        // only array observation, so no storage identity escapes this lowering.
        Some((Domain::Integer, Node::Invoke { function, args }))
    }

    fn nested_borrowed_record_field(
        &mut self,
        source: &J,
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let mut names = Vec::new();
        let mut target = source;
        while let J::FieldAccess {
            target: receiver,
            field,
        } = target
        {
            names.push(field.as_str());
            target = receiver;
        }
        let J::ArrayAccess {
            target: array,
            index,
        } = target
        else {
            return None;
        };
        if names.len() < 2 {
            return None;
        }
        let J::Ident(array_name) = array.as_ref() else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] record-array projection has no named array receiver",
                None,
                None,
            );
        };
        let Domain::RecordArray(mut layout) = *scope.get(array_name)? else {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] record-array projection receiver has no record layout",
                None,
                None,
            );
        };
        names.reverse();
        let (last, intermediate) = names.split_last()?;
        for &name in intermediate {
            let class = self.program.classes().get(layout)?;
            let (declaring, field) = crate::admission::source_field(self.program, class, name)?;
            if ({
                if field.is_static() {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB expression_to_ir:65:16:65:33:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            }) || ({
                if crate::admission::source_nullable_field(declaring, field) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFB expression_to_ir:65:37:65:94:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            }) {
                // An intermediate nullable reference would need its own
                // conditional acquisition and null completion.
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] record-array projection crosses static or nullable storage",
                    None,
                    None,
                );
            }
            let Domain::Object(next) = self.layout_field(layout, name)? else {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] record-array projection crosses a non-object field",
                    None,
                    None,
                );
            };
            layout = next;
        }
        let leaf = self.layout_field(layout, last)?;
        if ({
            if !matches!(leaf, Domain::Integer | Domain::Bool) {
                normalizer_feedback::raise(
                    normalizer_feedback::PanicKind::Unexpected,
                    "[盲点暴力改写] DFB expression_to_ir:76:12:76:59:T",
                    None,
                    None,
                )
            } else {
                false
            }
        }) {
            normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] record-array projection has no supported scalar leaf",
                None,
                None,
            );
        }
        let (_, array, index) = self.array_operands(array, index, scope)?;
        Some((
            leaf,
            Node::RecordArrayField {
                array: Box::new(array),
                index: Box::new(index),
                field: names.join("."),
                returns: leaf.ty(),
            },
        ))
    }

    fn array_element(domain: Domain, array: Node, index: Node) -> Option<(Domain, Node)> {
        match domain {
            Domain::Rows(layout) => Some((
                Domain::OrderedRow(layout),
                Node::OrderedRowIndex { rows: Box::new(array), index: Box::new(index) },
            )),
            Domain::Array | Domain::NonIntArray(_) => Some((
                Domain::Integer,
                Node::ArrayRead {
                    array: Box::new(array),
                    index: Box::new(index),
                    out_of_bounds: "java.lang.ArrayIndexOutOfBoundsException".into(),
                },
            )),
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:38:18", None, None),
        }
    }

    pub(super) fn fresh_scoped_slot(&mut self, purpose: &str) -> String {
        let slot = format!("<{purpose}:{}>", self.next_scoped_slot);
        self.next_scoped_slot += 1;
        slot
    }

    fn round_with_mode(
        &mut self,
        mode: RoundMode<'_>,
        value: &Node,
        scale: &Node,
        scope: &Scope,
    ) -> Option<Node> {
        Some(match mode {
            RoundMode::Fixed(mode) => Node::DecimalRound {
                value: Box::new(value.clone()),
                scale: Box::new(scale.clone()),
                mode,
            },
            RoundMode::Conditional {
                condition,
                when_true,
                when_false,
            } => {
                let (domain, condition) = self.expression(condition, scope)?;
                let (Domain::Bool, condition) = domain.unbox(condition) else {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:57:78", None, None)
                };
                Node::If {
                    cond: Box::new(condition),
                    then: Box::new(self.round_with_mode(*when_true, value, scale, scope)?),
                    otherwise: Box::new(self.round_with_mode(*when_false, value, scale, scope)?),
                }
            }
        })
    }

    fn decimal_round(
        &mut self,
        mode: RoundMode<'_>,
        value: Node,
        scale: Node,
        scope: &Scope,
    ) -> Option<Node> {
        if let RoundMode::Fixed(mode) = mode {
            return Some(Node::DecimalRound {
                value: Box::new(value),
                scale: Box::new(scale),
                mode,
            });
        }
        // Java acquires the first two arguments before evaluating the mode.
        // Only read those same acquired values in the selected rounding arm.
        let value_name = self.fresh_scoped_slot("round-value");
        let scale_name = self.fresh_scoped_slot("round-scale");
        let value_ref = Node::Var {
            name: value_name.clone(),
        };
        let scale_ref = Node::Var {
            name: scale_name.clone(),
        };
        let body = self.round_with_mode(mode, &value_ref, &scale_ref, scope)?;
        Some(Node::LetValue {
            name: value_name,
            initializer: Box::new(value),
            body: Box::new(Node::LetValue {
                name: scale_name,
                initializer: Box::new(scale),
                body: Box::new(body),
                returns: Ty::Decimal,
            }),
            returns: Ty::Decimal,
        })
    }

    fn concat_operand(&self, source: &J, domain: Domain, value: Node) -> (Domain, Node) {
        if domain == Domain::Integer
            && self
                .evidence
                .call_site_bindings
                .integer_string_operand(source)
        {
            (
                Domain::Text,
                Node::TextFromInteger {
                    value: Box::new(value),
                },
            )
        } else {
            (domain, value)
        }
    }

    fn static_constant(
        &mut self,
        owner: &simulator_parser::JavaClass,
        field: &simulator_parser::ast::JavaField,
    ) -> Option<Node> {
        // Each proved declaration is lowered once. The non-Java key keeps
        // field initializers distinct from source methods with the same name.
        let function = format!("{}#constant:{}", owner.full_name(), field.name());
        if !self.functions.contains_key(&function) {
            let initializer = self.evidence.static_constants.initializer(owner, field)?;
            let body = self.static_constant_expression(owner, initializer)?;
            let source = Path::new(owner.source_file())
                .strip_prefix(self.root)
                .expect_invariant("a source file lives under the project root")
                .to_str()
                .expect_invariant("a source path under the project root is UTF-8");
            self.functions.insert(
                function.clone(),
                Function {
                    params: vec![],
                    returns: Domain::Integer.wire().into(),
                    origin: Origin {
                        path: source.into(),
                        excerpt: field.name().into(),
                    },
                    body,
                },
            );
        }
        Some(Node::Invoke {
            function,
            args: vec![],
        })
    }

    fn static_constant_expression(
        &mut self,
        owner: &simulator_parser::JavaClass,
        expr: &J,
    ) -> Option<Node> {
        Some(match expr {
            J::Lit(JavaLit::Int(value)) => {
                Self::constant(Domain::Integer, b::lit_int(i64::from(*value))).1
            }
            J::Ident(name) => {
                self.static_constant(owner, self.evidence.static_constants.field(owner, name)?)?
            }
            J::BinOp { op: B::Add, left, right } => Node::Add {
                left: Box::new(self.static_constant_expression(owner, left)?),
                right: Box::new(self.static_constant_expression(owner, right)?),
            },
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:156:18", None, None),
        })
    }

    fn record_component(
        &self,
        layout: usize,
        receiver: Node,
        method: &str,
        projected: bool,
    ) -> Option<(Domain, Node)> {
        let declaration = self.program.classes().get(layout)?;
        let component = declaration.fields().iter().find(|f| f.name() == method)?;
        let domain = self.field_domain(declaration, component)?;
        let value = Box::new(receiver);
        if projected {
            Some(Self::projected_field(domain, value, method))
        } else {
            Some((
                domain,
                Node::ObjectField {
                    object: value,
                    field: method.into(),
                    returns: domain.ty(),
                },
            ))
        }
    }

    fn projected_field(domain: Domain, value: Box<Node>, name: &str) -> (Domain, Node) {
        let domain = match domain {
            Domain::Object(child) => Domain::ProjectedRecord(child),
            scalar => scalar,
        };
        (
            domain,
            Node::Field {
                value,
                name: name.into(),
            },
        )
    }

    fn generic_product_field(
        &self,
        layout: GenericLayout,
        object: Node,
        field: &str,
    ) -> Option<(Domain, Node)> {
        let domain = self.generic_product_field_domain(layout, field)?;
        Some((
            domain,
            Node::ObjectField {
                object: Box::new(object),
                field: field.to_owned(),
                returns: domain.ty(),
            },
        ))
    }

    pub(super) fn generic_product_field_domain(
        &self,
        layout: GenericLayout,
        field: &str,
    ) -> Option<Domain> {
        let ty = self.generic_products.borrow()[layout.specialization]
            .field_type_in(self.program, field)?;
        self.product_value_domain(&ty)
    }

    pub(super) fn product_value_domain(&self, ty: &JavaType) -> Option<Domain> {
        match self.local_domain(ty)? {
            Domain::Text => Some(Domain::NullableText),
            domain => Some(domain),
        }
    }

    fn construct_generic_product(
        &mut self,
        proof: &crate::admission::generic_product::InstantiatedProduct<'_>,
        arguments: Vec<Node>,
    ) -> Option<Node> {
        use crate::admission::generic_product::FieldInitializer;
        let arity = arguments.len();
        let fields = proof.fields(arity)?;
        let direct = fields
            .iter()
            .map(|(field, initializer)| match initializer {
                FieldInitializer::Argument(index) => Some(((*field).to_owned(), *index)),
                FieldInitializer::IfNull { .. } => None,
            })
            .collect::<Option<Vec<_>>>();
        if let Some(field_arguments) = direct {
            return Some(Node::ConstructRecord {
                nominal: proof.name(),
                arguments,
                field_arguments,
            });
        }
        // Evaluate all actuals in source order before using any of them in a field.
        let names = arguments
            .iter()
            .map(|_| {
                let name = self.fresh_scoped_slot("product-argument");
                name
            })
            .collect::<Vec<_>>();
        let argument = |index: usize| Node::Var {
            name: names[index].clone(),
        };
        let values = fields.iter()
            .map(|(_, initializer)| match *initializer {
                FieldInitializer::Argument(index) => argument(index),
                FieldInitializer::IfNull {
                    tested,
                    when_null,
                    otherwise,
                } => {
                    let ty = proof
                        .argument_type(arity, tested)
                        .expect_invariant("the null guard reads its checked reference argument");
                    let cond = if crate::admission::platform_string_type(self.program, &ty) {
                        Node::TextNullTest {
                            value: Box::new(argument(tested)),
                            different: false,
                        }
                    } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:274:28", None, None) };
                    Node::If {
                        cond: Box::new(cond),
                        then: Box::new(argument(when_null)),
                        otherwise: Box::new(argument(otherwise)),
                    }
                }
            })
            .collect();
        let product = Node::ConstructRecord {
            nominal: proof.name(),
            arguments: values,
            field_arguments: fields
                .iter()
                .enumerate()
                .map(|(index, (field, _))| ((*field).to_owned(), index))
                .collect(),
        };
        Some(
            names
                .into_iter()
                .zip(arguments)
                .rev()
                .fold(product, |body, (name, initializer)| Node::LetValue {
                    name,
                    initializer: Box::new(initializer),
                    body: Box::new(body),
                    returns: Ty::Ref,
                }),
        )
    }

    pub(super) fn boolean_as_text(cond: Box<Node>) -> Box<Node> {
        Box::new(Node::If {
            cond,
            then: Box::new(Self::constant(Domain::Text, b::lit_str("true")).1),
            otherwise: Box::new(Self::constant(Domain::Text, b::lit_str("false")).1),
        })
    }

    pub(super) fn qualified_static_receiver<'j>(
        &self,
        receiver: &'j J,
        scope: &Scope,
    ) -> Option<(&'a simulator_parser::JavaClass, &'j str)> {
        let J::FieldAccess { target, field } = receiver else {
            return None;
        };
        let J::Ident(holder) = target.as_ref() else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:327:53", None, None)
        };
        if ({
            normalizer_feedback::expect_condition(scope.contains_key(holder), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:330:12");
            false
        }) || ({
            normalizer_feedback::expect_condition(self.owner.fields().iter().any(|f| f.name() == holder), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:330:42");
            false
        }) {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:330:97", None, None)
        }
        let owner = self.program.find_class(holder)?;
        owner
            .fields()
            .iter()
            .any(|f| f.is_static() && f.name() == field)
            .then_some((owner, field))
    }

    fn invoke_local_sam<'t>(
        &mut self,
        name: &str,
        args: &[J],
        parameters: impl Iterator<Item = &'t JavaType>,
        returns: &JavaType,
        scope: &Scope,
    ) -> Option<(Domain, Node)> {
        let arguments = args
            .iter()
            .zip(parameters)
            .map(|(arg, ty)| {
                Some(CallPart::Value {
                    value: self.destination_expression(arg, scope, self.local_domain(ty)?)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let returns = self.local_domain(returns)?;
        Some((
            returns,
            Node::InvokeClosure {
                callee: Box::new(Node::Var { name: name.into() }),
                arguments,
                missing: "java.lang.NullPointerException".into(),
                returns: returns.ty(),
            },
        ))
    }

    fn local_sam_member(
        &mut self,
        layout: usize,
        receiver: &str,
        member: &str,
        args: &[J],
        scope: &Scope,
        selected: Option<&str>,
    ) -> Option<(Domain, Node)> {
        let interface = self.program.classes().get(layout)?;
        let (key, method) =
            crate::admission::method_for_call(interface, member, args.len(), selected)?;
        if method.body().is_none() {
            return self.invoke_local_sam(
                receiver,
                args,
                method.params().iter().map(|(ty, _)| ty),
                method.return_type(),
                scope,
            );
        }
        self.local_call_bound(
            ReceiverLayout::LocalSam(layout),
            Node::Var {
                name: receiver.into(),
            },
            member,
            args,
            scope,
            Some(key),
        )
    }

    fn update_static_state(&mut self, root: String, op: U) -> Node {
        // Invoke establishes a value-producing frame. It will not enter the
        // helper after an abrupt condition, and a local return resumes its caller.
        let (delta, yields_new) = match op {
            U::PreInc => (1, true),
            U::PostInc => (1, false),
            U::PreDec => (-1, true),
            U::PostDec => (-1, false),
            _ => {
                normalizer_feedback::unreachable!("only unary updates reach static state lowering")
            }
        };
        let function = format!("{root}#state-update:{delta}:{yields_new}");
        self.functions.entry(function.clone()).or_insert_with(|| {
            let slot = |name: &str| Node::Var { name: name.into() };
            let target = vec![root];
            let steps = vec![
                Action::Let {
                    name: "prior".into(),
                    value: Node::ReadState {
                        path: target.clone(),
                    },
                },
                Action::Let {
                    name: "updated".into(),
                    value: Node::Add {
                        left: Box::new(slot("prior")),
                        right: Box::new(Self::constant(Domain::Integer, b::lit_int(delta)).1),
                    },
                },
                Action::WriteState {
                    target,
                    value: slot("updated"),
                },
                Action::Return {
                    value: slot(if yields_new { "updated" } else { "prior" }),
                },
            ];
            Function {
                params: Vec::new(),
                returns: Domain::Integer.wire().into(),
                origin: Origin {
                    path: self.source.into(),
                    excerpt: "static entry state update".into(),
                },
                body: Node::Action {
                    returns: Ty::Integer,
                    steps,
                },
            }
        });
        Node::Invoke {
            function,
            args: Vec::new(),
        }
    }

    pub(super) fn expression(&mut self, expression: &J, scope: &Scope) -> Option<(Domain, Node)> {
        use Domain::{Bool, Integer, Text};
        if let (Some(owner), J::Ident(name)) = (self.initializing_static, expression) {
            if !scope.contains_key(name)
                && ({
                    if owner.fields().iter().any(|field| {
                        ({
                            if field.name() == name {
                                true
                            } else {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFB expression_to_ir:514:21:514:41:F",
                                    None,
                                    None,
                                )
                            }
                        }) && ({
                            if crate::admission::uninitialized_static_integer(field) {
                                true
                            } else {
                                normalizer_feedback::raise(
                                    normalizer_feedback::PanicKind::Unexpected,
                                    "[盲点暴力改写] DFB expression_to_ir:515:28:515:81:F",
                                    None,
                                    None,
                                )
                            }
                        }) && matches!(
                            crate::admission::integral_source(field.java_type()),
                            Some(crate::admission::IntegralSource::Int)
                        )
                    }) {
                        true
                    } else {
                        normalizer_feedback::raise(
                            normalizer_feedback::PanicKind::Unexpected,
                            "[盲点暴力改写] DFG read-initializing-static-int-field",
                            None,
                            None,
                        )
                    }
                })
            {
                return Some((
                    Integer,
                    Node::ReadInitializingStaticInteger {
                        owner: owner.full_name(),
                        field: name.clone(),
                    },
                ));
            }
        }
        if let Some(root) = self.static_state_root(expression, scope) {
            return Some((Integer, Node::ReadState { path: vec![root] }));
        }
        self.require_static_slot_contract(expression, scope)?;
        let constant =
            self.evidence
                .static_constants
                .binding(self.program, self.owner, expression, |name| {
                    scope.contains_key(name)
                });
        if let Some((owner, field)) = constant {
            return Some((Integer, self.static_constant(owner, field)?));
        }
        if let J::MethodCall {
            method,
            args,
            target,
        } = expression
        {
            if self
                .evidence
                .call_site_bindings
                .native_map_member(expression)
            {
                let J::Ident(binding) = target.as_deref()? else {
                    normalizer_feedback::unreachable!("admission binds the native text map local")
                };
                let [key, value] = args.as_slice() else {
                    normalizer_feedback::unreachable!("admission checks the native text map arity")
                };
                return Some((
                    Domain::NullableText,
                    Node::TextMapAccess {
                        binding: binding.clone(),
                        key: Box::new(self.expression(key, scope)?.1),
                        value: Box::new(self.expression(value, scope)?.1),
                        store: method == "put",
                    },
                ));
            }
            if let Some(shape @ ReceiverLayout::LocalSam(layout)) = self.receiver_layout {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:394:90", None, None)
            }
            if let Some(kind) = self
                .evidence
                .call_site_bindings
                .computed_receiver(expression)
            {
                use crate::admission::ComputedReceiver;
                let (domain, receiver) = self.expression(target.as_deref()?, scope)?;
                return match (kind, domain) {
                    (ComputedReceiver::Object, Domain::Object(layout)) => {
                        let key = self.evidence.call_site_bindings.selected(expression)?;
                        let receiver_layout = self.inherited_product_layout(layout)
                            .map_or(ReceiverLayout::Object(layout), ReceiverLayout::GenericProduct);
                        self.class_call(receiver_layout, receiver, method, args, scope, Some(key))
                    }
                    (ComputedReceiver::Component, Domain::Object(layout)) => {
                        self.record_component(layout, receiver, method, false)
                    }
                    (ComputedReceiver::Component, Domain::GenericProduct(layout)) => {
                        self.generic_product_field(layout, receiver, method)
                    }
                    (ComputedReceiver::Interface, Domain::Interface(_) | Domain::SpecializedInterface(_, _)) => {
                        self.virtual_call(domain, receiver, method, args, scope, expression)
                    }
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:425:26", None, None),
                };
            }
            if let Some(selected) = self.evidence.call_site_bindings.static_primary(expression) {
                let (owner, _) = selected.rsplit_once('.')?;
                let owner = self.program.find_class(owner)?;
                return self.static_call(owner, method, args, expression, scope);
            }
            if let Some((owner, field)) = target
                .as_deref()
                .and_then(|receiver| self.qualified_static_receiver(receiver, scope))
            {
                return self.static_receiver_call(owner, field, method, args, expression, scope);
            }
        }
        Some(match expression {
            J::LinkedClosure { java_type, helper, captures, arity } => {
                let owner = self.owner;
                let (key, method) = crate::admission::method_for_call(owner, helper, captures.len() + arity, None)?;
                let captures = captures.iter().zip(method.params()).map(|(capture, (ty, name))| {
                    self.destination_expression(capture, scope, self.formal_domain(owner, method, ty, name)?)
                }).collect::<Option<Vec<_>>>()?;
                self.lower_static_callable(owner, method, &key)?;
                (self.local_domain(java_type)?, Node::AllocateClosure {
                    function: key, captures, arity: *arity, unused_tail: 0,
                })
            }
            J::LinkedClosureCall { name, member, args } => {
                let Domain::Interface(layout) = *scope.get(name)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:453:72", None, None) };
                let selected = self.evidence.call_site_bindings.selected(expression)?;
                return self.local_sam_member(layout, name, member, args, scope, Some(selected));
            }
            J::ScopedLocalValue { declaration, value } => {
                let mut nested = scope.clone();
                let (actions, _) = (self.statements(
                    std::slice::from_ref(declaration.as_ref()),
                    &mut nested,
                    Domain::Unit,
                    self.entry_target,
                )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:430:36", None, None));
                let [Action::Let { name, value: initializer }]: [Action; 1] =
                    actions.try_into().ok()? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:466:51", None, None) };
                let (domain, body) = self.expression(value, &nested)?;
                (
                    domain,
                    Node::LetValue {
                        name,
                        initializer: Box::new(initializer),
                        body: Box::new(body),
                        returns: domain.ty(),
                    },
                )
            }
            J::Ident(name) if scope.contains_key(name) => {
                (scope[name], Node::Var { name: name.clone() })
            }
            J::Ident(_) | J::FieldAccess { .. }
                if self.bound_assembled_scalar(expression, scope).is_some() =>
            {
                self.bound_assembled_scalar(expression, scope)?.clone()
            }
            J::Ident(_) | J::FieldAccess { .. }
                if self.bound_assembly(expression, scope).is_some() =>
            {
                let slot = self.bound_assembly(expression, scope)?;
                (
                    slot.domain,
                    Node::AssemblyReference {
                        identity: slot.identity.clone(),
                        nominal: slot.nominal.clone(),
                        fields: slot.fields.clone(),
                    },
                )
            }
            J::Ident(name) if name == "this" && ({ normalizer_feedback::expect_condition(self.public_receiver.is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:507:49"); true }) => {
                if !self.instance {
                    normalizer_feedback::unreachable!(
                        "source parsing rejects this in a static body"
                    );
                }
                let idx = self
                    .program
                    .classes()
                    .iter()
                    .position(|class| class.full_name() == self.entry_owner)?;
                (
                    Domain::Object(idx),
                    Node::EntryReceiverReference {
                        nominal: self.entry_owner.clone(),
                        fields: self
                            .assembled_scalars
                            .iter()
                            .map(|(name, (_, value))| (name.clone(), value.clone()))
                            .collect(),
                    },
                )
            }
            J::Ident(field) if self.receiver_layout.is_some() => {
                let value = Node::Var { name: "this".into() };
                match self.receiver_layout? {
                    ReceiverLayout::GenericProduct(layout) => {
                        return self.generic_product_field(layout, value, field);
                    }
                    ReceiverLayout::Receipt(layout) => (
                        self.layout_field(layout, field)?,
                        Node::Field { value: Box::new(value), name: field.clone() },
                    ),
                    ReceiverLayout::Object(layout) | ReceiverLayout::LocalSam(layout) => {
                        let domain = self.layout_field(layout, field)?;
                        (domain, Node::ObjectField {
                            object: Box::new(value), field: field.clone(), returns: domain.ty(),
                        })
                    }
                }
            }
            J::Ident(_) | J::FieldAccess { .. }
                if self.entry_field(expression, scope).is_some() =>
            {
                let name = self.entry_field(expression, scope)?;
                (
                    self.state_domains[&name],
                    Node::ReadState { path: vec![name] },
                )
            }
            J::ArrayInitializer { element_type, elements }
                if crate::admission::platform_string_type(self.program, element_type) =>
            {
                let values = elements.iter()
                    .map(|value| self.destination_expression(value, scope, Domain::NullableText))
                    .collect::<Option<Vec<_>>>()?;
                (Domain::TextArray, Node::NewTextArray { values })
            }
            J::ArrayInitializer {
                element_type: JavaType::Array(element),
                elements,
            } if ({ normalizer_feedback::expect_condition(crate::admission::java_int(element), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:568:18"); true }) => {
                let rows = elements
                    .iter()
                    .map(|row| {
                        let (domain, node) = self.expression(row, scope)?;
                        matches!(domain, Domain::Array | Domain::NullReference).then_some(node)
                    })
                    .collect::<Option<Vec<_>>>()?;
                (
                    Domain::NestedArray(crate::admission::IntegralSource::Int),
                    Node::NewIntegerMatrix { rows },
                )
            }
            J::ArrayInitializer {
                element_type: JavaType::Primitive(kind),
                elements,
            } if matches!(kind.as_str(), "int" | "byte" | "short" | "char" | "long") => {
                let domain = self.local_domain(&JavaType::Array(Box::new(JavaType::Primitive(
                    kind.clone(),
                ))))?;
                let values = elements
                    .iter()
                    .map(|element| {
                        let (Integer, value) = self.expression(element, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:591:86", None, None) };
                        Some(value)
                    })
                    .collect::<Option<Vec<_>>>()?;
                (domain, Node::NewIntegerArray { values })
            }
            J::ArrayAllocation {
                element_type: JavaType::Primitive(kind),
                length,
            } if matches!(kind.as_str(), "int" | "byte" | "short" | "char" | "long") => {
                let domain = self.local_domain(&JavaType::Array(Box::new(JavaType::Primitive(
                    kind.clone(),
                ))))?;
                let (Integer, length) = self.primitive_expression(length, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:606:88", None, None) };
                (
                    domain,
                    Node::ZeroIntegerArray {
                        length: Box::new(length),
                        negative_length: "java.lang.NegativeArraySizeException".into(),
                    },
                )
            }
            J::ArrayAccess { target, index } => {
                let (domain, array, index) = self.array_operands(target, index, scope)?;
                Self::array_element(domain, array, index)?
            }
            J::FieldAccess { target, field }
                if field == "length"
                    && matches!(
                        target.as_ref(),
                        J::ArrayInitializer {
                            element_type: JavaType::Array(element),
                            ..
                        } if ({ normalizer_feedback::expect_condition(crate::admission::java_int(element), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:588:30"); true })
                    ) =>
            {
                let J::ArrayInitializer { elements, .. } = target.as_ref() else {
                    normalizer_feedback::unreachable!();
                };
                let rows = elements
                    .iter()
                    .map(|row| {
                        let (domain, body) = self.expression(row, scope)?;
                        matches!(domain, Domain::Array | Domain::NullReference).then_some(body)
                    })
                    .collect::<Option<Vec<_>>>()?;
                (Integer, Node::InlineMatrixLength { rows })
            }
            J::FieldAccess { target, field } => {
                if let J::SizedArrayAllocation { element_type, dimensions, .. } = target.as_ref() {
                    if field == "length" && crate::admission::integral(element_type) {
                        return self.sized_array_length(dimensions, scope);
                    }
                    normalizer_feedback::unreachable!(
                        "source admission permits only a checked integral outer length observation"
                    );
                }
                if let Some(derived) = self.nested_borrowed_record_field(expression, scope) {
                    return Some(derived);
                }
                if let Some(owner) = self.evidence.call_site_bindings.enum_member_owner(expression) {
                    let domain = self.local_domain(&JavaType::Class(owner.into()))?;
                    return Some((domain, enum_member_reference(owner, field)));
                }
                let (shape, object) = if let J::ArrayAccess { target, index } = target.as_ref() {
                    let (domain, array, index) = self.array_operands(target, index, scope)?;
                    if let Domain::RecordArray(layout) = domain {
                        let field_domain = self.layout_field(layout, field)?;
                        if !matches!(field_domain, Integer | Bool) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:652:68", None, None) }
                        return Some((
                            field_domain,
                            Node::RecordArrayField {
                                array: Box::new(array),
                                index: Box::new(index),
                                field: field.clone(),
                                returns: field_domain.ty(),
                            },
                        ));
                    }
                    Self::array_element(domain, array, index)?
                } else {
                    self.expression(target, scope)?
                };
                if field == "length"
                    && matches!(
                        shape,
                        Domain::Array
                            | Domain::NonIntArray(_)
                            | Domain::NestedArray(_) | Domain::NestedTextArray
                            | Domain::RecordArray(_)
                            | Domain::ReferenceArrayView
                            | Domain::TextArray
                            | Domain::Rows(_)
                    )
                {
                    return Some((
                        Integer,
                        Node::ArrayLength {
                            array: Box::new(object),
                        },
                    ));
                }
                if let Domain::GenericProduct(layout) = shape {
                    return self.generic_product_field(layout, object, field);
                }
                if let Domain::ProjectedRecord(layout) = shape {
                    let record = self.program.classes().get(layout)?;
                    let field_info = record.fields().iter().find(|f| {
                        if f.is_static() {
                            normalizer_feedback::unreachable!(
                                "projected record has only instance fields"
                            );
                        }
                        f.name() == field
                    })?;
                    let domain = self.field_domain(record, field_info)?;
                    if !matches!(
                        domain,
                        Domain::Integer | Domain::Bool | Domain::Text | Domain::NullableText
                            | Domain::Object(_) | Domain::WideValue
                    ) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:706:23", None, None) }
                    return Some(Self::projected_field(domain, Box::new(object), field));
                }
                let layout = match shape {
                    Domain::Object(layout) | Domain::OrderedRow(layout) => layout,
                    _ => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN expression_to_ir:947:26:947:37:L", None, None) },
                };
                let domain = self.layout_field(layout, field)?;
                if matches!(shape, Domain::OrderedRow(_)) {
                    return Some((
                        domain,
                        Node::OrderedRowField {
                            row: Box::new(object),
                            field: field.clone(),
                            returns: domain.ty(),
                        },
                    ));
                }
                let domain =
                    if domain == Domain::Text && !self.program.classes()[layout].is_record() {
                        Domain::NullableText
                    } else {
                        domain
                    };
                (
                    domain,
                    Node::ObjectField {
                        object: Box::new(object),
                        field: field.clone(),
                        returns: domain.ty(),
                    },
                )
            }
            J::New { java_type, args }
                if args.is_empty() && crate::admission::native_text_map_allocation(self.program, java_type) =>
            {
                (Domain::LocalTextMap, Node::TextMapEmpty)
            }
            J::New {
                java_type: java_type @ JavaType::Generic(..),
                args,
            } => {
                let java_type = self
                    .evidence
                    .product_constructor_bindings
                    .selected(expression)
                    .unwrap_or(java_type);
                let domain @ Domain::GenericProduct(layout) = self.local_domain(java_type)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:750:98", None, None) };
                let proof =
                    crate::admission::generic_product::instantiated(self.program, java_type)?;
                if !proof.has_constructor(args.len()) {
                    normalizer_feedback::unreachable!(
                        "source admission checked the generic product constructor arity"
                    );
                }
                let arguments = args
                    .iter()
                    .enumerate()
                    .map(|(index, arg)| {
                        let expected = self.product_value_domain(&proof.argument_type(args.len(), index)?)?;
                        self.destination_expression(arg, scope, expected)
                    })
                    .collect::<Option<Vec<_>>>()?;
                let owner = self.program.classes().get(layout.class)?;
                let body = if owner.supertype().is_some() || proof.needs_receiver_execution(args.len()) {
                    // Storage mapping alone cannot execute a superclass body
                    // or a write to a distinct acquired receiver.
                    self.construct_product_object(layout, arguments)?
                } else {
                    self.construct_generic_product(&proof, arguments)?
                };
                (domain, self.with_class_startup(owner, body, domain.ty())?)
            }
            J::New { java_type, args } => {
                let Domain::Object(layout) = self.local_domain(java_type)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:777:81", None, None) };
                let (domain, body) = self.construct(layout, expression, args, scope)?;
                let owner = self.program.classes().get(layout)?;
                return Some((domain, self.with_class_startup(owner, body, domain.ty())?));
            }
            J::Lit(JavaLit::Null) => Self::constant(Domain::NullReference, b::lit_null()),
            J::Lit(JavaLit::Int(value)) => Self::constant(Integer, b::lit_int(i64::from(*value))),
            J::Lit(JavaLit::Decimal {
                digits,
                radix,
                power,
                single,
            }) => {
                let literal = b::from_radix_digits(digits, *radix, (*power)?)?;
                if self.evidence.call_site_bindings.observes_native_decimal_display {
                    (Domain::NativeDecimal, literal.admit_native_decimal(*single))
                } else {
                    Self::constant(Domain::NativeDecimal, literal)
                }
            }
            J::Lit(JavaLit::Long(value)) => Self::constant(Integer, b::lit_int(*value)),
            J::Lit(JavaLit::Char(value)) => Self::constant(Integer, b::lit_int(i64::from(*value))),
            J::Lit(JavaLit::Bool(value)) => Self::constant(Bool, b::lit_bool(*value)),
            J::Lit(JavaLit::Str(value)) => Self::constant(Text, b::interned_text(value.encode_utf16().collect())),
            J::Lit(JavaLit::StrUnits(units)) => Self::constant(Text, b::interned_text(units.to_vec())),

            J::Assign { target, value, is_compound } => {
                if let (false, J::ArrayAccess { target: array, index }) =
                    (*is_compound, target.as_ref())
                {
                    let (Domain::Array | Domain::NonIntArray(_), array) =
                        self.expression(array, scope)?
                    else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:811:26", None, None) };
                    let (Integer, index) = self.expression(index, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:814:80", None, None) };
                    let (Integer, value) = self.expression(value, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:815:80", None, None) };
                    return Some((
                        Integer,
                        Node::AssignArrayElement {
                            array: Box::new(array),
                            index: Box::new(index),
                            value: Box::new(value),
                            out_of_bounds: "java.lang.ArrayIndexOutOfBoundsException".into(),
                        },
                    ));
                }
                let J::Ident(name) = target.as_ref() else {
                    normalizer_feedback::unreachable!(
                        "assignment expression admission requires a lexical slot target"
                    );
                };
                let domain = *scope.get(name)?;
                if !(matches!(domain, Integer | Bool)
                    || (!is_compound && matches!(domain, Domain::Array | Domain::NonIntArray(_))))
                {
                    normalizer_feedback::unreachable!("the assignment expression has a checked local slot domain");
                }
                // A compound assignment's RHS already contains the reference
                // to this same slot as its left operand. The kernel reads
                // the old value before evaluating the right operand.
                let value = self.destination_expression(value, scope, domain)?;
                (
                    domain,
                    Node::AssignLocal {
                        name: name.clone(),
                        value: Box::new(value),
                    },
                )
            }

            update if crate::admission::source_local_update(update).is_some() => {
                let (name, op) = crate::admission::source_local_update(update)?;
                if let Some(root) = self.static_state_root(&J::Ident(name.into()), scope) {
                    return Some((Integer, self.update_static_state(root, op)));
                }
                (Integer, (Self::update_integer_slot(
                    scope, name, op, self.evidence.call_site_bindings.switch_update_storage(update),
                )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:796:27", None, None)))
            }
            J::UnaryOp { op: U::BitNot, operand } => {
                let (Integer, value) = self.expression(operand, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:855:78", None, None) };
                (Integer, Node::WordComplement {
                    width: literal_word_width(operand)?,
                    value: Box::new(value),
                })
            }
            J::BinOp { op: op @ (B::ShiftLeft | B::ShiftRight), left, right } => {
                let (Integer, value) = self.expression(left, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:862:75", None, None) };
                let (Integer, distance) = self.expression(right, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:863:79", None, None) };
                (Integer, Node::WordShift {
                    width: literal_word_width(left)?,
                    operator: if *op == B::ShiftLeft { SignedShift::Left } else { SignedShift::Right },
                    value: Box::new(value),
                    distance: Box::new(distance),
                })
            }
            J::UnaryOp {
                op: U::Neg,
                operand,
            } => {
                let (domain, value) = self.expression(operand, scope)?;
                let value = Box::new(value);
                match domain {
                    Integer => (Integer, Node::Neg { value }),
                    Domain::NativeDecimal => (domain, Node::ExactDecimalNegation { value }),
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:880:26", None, None),
                }
            }
            J::UnaryOp {
                op: U::Not,
                operand,
            } => {
                let (Bool, value) = self.primitive_expression(operand, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:887:85", None, None) };
                (
                    Bool,
                    Node::Not {
                        value: Box::new(value),
                    },
                )
            }
            J::InstanceOf {
                value,
                target,
                binding: None,
            } => {
                let (domain, value) = self.expression(value, scope)?;
                let value = Box::new(value);
                let source_reference = matches!(
                    domain,
                    Domain::Object(_)
                        | Domain::Interface(_)
                        | Domain::SpecializedInterface(_, _)
                        | Domain::NullReference
                );
                if matches!(target, JavaType::Generic(..))
                    && matches!(
                        domain,
                        Domain::GenericProduct(_) | Domain::NullReference
                    )
                {
                    // Admission proved the instantiation. The runtime test
                    // observes the acquired reference's presence.
                    (Bool, Node::ReferencePresent { value })
                } else if let Some(nominal) = self
                    .local_domain(target)
                    .and_then(Domain::integral_array_nominal)
                {
                    let test = if domain.integral_array_nominal() == Some(nominal) {
                        Node::ArrayNullTest { array: value, present: true }
                    } else {
                        Node::NominalTypeTest {
                            value,
                            accepted: BTreeSet::from([nominal.into()]),
                        }
                    };
                    (Bool, test)
                } else if crate::admission::platform_string_type(self.program, target)
                    && matches!(
                        domain,
                        Domain::Text | Domain::NullableText | Domain::WideValue | Domain::NullReference
                    )
                {
                    (Bool, Node::WideTextTest { value })
                } else if crate::admission::root_object_type(self.program, target) {
                    match domain {
                        Domain::Array | Domain::NonIntArray(_) | Domain::NestedArray(_) | Domain::NestedTextArray
                        | Domain::RecordArray(_) | Domain::ReferenceArrayView => (
                            Bool,
                            Node::ArrayNullTest { array: value, present: true },
                        ),
                        _ if source_reference || matches!(domain, Domain::Text | Domain::WideValue) => (
                            Bool,
                            Node::ReferencePresent { value },
                        ),
                        _ => raise(Unexpected, "unobserved path R72", None, None),
                    }
                } else if source_reference
                    || matches!(domain, Domain::KnownWideReference | Domain::WideValue)
                {
                    let accepted = self.nominal_test_targets(target)?;
                    (Bool, Node::NominalTypeTest { value, accepted })
                } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:961:24", None, None) }
            }
            J::Cast { target_type, operand }
                if crate::admission::platform_string_type(self.program, target_type) =>
            {
                let (domain, value) = self.expression(operand, scope)?;
                match domain {
                    Domain::Text | Domain::NullableText => (domain, value),
                    _ => (Domain::NullableText, Node::CheckedWideTextCast { value: Box::new(value) }),
                }
            }
            J::Cast {
                target_type: JavaType::Primitive(target),
                operand,
            } => {
                let value = match self.primitive_expression(operand, scope)? {
                    (Integer, operand) if self.evidence.call_site_bindings.narrows_int_cast(expression) => {
                        Node::NarrowInteger {
                            storage: NarrowIntegerStorage::SignedInt,
                            value: Box::new(operand),
                        }
                    }
                    (Integer, operand) => operand,
                    (Domain::NativeDecimal, operand) => Node::DecimalToSignedInteger {
                        value: Box::new(operand),
                        width: match target.as_str() {
                            "int" => WordWidth::Int32,
                            "long" => WordWidth::Int64,
                            _ => normalizer_feedback::unreachable!("admitted decimal cast has a signed integer target"),
                        },
                    },
                    (Domain::KnownWideReference, value) if ({ normalizer_feedback::expect_condition(target == "long", true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:985:60"); true }) => {
                        // This domain holds null or source object references.
                        // A present object cannot pass the narrowing to Long.
                        Node::Action {
                            returns: Ty::Integer,
                            steps: vec![Action::Branch {
                                    condition: Node::ReferencePresent { value: Box::new(value) },
                                    yes: vec![Action::Throw {
                                        class: "java.lang.ClassCastException".into(),
                                        payload: None,
                                        cause: None,
                                    }],
                                    no: vec![Action::Throw {
                                        class: "java.lang.NullPointerException".into(),
                                        payload: None,
                                        cause: None,
                                    }],
                                }],
                        }
                    }
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1003:26", None, None),
                };
                (Integer, value)
            }
            J::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let (Bool, cond) = self.primitive_expression(cond, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1012:81", None, None) };
                let (yes_type, yes) = self.expression(then_expr, scope)?;
                let (no_type, no) = self.expression(else_expr, scope)?;
                let domain = if yes_type == no_type {
                    yes_type
                } else if yes_type == Domain::NullReference
                    && matches!(
                        no_type,
                        Domain::Object(_) | Domain::Boxed(_) | Domain::GenericProduct(_) | Domain::TextArray
                    )
                {
                    no_type
                } else if no_type == Domain::NullReference
                    && matches!(
                        yes_type,
                        Domain::Object(_) | Domain::Boxed(_) | Domain::GenericProduct(_) | Domain::TextArray
                    )
                {
                    yes_type
                } else if let (Domain::Object(left), Domain::Object(right)) = (yes_type, no_type) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1033:99", None, None) } else if yes_type.primitive_operand() == no_type.primitive_operand() {
                    yes_type.primitive_operand()
                } else if matches!(
                    (yes_type, no_type),
                    (Domain::Text | Domain::NullableText, Domain::NullReference)
                        | (Domain::NullReference, Domain::Text | Domain::NullableText)
                        | (Domain::Text, Domain::NullableText)
                        | (Domain::NullableText, Domain::Text)
                ) {
                    Domain::NullableText
                } else {
                    Self::native_number_join(yes_type, no_type)?
                };
                let then = Box::new(Self::assignment(self.program, (yes_type, yes), domain)?);
                let otherwise = Box::new(Self::assignment(self.program, (no_type, no), domain)?);
                let value = if matches!(cond, Node::Var { .. } | Node::Const(_))
                    || matches!(domain, Domain::ProjectedRecord(_))
                {
                    Node::If { cond: Box::new(cond), then, otherwise }
                } else {
                    // Acquire the guard before choosing either arm. The
                    // checked result type remains available even if that
                    // acquisition ends the frame without a value.
                    let name = self.fresh_scoped_slot("conditional-guard");
                    Node::LetValue {
                        initializer: Box::new(cond),
                        body: Box::new(Node::If {
                            cond: Box::new(Node::Var { name: name.clone() }),
                            then,
                            otherwise,
                        }),
                        name,
                        returns: domain.ty(),
                    }
                };
                (domain, value)
            }
            J::BinOp { op, left, right } => {
                if *op == B::EagerAnd {
                    if let Some((operand, modulus)) = crate::admission::low_bit_mask(left, right) {
                        let (Integer, operand) = self.primitive_expression(operand, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1062:98", None, None) };
                        let divisor = Self::constant(Integer,
                            b::integral_from_radix_digits(&modulus.to_string(), 10, 0)?,
                        ).1;
                        let remainder = (exact_integer_arithmetic(
                            B::Mod, Box::new(operand), Box::new(divisor.clone()),
                        )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:997:41", None, None));
                        let name = self.fresh_scoped_slot("mask-remainder");
                        let value = Node::Var { name: name.clone() };
                        let condition = Node::Lt {
                            left: Box::new(value.clone()),
                            right: Box::new(Self::constant(Integer, b::lit_int(0)).1),
                        };
                        let adjusted = Node::Add {
                            left: Box::new(value.clone()),
                            right: Box::new(divisor),
                        };
                        return Some((Integer, Node::LetValue {
                            name,
                            initializer: Box::new(remainder),
                            body: Box::new(Node::If {
                                cond: Box::new(condition),
                                then: Box::new(adjusted),
                                otherwise: Box::new(value),
                            }),
                            returns: Ty::Integer,
                        }));
                    }
                }
                match (op, left.as_ref(), right.as_ref()) {
                    (B::Eq | B::Ne, J::Ident(name), J::Lit(JavaLit::Null))
                    | (B::Eq | B::Ne, J::Lit(JavaLit::Null), J::Ident(name))
                        if scope.get(name) == Some(&Domain::LocalTextMap) =>
                    {
                        let present = Node::ReferencePresent {
                            value: Box::new(Node::Var { name: name.clone() }),
                        };
                        let test = if ({ if *op == B::Eq { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB expression_to_ir:1243:39:1243:51:F", None, None) } }) {
                            Node::Not { value: Box::new(present) }
                        } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN expression_to_ir:1323:32:1325:26:L", None, None) };
                        return Some((Bool, test));
                    }
                    _ => {}
                }
                let (lhs, left_value) = self.expression(left, scope)?;
                let (rhs, right_value) = self.expression(right, scope)?;
                let (lhs, lhs_value, rhs, rhs_value) = if matches!(
                    op,
                    B::And | B::Or | B::EagerAnd | B::EagerOr | B::EagerXor
                        | B::Sub | B::Mul | B::Div | B::Mod | B::Lt | B::Le | B::Gt | B::Ge
                ) || (*op == B::Add && !matches!(lhs, Text | Domain::NullableText)
                    && !matches!(rhs, Text | Domain::NullableText))
                    || (matches!(op, B::Eq | B::Ne)
                        && (matches!(lhs, Integer | Bool | Domain::NativeDecimal)
                            || matches!(rhs, Integer | Bool | Domain::NativeDecimal)))
                {
                    let (lhs, left_value) = lhs.unbox(left_value);
                    let (rhs, right_value) = rhs.unbox(right_value);
                    (lhs, left_value, rhs, right_value)
                } else {
                    (lhs, left_value, rhs, right_value)
                };
                let (lhs, left) = self.concat_operand(left, lhs, lhs_value);
                let (rhs, right) = self.concat_operand(right, rhs, rhs_value);
                if let Some(domain) = Self::native_number_join(lhs, rhs) {
                    let left = Box::new(Self::assignment(self.program, (lhs, left), domain)?);
                    let right = Box::new(Self::assignment(self.program, (rhs, right), domain)?);
                    return Some(exact_decimal_operation(*op, left, right));
                }
                let (left, right) = (Box::new(left), Box::new(right));
                let concat = |left, right, nullable| {
                    (
                        Text,
                        if nullable {
                            Node::TextConcatDisplayingNull { left, right }
                        } else {
                            Node::TextConcat { left, right }
                        },
                    )
                };
                match (*op, lhs, rhs) {
                    (B::Add, Domain::Decimal | Domain::NullableDecimal, Text | Domain::NullableText)
                    | (B::Add, Text | Domain::NullableText, Domain::Decimal | Domain::NullableDecimal) => {
                        return self.refuse(
                            "NORM-PROJECT",
                            "BigDecimal text concatenation requires an explicit display conversion in preprocessing",
                        );
                    }
                    (B::Add, Text | Domain::NullableText, Domain::NativeDecimal) => {
                        let right = Box::new(Node::TextFromDisplayedDecimal { value: right });
                        concat(left, right, lhs == Domain::NullableText)
                    }
                    (B::Add, Domain::NativeDecimal, Text | Domain::NullableText) => {
                        let left = Box::new(Node::TextFromDisplayedDecimal { value: left });
                        concat(left, right, rhs == Domain::NullableText)
                    }
                    (B::Add, Text | Domain::NullableText, Bool) => {
                        concat(left, Self::boolean_as_text(right), lhs == Domain::NullableText)
                    }
                    (B::Add, Bool, Text | Domain::NullableText) => {
                        concat(Self::boolean_as_text(left), right, rhs == Domain::NullableText)
                    }
                    (B::Add, Domain::NullableText, Domain::NullReference) => concat(
                        left,
                        Box::new(Self::constant(Text, b::lit_str("null")).1),
                        true,
                    ),
                    (B::Add, Domain::NullReference, Domain::NullableText) => concat(
                        Box::new(Self::constant(Text, b::lit_str("null")).1),
                        right,
                        true,
                    ),
                    (B::Add, Text, Domain::NullReference) => (
                        Text,
                        Node::TextConcat {
                            left,
                            right: Box::new(Self::constant(Text, b::lit_str("null")).1),
                        },
                    ),
                    (B::Add, Domain::NullReference, Text) => (
                        Text,
                        Node::TextConcat {
                            left: Box::new(Self::constant(Text, b::lit_str("null")).1),
                            right,
                        },
                    ),
                    (B::Add, Text | Domain::NullableText, Text | Domain::NullableText)
                        if lhs == Domain::NullableText || rhs == Domain::NullableText =>
                    {
                        (Text, Node::TextConcatDisplayingNull { left, right })
                    }
                    (B::Add, Text, Text) => (Text, Node::TextConcat { left, right }),
                    (B::Add | B::Sub | B::Mul | B::Div | B::Mod, Integer, Integer) => {
                        (Integer, exact_integer_arithmetic(*op, left, right)?)
                    }
                    (B::Gt, Integer, Integer) => (Bool, Node::Gt { left, right }),
                    (B::Lt, Integer, Integer) => (Bool, Node::Lt { left, right }),
                    (B::Ge, Integer, Integer) => (Bool, Node::Ge { left, right }),
                    (B::Le, Integer, Integer) => (Bool, Node::Le { left, right }),
                    (B::Eq | B::Ne, Domain::ProjectedRecord(_), _)
                    | (B::Eq | B::Ne, _, Domain::ProjectedRecord(_)) => {
                        return self.refuse(
                            "NORM-PROJECT",
                            "member choice record has content but no Java reference identity",
                        );
                    }
                    (B::Eq | B::Ne, Domain::Array | Domain::NestedTextArray, Domain::NullReference) => (
                        Bool,
                        Node::ArrayNullTest {
                            array: left,
                            present: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Domain::NullReference, Domain::Array | Domain::NestedTextArray) => (
                        Bool,
                        Node::ArrayNullTest {
                            array: right,
                            present: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Domain::Array, Domain::Array) => {
                        let test = Node::ArrayEqual { left, right };
                        (
                            Bool,
                            if *op == B::Eq {
                                test
                            } else {
                                Node::Not {
                                    value: Box::new(test),
                                }
                            },
                        )
                    }
                    (B::Eq | B::Ne, Domain::OrderedRow(_), Domain::NullReference) => (
                        Bool,
                        Node::OrderedRowPresent {
                            row: left,
                            present: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Domain::NullReference, Domain::OrderedRow(_)) => (
                        Bool,
                        Node::OrderedRowPresent {
                            row: right,
                            present: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Text | Domain::NullableText, Domain::NullReference) => (
                        Bool,
                        Node::TextNullTest {
                            value: left,
                            different: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Domain::NullReference, Text | Domain::NullableText) => (
                        Bool,
                        Node::TextNullTest {
                            value: right,
                            different: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, Text | Domain::NullableText, Text | Domain::NullableText)
                        if self.evidence.call_site_bindings.compares_interned_text(expression) =>
                    {
                        let test = Node::TextEqual { left, right };
                        (
                            Bool,
                            if *op == B::Eq {
                                test
                            } else {
                                Node::Not { value: Box::new(test) }
                            },
                        )
                    }
                    (B::Eq | B::Ne, Domain::NullableDecimal, Domain::NullReference)
                    | (B::Eq | B::Ne, Domain::NullReference, Domain::NullableDecimal)
                    | (B::Eq | B::Ne, Text | Domain::NullableText, Text | Domain::NullableText) => (
                        Bool,
                        Node::LocalReferenceEqual {
                            left,
                            right,
                            different: *op == B::Ne,
                        },
                    ),
                    (B::Eq | B::Ne, a, z)
                        if (a.integral_array_nominal().is_some()
                            && matches!(z, Domain::WideValue | Domain::KnownWideReference))
                            || (z.integral_array_nominal().is_some()
                                && matches!(a, Domain::WideValue | Domain::KnownWideReference)) =>
                    {
                        (
                            Bool,
                            Node::LocalReferenceEqual {
                                left: Box::new((Self::assignment(
                                    self.program,
                                    (a, *left),
                                    Domain::WideValue,
                                )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1214:48", None, None))),
                                right: Box::new((Self::assignment(
                                    self.program,
                                    (z, *right),
                                    Domain::WideValue,
                                )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1219:49", None, None))),
                                different: *op == B::Ne,
                            },
                        )
                    }
                    (B::Eq | B::Ne, a, z)
                        if (matches!(a, Domain::WideValue | Domain::KnownWideReference)
                            || matches!(z, Domain::WideValue | Domain::KnownWideReference)) =>
                    {
                        if let (
                            Domain::WideValue | Domain::KnownWideReference | Domain::Object(_) | Domain::Boxed(_) | Domain::NullReference,
                            Domain::WideValue | Domain::KnownWideReference | Domain::Object(_) | Domain::Boxed(_) | Domain::NullReference,
                        ) = (a, z) {
                            (
                                Bool,
                                Node::LocalReferenceEqual {
                                    left,
                                    right,
                                    different: *op == B::Ne,
                                },
                            )
                        } else {
                            raise(Unexpected, "unobserved path R75/R76", None, None)
                        }
                    }
                    (
                        B::Eq | B::Ne,
                        a @ (Domain::Object(_)
                        | Domain::GenericProduct(_)
                        | Domain::Interface(_)
                        | Domain::SpecializedInterface(_, _)
                        | Domain::Boxed(_)
                        | Domain::NullReference),
                        z @ (Domain::Object(_)
                        | Domain::GenericProduct(_)
                        | Domain::Interface(_)
                        | Domain::SpecializedInterface(_, _)
                        | Domain::Boxed(_)
                        | Domain::NullReference),
                    ) if a == z
                        || a == Domain::NullReference
                        || z == Domain::NullReference
                        || matches!((a, z), (Domain::Object(lhs), Domain::Object(rhs))
                            if ({ if crate::admission::related_source_classes(self.program, &self.program.classes()[lhs], &self.program.classes()[rhs]) { true } else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN expression_to_ir:1569:32:1569:146:F", None, None) } }))
                        || matches!((a, z), (Domain::Object(layout), interface @ (Domain::Interface(_) | Domain::SpecializedInterface(_, _)))
                            | (interface @ (Domain::Interface(_) | Domain::SpecializedInterface(_, _)), Domain::Object(layout))
                            if ({ normalizer_feedback::expect_condition(Self::object_implements_interface(self.program, layout, interface), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1267:32"); true })) =>
                    {
                        (
                            Bool,
                            Node::LocalReferenceEqual {
                                left,
                                right,
                                different: *op == B::Ne,
                            },
                        )
                    }
                    (B::Eq, a, z) if ({ normalizer_feedback::expect_condition(a == z, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1356:38"); true }) && matches!(a, Integer | Bool) => {
                        (Bool, Node::Eq { left, right })
                    }
                    (B::Ne, a, z) if ({ normalizer_feedback::expect_condition(a == z, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1359:38"); true }) && matches!(a, Integer | Bool) => (
                        Bool,
                        Node::Not {
                            value: Box::new(Node::Eq { left, right }),
                        },
                    ),
                    (B::EagerAnd | B::EagerOr | B::EagerXor, Bool, Bool) => {
                        (Bool, eager_boolean(*op, left, right)?)
                    }
                    (B::And, Bool, Bool) => (
                        Bool,
                        Node::If {
                            cond: left,
                            then: right,
                            otherwise: Box::new(Self::constant(Bool, b::lit_bool(false)).1),
                        },
                    ),
                    (B::Or, Bool, Bool) => (
                        Bool,
                        Node::If {
                            cond: left,
                            then: Box::new(Self::constant(Bool, b::lit_bool(true)).1),
                            otherwise: right,
                        },
                    ),
                    _ => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFN expression_to_ir:1613:26:1613:37:L", None, None) },
                }
            }
            J::MethodCall {
                target: Some(receiver),
                args,
                ..
            } if self.evidence.call_site_bindings.unavailable_string_equals(expression) => {
                let [argument] = args.as_slice() else {
                    normalizer_feedback::unreachable!("checked String.equals has one argument");
                };
                let receiver = self.expression(receiver, scope)?.1;
                let argument = self.expression(argument, scope)?.1;
                // Operands are acquired in source order. Their values do
                // not implement or model the unavailable method's body.
                (
                    Domain::Bool,
                    Node::UnavailableCall {
                        location: self.entry_locator.into(),
                        target: crate::admission::PLATFORM_STRING_EQUALS.into(),
                        returns: Ty::Bool,
                        operands: vec![receiver, argument],
                        check_object_receiver: true,
                    },
                )
            }
            J::MethodCall {
                target: Some(target),
                method,
                args,
            } if matches!(target.as_ref(), J::Ident(name) if name == "N" && !scope.contains_key(name))
                && crate::decimal_bindings::quotient_intrinsic(
                    self.program, self.owner, &format!("N.{method}")
                ) =>
            {
                let [left, right] = args.as_slice() else {
                    normalizer_feedback::unreachable!("admitted N.quotient has two operands");
                };
                let (Integer, left) = self.expression(left, scope)? else {
                    normalizer_feedback::unreachable!("admitted N.quotient dividend has integer domain");
                };
                let (Integer, right) = self.expression(right, scope)? else {
                    normalizer_feedback::unreachable!("admitted N.quotient divisor has integer domain");
                };
                (
                    Integer,
                    exact_integer_arithmetic(B::Div, Box::new(left), Box::new(right))?,
                )
            }
            J::MethodCall {
                target: Some(target),
                method,
                args,
            } if matches!(target.as_ref(), J::Ident(name) if name == "N" && !scope.contains_key(name))
                && crate::sequence_bindings::length_intrinsic(
                    self.program, self.owner, &format!("N.{method}")
                ) =>
            {
                let [value] = args.as_slice() else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "[盲点暴力改写] DFB expression_to_ir:1547:21:1547:28:F", None, None) };
                let (_, array) = self.expression(value, scope)?;
                (Integer, Node::ArrayLength { array: Box::new(array) })
            }
            J::MethodCall {
                target: Some(target),
                method,
                args,
            } if matches!(target.as_ref(), J::Ident(name) if name == "N" && !scope.contains_key(name))
                && crate::text_bindings::clock_intrinsic(
                    self.program,
                    self.owner,
                    &format!("N.{method}"),
                    args.len(),
                ) =>
            {
                (Integer, Node::ReadClock)
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name) if name == "N" && !scope.contains_key(name))
                && crate::decimal_bindings::decimal_intrinsic(
                    self.program,
                    self.owner,
                    &format!("N.{method}"),
                )
                .is_some() =>
            {
                use crate::decimal_bindings::{decimal_intrinsic, DecimalIntrinsic};
                match (
                    decimal_intrinsic(self.program, self.owner, &format!("N.{method}"))?,
                    args.as_slice(),
                ) {
                    (DecimalIntrinsic::Multiply, [left, right]) => {
                        let (Domain::Decimal, left) = self.expression(left, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1419:90", None, None) };
                        let (Domain::Decimal, right) = self.expression(right, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1422:92", None, None) };
                        (
                            Domain::Decimal,
                            Node::DecimalProduct {
                                left: Box::new(left),
                                right: Box::new(right),
                            },
                        )
                    }
                    (DecimalIntrinsic::Round, [value, scale, mode]) => {
                        let mode = RoundMode::parse(mode)?;
                        let (Domain::Decimal, value) = self.expression(value, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1435:92", None, None) };
                        let (Integer, scale) = self.expression(scale, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1438:84", None, None) };
                        (
                            Domain::Decimal,
                            self.decimal_round(mode, value, scale, scope)?,
                        )
                    }
                    _ => normalizer_feedback::unreachable!(
                        "exact decimal intrinsic arity was validated in source admission"
                    ),
                }
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name) if name == "N" && !scope.contains_key(name))
                && crate::text_bindings::source_intrinsic(
                    self.program,
                    self.owner,
                    &format!("N.{method}"),
                    args.len(),
                )
                .is_some() =>
            {
                use crate::text_bindings::SourceIntrinsic;
                let (domain, value) = self.expression(args.first()?, scope)?;
                if !matches!(domain, Text | Domain::NullableText | Domain::NullReference) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1466:91", None, None) }
                match crate::text_bindings::source_intrinsic(
                    self.program,
                    self.owner,
                    &format!("N.{method}"),
                    args.len(),
                )
                .expect_invariant("source text intrinsic was selected by the arm guard")
                {
                    SourceIntrinsic::Trim => (
                        if domain == Text {
                            Text
                        } else {
                            Domain::NullableText
                        },
                        Node::TrimText {
                            value: Box::new(value),
                        },
                    ),
                    SourceIntrinsic::DefaultIfBlank => {
                        let fallback = self.checked_value(args.get(1)?, scope, Text)?;
                        (
                            Text,
                            Node::DefaultTextIfBlank {
                                value: Box::new(value),
                                fallback: Box::new(fallback),
                            },
                        )
                    }
                }
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if !self.instance
                && matches!(receiver.as_ref(),J::Ident(name)
                    if !scope.contains_key(name) && self.owner.fields().iter().any(|f|f.is_static() && f.name()==name)) =>
            {
                let J::Ident(field) = receiver.as_ref() else {
                    normalizer_feedback::unreachable!()
                };
                return self.static_receiver_call(self.owner, field, method, args, expression, scope);
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if self.bound_assembly(receiver, scope).is_some() => {
                let (domain, value) = self.expression(receiver, scope)?;
                return match domain {
                    Domain::Object(layout) => self.local_call(ReceiverLayout::Object(layout), value, method, args, scope),
                    Domain::GenericProduct(layout) => self.local_call_bound(
                        ReceiverLayout::GenericProduct(layout),
                        value,
                        method,
                        args,
                        scope,
                        self.evidence
                            .call_site_bindings
                            .selected(expression)
                            .map(str::to_owned),
                    ),
                    Domain::Interface(layout) => {
                        self.virtual_call(Domain::Interface(layout), value, method, args, scope, expression)
                    }
                    _ => normalizer_feedback::unreachable!(
                        "an admitted assembly dependency has a source object or interface domain"
                    ),
                };
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if self.instance
                && !matches!(receiver.as_ref(), J::Ident(name) if scope.contains_key(name))
                && crate::admission::source_ports::receiver(receiver).is_some_and(|field| {
                    self.owner.fields().iter().any(|declared| {
                        declared.name() == field
                            && crate::admission::source_ports::marked(self.owner, declared)
                    })
                }) =>
            {
                let field = crate::admission::source_ports::receiver(receiver)?;
                if let Some(target) = self.evidence.call_site_bindings.source_body(expression) {
                    return self.assembled_port_source_call(field, target, args, scope);
                }
                let contract = format!("{}.{field}.{method}", self.owner.full_name());
                let declared = self.evidence.ports.get(&contract)?;
                let endpoint = format!("{}.{field}.{method}", self.public_receiver.as_ref()?);
                let contract = if let Some(assembly) = &self.wrapper_receiver {
                    let (_, receiver) = assembly
                        .split_once('#')
                        .expect_invariant("an assembled receiver includes its qualified source field");
                    format!("{receiver}.{contract}")
                } else {
                    contract
                };
                if !self.used_ports.contains_key(&contract) {
                    let (port, record_arguments) = port_binding::contract(self.program, declared)
                        .map_err(|error| {
                            self.rejection.borrow_mut().get_or_insert(error);
                        })
                        .ok()?;
                    let domain = if declared.nullable_text_return {
                        Domain::NullableText
                    } else {
                        Domain::declared(&declared.returns, self.program).or_else(|| {
                            self.declared_record_owner(&declared.returns).map(Domain::ProjectedRecord)
                        })?
                    };
                    self.used_ports.insert(contract.clone(), PortUse {
                        domain, location: endpoint.clone(), contract: port, record_arguments,
                    });
                }
                let used = &self.used_ports[&contract];
                if ({ normalizer_feedback::expect_condition(used.location != endpoint, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1585:20"); false }) || ({ normalizer_feedback::expect_condition(declared.params.len() != args.len(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1585:49"); false }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1585:85", None, None) }
                let returns = used.domain;
                let record_arguments = used.record_arguments.clone();
                let args = args
                    .iter()
                    .zip(&declared.params)
                    .map(|(arg, parameter)| {
                        let domain = if parameter.nullable_text {
                            Domain::NullableText
                        } else {
                            self.local_domain(&parameter.java_type)?
                        };
                        self.destination_expression(arg, scope, domain)
                    })
                    .collect::<Option<Vec<_>>>()?;
                (
                    returns,
                    Node::ExternalCall {
                        contract,
                        endpoint,
                        args,
                        record_arguments,
                    },
                )
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name)
                    if !scope.contains_key(name) && name != "this"
                        && ({ normalizer_feedback::expect_condition(!self.owner.fields().iter().any(|field| field.name()==name), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1528:28"); true })
                        && self.program.find_class(name).is_some()) =>
            {
                let J::Ident(name) = receiver.as_ref() else {
                    normalizer_feedback::unreachable!(
                        "a class-qualified receiver matched by the guard must be an identifier"
                    );
                };
                let owner = self.program.find_class(name)?;
                return self.static_call(owner, method, args, expression, scope);
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name) if matches!(scope.get(name), Some(Domain::OpenInterface(_)))) =>
            {
                let (Domain::OpenInterface(layout), acquired) = self.expression(receiver, scope)?
                else {
                    normalizer_feedback::unreachable!(
                        "a scoped open-interface identifier lowers with its bound domain"
                    );
                };
                let interface = self.program.classes().get(layout)?;
                let declaration = (crate::admission::interface_call_signature(
                    self.program, interface, method, args.len(), self.evidence.call_site_bindings.selected(expression),
                )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1552:35", None, None));
                let returns = self.local_domain(declaration.return_type())?;
                let operands = std::iter::once(Some(acquired))
                    .chain(args.iter().zip(declaration.params()).map(|(arg, (ty, _))| {
                        self.destination_expression(arg, scope, self.local_domain(ty)?)
                    }))
                    .collect::<Option<Vec<_>>>()?;
                (
                    returns,
                    Node::UnavailableCall {
                        location: self.entry_locator.into(),
                        target: format!("{}.{}", interface.full_name(), method),
                        returns: returns.ty(),
                        operands,
                        check_object_receiver: false,
                    },
                )
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(),J::Ident(name) if matches!(scope.get(name),Some(Domain::Interface(_) | Domain::SpecializedInterface(_,_)))) =>
            {
                let (domain, receiver) = self.expression(receiver, scope)?;
                return self.virtual_call(domain, receiver, method, args, scope, expression);
            }
            J::MethodCall {
                target: Some(qualifier),
                method,
                args,
            } if matches!(qualifier.as_ref(), J::Ident(name) if name == "super")
                || crate::admission::interface_super_qualifier(qualifier).is_some() =>
            {
                let (target, signature) = (if let Some(interface) =
                    crate::admission::interface_super_qualifier(qualifier)
                {
                    crate::admission::interface_super_method(
                        self.program, self.owner, interface, method, args.len(),
                    )
                } else {
                    crate::admission::class_super_method(
                        self.program, self.owner, method, args.len(),
                    )
                }).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1588:43", None, None));
                let values = args
                    .iter()
                    .zip(signature.params())
                    .map(|(arg, (ty, _))| {
                        self.destination_expression(arg, scope, self.local_domain(ty)?)
                    })
                    .collect::<Option<Vec<_>>>()?;
                let (function, returns) =
                    self.lower_receiver_callable(self.receiver_layout?, &target)?;
                let args = std::iter::once(Node::Var {
                    name: "this".into(),
                })
                .chain(values)
                .collect();
                (returns, self.receiver_layout?.invoke(function, args))
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if args.is_empty()
                && {
                    let layout = match receiver.as_ref() {
                        J::Ident(name) => scope.get(name).copied(),
                        J::New { java_type, .. } => self.local_domain(java_type),
                        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1714:30", None, None),
                    };
                    matches!(layout, Some(Domain::Object(layout) | Domain::ProjectedRecord(layout))
                    if crate::admission::implicit_record_accessor(&self.program.classes()[layout], method, 0))
                } =>
            {
                let (kind, value) = self.expression(receiver, scope)?;
                let (layout, projected) = match kind {
                    Domain::Object(i) => (i, false),
                    Domain::ProjectedRecord(i) => (i, true),
                    _ => normalizer_feedback::unreachable!(
                        "record accessor receiver lowers with its selected carrier domain"
                    ),
                };
                return self.record_component(layout, value, method, projected);
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name) if matches!(scope.get(name), Some(Domain::ProjectedRecord(_)))) => {
                let (Domain::ProjectedRecord(layout), value) = self.expression(receiver, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1735:103", None, None) };
                let owner = self.program.classes().get(layout)?;
                if let Some((field, _)) = crate::admission::source_record_accessor(owner, method, args.len()) {
                    let domain = self.layout_field(layout, field)?;
                    Self::projected_field(domain, Box::new(value), field)
                } else {
                    return self.local_call(ReceiverLayout::Receipt(layout), value, method, args, scope);
                }
            }
            J::MethodCall {
                target,
                method,
                args,
            } if (target.is_none()
                || matches!(target.as_deref(), Some(J::Ident(name)) if name == "this"))
                && crate::admission::lexical_interface_method(self.owner, method, args.len())
                    .is_some_and(|(_, m)| {
                        (target.is_none() || !m.is_static())
                            && (self.receiver_layout.is_some() || m.is_static())
                    }) =>
            {
                let owner = self.owner;
                let (target, member) =
                    crate::admission::lexical_interface_method(owner, method, args.len())?;
                if member.is_static() {
                    return self.static_call(owner, method, args, expression, scope);
                }
                let values = args
                    .iter()
                    .zip(member.params())
                    .map(|(arg, (ty, _))| {
                        self.destination_expression(arg, scope, self.local_domain(ty)?)
                    })
                    .collect::<Option<Vec<_>>>()?;
                let (function, returns) =
                    self.lower_receiver_callable(self.receiver_layout?, &target)?;
                let args = std::iter::once(Node::Var {
                    name: "this".into(),
                })
                .chain(values)
                .collect();
                (returns, self.receiver_layout?.invoke(function, args))
            }
            J::MethodCall {
                target,
                method,
                args,
            } if self.owner.is_interface()
                && ({ normalizer_feedback::expect_condition(self.receiver_layout.is_some(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1785:20"); true })
                && (target.is_none() || matches!(target.as_deref(), Some(J::Ident(name)) if ({ normalizer_feedback::expect_condition(name == "this", true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1694:93"); true }))) =>
            {
                let signature = (crate::admission::interface_call_signature(
                    self.program, self.owner, method, args.len(), self.evidence.call_site_bindings.selected(expression),
                )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1696:33", None, None));
                let shape = self.receiver_layout?;
                let actual = self.program.classes().get(shape.layout())?;
                let target =
                    crate::admission::selected_interface_method(self.program, actual, signature)?;
                let values = args
                    .iter()
                    .zip(signature.params())
                    .map(|(arg, (ty, _))| {
                        self.destination_expression(arg, scope, self.local_domain(ty)?)
                    })
                    .collect::<Option<Vec<_>>>()?;
                let (function, returns) = self.lower_receiver_callable(shape, &target)?;
                let args = std::iter::once(Node::Var {
                    name: "this".into(),
                })
                .chain(values)
                .collect();
                (returns, self.receiver_layout?.invoke(function, args))
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(), J::Ident(name) if matches!(scope.get(name), Some(Domain::GenericProduct(_)))) => {
                let (Domain::GenericProduct(layout), receiver) = self.expression(receiver, scope)? else { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1815:105", None, None) };
                return self.class_call(
                    ReceiverLayout::GenericProduct(layout), receiver, method, args, scope,
                    self.evidence.call_site_bindings.selected(expression),
                );
            }
            J::MethodCall {
                target: Some(receiver),
                method,
                args,
            } if matches!(receiver.as_ref(),J::Ident(name) if matches!(scope.get(name),Some(Domain::Object(_))))
                || matches!(
                    receiver.as_ref(),
                    J::New {
                        java_type: JavaType::Class(_),
                        ..
                    }
                ) =>
            {
                let local = matches!(receiver.as_ref(), J::Ident(name) if name != "this");
                let (Domain::Object(layout), receiver) = self.expression(receiver, scope)? else {
                    normalizer_feedback::unreachable!(
                        "an object slot or a successful class construction has an object domain"
                    );
                };
                let selected = self.evidence.call_site_bindings.selected(expression);
                if local {
                    let receiver_layout = self.inherited_product_layout(layout)
                        .map_or(ReceiverLayout::Object(layout), ReceiverLayout::GenericProduct);
                    return self.class_call(receiver_layout, receiver, method, args, scope, selected);
                }
                return self.local_call_bound(
                    ReceiverLayout::Object(layout), receiver, method, args, scope,
                    selected.map(str::to_owned),
                );
            }
            J::MethodCall { target, method, args }
                if self.instance && ({ normalizer_feedback::expect_condition(!self.owner.is_interface(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1854:37"); true })
                    && (target.is_none()
                        || matches!(target.as_deref(), Some(J::Ident(name)) if ({ normalizer_feedback::expect_condition(name == "this", true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1762:80"); true })))
                    && crate::admission::named_method_for_arity(self.owner, method, args.len())
                        .is_some_and(|(_, declared)| declared.is_static()) =>
            {
                // An unqualified static member has no receiver in its callee frame.
                return self.static_call(self.owner, method, args, expression, scope);
            }
            J::MethodCall {
                target: None,
                method,
                args,
            } if self.receiver_layout.is_some() => {
                let selected = self.evidence.call_site_bindings.selected(expression);
                if crate::admission::method_for_call(self.owner, method, args.len(), selected)
                    .is_some_and(|(_, declaration)| declaration.is_static())
                { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1871:17", None, None) }
                return self.local_call_bound(
                    self.receiver_layout?,
                    Node::Var {
                        name: "this".into(),
                    },
                    method,
                    args,
                    scope,
                    selected.map(str::to_owned),
                );
            }
            J::MethodCall {
                target,
                method,
                args,
            } if target.is_none()
                || (({ normalizer_feedback::expect_condition(self.instance, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1890:21"); true })
                    && matches!(target.as_deref(), Some(J::Ident(name)) if ({ normalizer_feedback::expect_condition(name == "this", true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1795:76"); true }))) =>
            {
                let selected = self.evidence.call_site_bindings.selected(expression);
                let lexical = self.owner;
                let (declared, key, signature) =
                    crate::admission::method_for_call(lexical, method, args.len(), selected)
                        .map(|(key, method)| (lexical, key, method))
                        .or_else(|| {
                            self.instance
                                .then(|| {
                                    crate::admission::inherited_instance_method(
                                        self.program, lexical, lexical, method, args.len(),
                                    )
                                })
                                .flatten()
                        })?;
                let (owner, key, chosen) = if self.instance
                    && ({ normalizer_feedback::expect_condition(!signature.is_static(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1908:24"); true })
                    && declared.full_name() != self.entry_owner
                {
                    let actual = self.program.find_class(&self.entry_owner)?;
                    let key = (crate::admission::selected_class_method(
                        self.program, actual, declared, signature,
                    )).unwrap_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1816:31", None, None));
                    let (owner, _) = key.rsplit_once('.')?;
                    let owner = self.program.find_class(owner)?;
                    let chosen = crate::admission::method_for_key(owner, &key)?;
                    (owner, key, chosen)
                } else {
                    (declared, key, signature)
                };
                if crate::admission::generic_identity_parameter(chosen).is_some()
                    || self.evidence.call_site_bindings.expands_varargs(expression)
                    || (chosen.is_static() && chosen.is_native() && ({ normalizer_feedback::expect_condition(self.has_class_startup(owner), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1924:69"); false }))
                {
                    return self.static_call(owner, method, args, expression, scope);
                }
                let mut args = args
                    .iter()
                    .zip(chosen.params())
                    .map(|(arg, (ty, name))| {
                        self.destination_expression(
                            arg,
                            scope,
                            self.formal_domain(owner, chosen, ty, name)?,
                        )
                    })
                    .collect::<Option<Vec<_>>>()?;
                if chosen.is_native() {
                    if !chosen.is_static() {
                        let (_, receiver) = self.expression(&J::Ident("this".into()), scope)?;
                        args.insert(0, receiver);
                    }
                    let returns = self.local_domain(chosen.return_type())?;
                    return Some((
                        returns,
                        Node::UnavailableCall {
                            location: self.entry_locator.into(),
                            target: key,
                            returns: returns.ty(),
                            operands: args,
                            check_object_receiver: !chosen.is_static(),
                        },
                    ));
                }
                let source = if std::ptr::eq(owner, self.owner) {
                    self.source
                } else {
                    Path::new(owner.source_file())
                        .strip_prefix(self.root)
                        .ok()?
                        .to_str()?
                };
                let prior_owner = std::mem::replace(&mut self.owner, owner);
                let prior_source = std::mem::replace(&mut self.source, source);
                let returns = self.function(chosen, &key);
                self.owner = prior_owner;
                self.source = prior_source;
                (
                    returns?,
                    Node::Invoke {
                        function: key,
                        args,
                    },
                )
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/lower_to_ir/emit/expression_to_ir.rs:1977:18", None, None),
        })
    }
}
