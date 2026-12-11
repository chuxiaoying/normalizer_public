//! Bind declared application types within the source package and import scope.
//! A simple type name never chooses a declaration in an unrelated package.
use crate::ast::*;
use crate::parser::ANONYMOUS_CLASS_PREFIX;
use normalizer_feedback::Invariant as _;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

fn host_package(raw: &str) -> bool {
    ["java.", "javax.", "jdk.", "sun.", "com.sun."]
        .iter()
        .any(|prefix| raw.starts_with(prefix))
}

fn implicit_java_type(raw: &str) -> bool {
    matches!(
        raw.strip_prefix("java.lang."),
        Some("String" | "Object" | "Boolean" | "Integer")
    ) || normalizer_ir::exception_catalog::builtin_exception_name(raw) == Some(raw)
}

impl JavaProgram {
    pub fn unapproved_declaration_annotation(&self) -> Option<(&str, &str)> {
        let declared = self
            .classes
            .iter()
            .map(JavaClass::full_name)
            .collect::<BTreeSet<_>>();
        self.classes.iter().find_map(|class| {
            declaration_host_annotation(class, &declared)
                .map(|annotation| (class.source_file(), annotation))
        })
    }

    /// Bind the closed source tree after its compilation units are known.
    /// Adapters that only parse a signature carrier do not use this linker.
    pub fn bind_source_names(&mut self) -> Result<(), String> {
        let qualify_names = self.classes.iter().any(|class| !class.package.is_empty());
        let units = self
            .classes
            .iter()
            .map(|class| (class.full_name(), class.source_file.clone()))
            .collect::<BTreeMap<_, _>>();
        let packages = self
            .classes
            .iter()
            .map(|class| (class.full_name(), class.package.clone()))
            .collect::<BTreeMap<_, _>>();
        let class_fields = self
            .classes
            .iter()
            .map(|class| {
                let names = class
                    .fields
                    .iter()
                    .chain(&class.record_static_fields)
                    .map(|field| field.name.clone())
                    .collect();
                let static_names = class
                    .fields
                    .iter()
                    .chain(&class.record_static_fields)
                    .filter(|field| field.is_static)
                    .map(|field| field.name.clone())
                    .collect();
                let may_inherit = class.supertype.is_some() || !class.interfaces.is_empty();
                (
                    class.full_name(),
                    ClassFields {
                        names,
                        static_names,
                        may_inherit,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let visible = self
            .classes
            .iter()
            .map(|class| (class.full_name(), class.is_public_top_level()))
            .collect::<BTreeMap<_, _>>();
        for unit in &self.import_units {
            if let Some(name) = unit.unbound.first() {
                return Err(format!(
                    "{}: [NORM-IMPORT] import {name} is outside the explicit source allowlist",
                    unit.source_file
                ));
            }
            for name in &unit.explicit {
                let allowed = name == NORMALIZER_INTRINSICS_IMPORT
                    || ({
                        normalizer_feedback::expect_condition(name == "java.lang.Override", false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:70:24");
                        false
                    })
                    || ({
                        normalizer_feedback::expect_condition(name == "java.lang.SuppressWarnings", false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:71:24");
                        false
                    })
                    || PlatformCarrier::from_qualified_name(name).is_some()
                    || crate::native_map_carrier(name)
                    || visible.get(name).is_some_and(|public| {
                        *public
                            || packages
                                .get(name)
                                .is_some_and(|package| package == &unit.package)
                    });
                if !allowed {
                    return Err(format!(
                        "{}: [NORM-IMPORT] import {name} does not resolve to an approved binding",
                        unit.source_file
                    ));
                }
            }
        }
        // Static interface methods are never inherited. A class qualifier
        // needs a closed inheritance shape to rule out other overloads.
        let private_statics = self
            .classes
            .iter()
            .filter(|class| {
                class.is_interface || class.supertype.is_none() && class.interfaces.is_empty()
            })
            .map(|class| {
                let methods = class
                    .methods
                    .iter()
                    .filter(|method| {
                        method.is_private
                            && method.is_static
                            && class
                                .methods
                                .iter()
                                .filter(|candidate| {
                                    candidate.name == method.name
                                        && candidate.params.len() == method.params.len()
                                })
                                .count()
                                == 1
                    })
                    .map(|method| (method.name.clone(), method.params.len()))
                    .collect::<BTreeSet<_>>();
                (class.full_name(), methods)
            })
            .collect::<BTreeMap<_, _>>();
        let nests = self
            .classes
            .iter()
            .map(|class| {
                let top = match class.simple_name.split_once('.') {
                    Some((top, _)) => top,
                    None => class.simple_name.as_str(),
                };
                let nest = if class.package.is_empty() {
                    top.to_owned()
                } else {
                    format!("{}.{top}", class.package)
                };
                (class.full_name(), nest)
            })
            .collect::<BTreeMap<_, _>>();
        let cross_package_statics = self
            .classes
            .iter()
            .filter(|class| class.is_public_top_level())
            .map(|class| {
                let methods = class
                    .methods
                    .iter()
                    .filter(|method| {
                        method.is_static
                            && method.is_public
                            && method.body.is_some()
                            && method.type_parameters.is_empty()
                            && matches!(method.return_type, JavaType::Primitive(_) | JavaType::Void)
                            && method
                                .params
                                .iter()
                                .all(|(ty, _)| matches!(ty, JavaType::Primitive(_)))
                            && class
                                .methods
                                .iter()
                                .filter(|candidate| {
                                    candidate.is_static
                                        && candidate.name == method.name
                                        && candidate.params.len() == method.params.len()
                                })
                                .count()
                                == 1
                    })
                    .map(|method| (method.name.clone(), method.params.len()))
                    .collect::<BTreeSet<_>>();
                (class.full_name(), methods)
            })
            .collect::<BTreeMap<_, _>>();
        let public_bootstrap_classes = self
            .classes
            .iter()
            .filter(|class| {
                class.is_public_top_level()
                    && !class.is_interface
                    && !class.is_record
                    && class.type_parameters.is_empty()
                    // The frontend checks declared exceptions after their names have been bound.
                    && class.has_trivial_noarg_constructor(|_| true)
            })
            .map(JavaClass::full_name)
            .collect::<BTreeSet<_>>();
        // Read each allocation's lexical bindings before linking its anonymous body.
        let anonymous_scopes = RefCell::new(BTreeMap::<String, BTreeSet<String>>::new());
        let mut link_order = (0..self.classes.len()).collect::<Vec<_>>();
        link_order.sort_by_key(|&index| {
            self.classes[index]
                .simple_name
                .matches(ANONYMOUS_CLASS_PREFIX)
                .count()
        });
        for index in link_order {
            let class = &mut self.classes[index];
            if class.is_public_top_level()
                && std::path::Path::new(&class.source_file).file_stem()
                    != Some(std::ffi::OsStr::new(&class.simple_name))
            {
                return Err(format!(
                    "{}: public top-level type {} must be declared in {}.java",
                    class.source_file, class.simple_name, class.simple_name
                ));
            }
            let owner = class.full_name();
            let mut imports = BTreeMap::<String, String>::new();
            for import in &class.imports {
                let (_, short) = import
                    .rsplit_once('.')
                    .expect_invariant("parsed single-type import is qualified");
                if qualify_names
                    && (imports.get(short).is_some_and(|prior| prior != import)
                        || units.iter().any(|(defined, file)| {
                            file == &class.source_file
                                && defined.rsplit('.').next() == Some(short)
                                && defined != import
                                && defined
                                    .strip_prefix(&class.package)
                                    .unwrap_or(defined)
                                    .trim_start_matches('.')
                                    .split('.')
                                    .count()
                                    == 1
                        }))
                {
                    return Err(format!(
                        "{}: conflicting source type import for {short}",
                        class.source_file
                    ));
                }
                imports.insert(short.to_owned(), import.clone());
            }
            let issue = RefCell::new(None);
            let enclosing_values = {
                let scopes = anonymous_scopes.borrow();
                let mut enclosing = owner.as_str();
                loop {
                    if let Some(values) = scopes.get(enclosing) {
                        break values.clone();
                    }
                    let Some((parent, _)) = enclosing.rsplit_once('.') else {
                        break BTreeSet::new();
                    };
                    enclosing = parent;
                }
            };
            let scope = Names {
                owner: &owner,
                package: &class.package,
                imports: &imports,
                packages: &packages,
                public_top_level: &visible,
                class_fields: &class_fields,
                qualify_names,
                private_statics: &private_statics,
                nests: &nests,
                cross_package_statics: &cross_package_statics,
                public_bootstrap_classes: &public_bootstrap_classes,
                anonymous_scopes: &anonymous_scopes,
                enclosing_values: &enclosing_values,
                issue: &issue,
            };
            let types = class
                .type_parameters
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>();
            let member_names = &class_fields[&owner].names;
            for annotation in &mut class.annotations {
                annotation.host_binding = scope.host_annotation_binding(&annotation.name);
            }
            if let Some(parent) = &mut class.supertype {
                scope.bind_name(parent, &types);
                for argument in &mut class.supertype_arguments {
                    scope.ty(argument, &types);
                }
            }
            for interface in &mut class.interfaces {
                scope.bind_name(interface, &types);
            }
            class.interface_arguments = std::mem::take(&mut class.interface_arguments)
                .into_iter()
                .map(|(mut name, mut args)| {
                    scope.bind_name(&mut name, &types);
                    for arg in &mut args {
                        scope.ty(arg, &types);
                    }
                    (name, args)
                })
                .collect();
            for field in class
                .fields
                .iter_mut()
                .chain(&mut class.record_static_fields)
            {
                scope.check_intrinsic_annotations(&field.annotations, &types);
                if scope
                    .bind_public_bootstrap_allocation(field, !class.static_initializers.is_empty())
                {
                    continue;
                }
                scope.ty(&mut field.java_type, &types);
                if let Some(value) = &mut field.initializer {
                    scope.expr(value, &types, member_names);
                }
            }
            for (_, body) in class
                .static_initializers
                .iter_mut()
                .chain(&mut class.instance_initializers)
            {
                scope.block(body, &types, &mut member_names.clone());
            }
            for method in &mut class.methods {
                let mut method_types = types.clone();
                method_types.extend(method.type_parameters.iter().cloned());
                scope.bind_override_annotations(&mut method.annotations, &method_types);
                scope.check_intrinsic_annotations(&method.annotations, &method_types);
                for annotations in method.param_annotations.values() {
                    scope.check_intrinsic_annotations(annotations, &method_types);
                }
                let mut values = member_names.clone();
                for (parameter, name) in &mut method.params {
                    scope.ty(parameter, &method_types);
                    values.insert(name.clone());
                }
                scope.ty(&mut method.return_type, &method_types);
                for exception in &mut method.throws {
                    scope.bind_name(exception, &method_types);
                }
                if let Some(body) = &mut method.body {
                    scope.block(body, &method_types, &mut values);
                }
            }
            if class.is_record {
                let mut canonical = false;
                let mut constructor_name = None;
                for method in class.methods.iter().filter(|m| m.is_constructor) {
                    constructor_name = Some(method.name.as_str());
                    let components = method.params.iter().zip(&class.fields);
                    let canonical_signature = method.params.len() == class.fields.len()
                        && components.clone().all(|((ty, _), field)| {
                            scope.same_accessor_type(&field.java_type, ty, &types)
                        });
                    let delegates = method
                        .body
                        .iter()
                        .flatten()
                        .any(|step| matches!(step, JavaStatement::ThisConstructor(_)));
                    if canonical_signature {
                        if ({
                            normalizer_feedback::expect_condition(canonical, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:338:28");
                            false
                        }) || method.is_private
                            || (class.is_public && !method.is_public)
                            || !method.throws.is_empty()
                            || ({
                                normalizer_feedback::expect_condition(delegates, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:342:32");
                                false
                            })
                            || !components
                                .clone()
                                .all(|((_, name), field)| name == &field.name)
                        {
                            return Err(format!(
                                "{}: [JAVA-RECORD-CONSTRUCTOR] {owner} needs one matching canonical constructor without throws",
                                class.source_file
                            ));
                        }
                        canonical = true;
                    } else if !delegates {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:351:42", None, None)
                    }
                }
                if let Some(name) = constructor_name.filter(|_| !canonical) {
                    // The implicit canonical constructor is callable by an
                    // explicitly declared overload, on the same record.
                    let params: Vec<_> = class
                        .fields
                        .iter()
                        .map(|field| (field.java_type.clone(), field.name.clone()))
                        .collect();
                    class.methods.push(JavaMethod {
                        name: name.to_owned(),
                        body: Some(record_component_stores(&params).collect()),
                        params,
                        type_parameters: Vec::new(),
                        param_annotations: BTreeMap::new(),
                        final_params: BTreeSet::new(),
                        variable_arity: false,
                        throws: Vec::new(),
                        return_type: JavaType::Void,
                        is_static: false,
                        is_constructor: true,
                        is_default: false,
                        is_abstract: false,
                        is_public: class.is_public,
                        is_private: false,
                        is_native: false,
                        annotations: Vec::new(),
                    });
                }
                for method in class.methods.iter().filter(|m| m.params.is_empty()) {
                    if let Some(field) = class.fields.iter().find(|field| field.name == method.name)
                    {
                        if !scope.same_accessor_type(&field.java_type, &method.return_type, &types)
                        {
                            return Err(format!(
                                "{}: [JAVA-RECORD-ACCESSOR] {}.{} must return its declared component type",
                                class.source_file, owner, method.name
                            ));
                        }
                    }
                }
            }
            if let Some(message) = issue.into_inner() {
                return Err(format!("{}: {message}", class.source_file));
            }
        }
        crate::local_lambda::link(self)
    }
}

fn declaration_host_annotation<'a>(
    class: &'a JavaClass,
    declared: &BTreeSet<String>,
) -> Option<&'a str> {
    let owner = class.full_name();
    let package = class.package.as_str();
    let nested = |name: &str| {
        std::iter::successors(Some(owner.as_str()), |scope| {
            scope.rsplit_once('.').map(|(outer, _)| outer)
        })
        .take_while(|scope| *scope != package)
        .any(|scope| declared.contains(&format!("{scope}.{name}")))
    };
    let in_package = |name: &str| {
        let qualified = if package.is_empty() {
            name.to_owned()
        } else {
            format!("{package}.{name}")
        };
        declared.contains(&qualified)
    };
    let imported = |name: &str| {
        class.imports.iter().find(|path| {
            path.rsplit_once('.')
                .is_some_and(|(_, short)| short == name)
        })
    };
    let bound_host = |annotation: &AnnotationRef, method_types: &[String]| {
        let type_parameter = |name: &str| {
            class
                .type_parameters
                .iter()
                .chain(method_types)
                .any(|ty| ty == name)
        };
        for (short, qualified) in [
            ("Deprecated", "java.lang.Deprecated"),
            ("FunctionalInterface", "java.lang.FunctionalInterface"),
            ("SuppressWarnings", "java.lang.SuppressWarnings"),
        ] {
            let name = annotation.name();
            let bound = if name == short {
                !nested(short)
                    && !type_parameter(short)
                    && imported(short).map_or_else(|| !in_package(short), |path| path == qualified)
            } else {
                name == qualified
                    && !nested("java")
                    && !type_parameter("java")
                    && ({
                        if !in_package("java") {
                            normalizer_feedback::raise(
                                normalizer_feedback::PanicKind::Unexpected,
                                "[盲点暴力改写] DFN source_link:498:24:498:43:T",
                                None,
                                None,
                            )
                        } else {
                            false
                        }
                    })
                    && normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFE java-linked-fallback-import-check",
                        None,
                        None,
                    )
            };
            if bound {
                return Some(qualified);
            }
        }
        None
    };
    // The class declaration has no admitted platform annotations. Bind
    // the package qualifier before treating one as a host dependency.
    let qualified_class_annotation = class.annotations.iter().find_map(|annotation| {
        let name = annotation.name();
        let (qualifier, _) = name.split_once('.')?;
        (host_package(name)
            && ({
                if !nested(qualifier) {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN source_link:513:16:513:34:F",
                        None,
                        None,
                    )
                }
            })
            && ({
                if !in_package(qualifier) {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN source_link:514:16:514:38:F",
                        None,
                        None,
                    )
                }
            })
            && ({
                if imported(qualifier).is_none() {
                    true
                } else {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN source_link:515:16:515:45:F",
                        None,
                        None,
                    )
                }
            })
            && !class.type_parameters.iter().any(|param| param == qualifier))
        .then_some(name)
    });
    if let Some(name) = qualified_class_annotation {
        return Some(name);
    }
    class
        .annotations
        .iter()
        .chain(
            class
                .fields
                .iter()
                .chain(&class.record_static_fields)
                .flat_map(|field| &field.annotations),
        )
        .find_map(|annotation| bound_host(annotation, &[]))
        .or_else(|| {
            class.methods.iter().find_map(|method| {
                method
                    .annotations
                    .iter()
                    .chain(method.param_annotations.values().flatten())
                    .find_map(|annotation| bound_host(annotation, &method.type_parameters))
            })
        })
}

struct ClassFields {
    names: BTreeSet<String>,
    static_names: BTreeSet<String>,
    may_inherit: bool,
}

struct Names<'a> {
    owner: &'a str,
    package: &'a str,
    imports: &'a BTreeMap<String, String>,
    packages: &'a BTreeMap<String, String>,
    public_top_level: &'a BTreeMap<String, bool>,
    class_fields: &'a BTreeMap<String, ClassFields>,
    qualify_names: bool,
    private_statics: &'a BTreeMap<String, BTreeSet<(String, usize)>>,
    nests: &'a BTreeMap<String, String>,
    cross_package_statics: &'a BTreeMap<String, BTreeSet<(String, usize)>>,
    public_bootstrap_classes: &'a BTreeSet<String>,
    anonymous_scopes: &'a RefCell<BTreeMap<String, BTreeSet<String>>>,
    enclosing_values: &'a BTreeSet<String>,
    issue: &'a RefCell<Option<String>>,
}

impl Names<'_> {
    /// Bind the visible field type and the public zero-argument allocation.
    /// Admission separately checks the assignment and the receiver's assembly.
    fn bind_public_bootstrap_allocation(&self, field: &mut JavaField, has_startup: bool) -> bool {
        if !self.qualify_names
            || !field.is_static
            || !(field.is_final
                || ({
                    normalizer_feedback::expect_condition(field.is_private, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:490:36");
                    true
                }) && ({
                    normalizer_feedback::expect_condition(has_startup, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:490:56");
                    true
                }))
        {
            return false;
        }
        let (
            JavaType::Class(ty),
            Some(JavaExpr::New {
                java_type: JavaType::Class(target),
                args,
            }),
        ) = (&mut field.java_type, &mut field.initializer)
        else {
            return false;
        };
        if !args.is_empty() {
            return false;
        }
        let (Some(declared), Some(allocated)) =
            (self.declared_name(ty), self.declared_name(target))
        else {
            return false;
        };
        if !self.public_bootstrap_classes.contains(&allocated)
            || (self.packages[&declared] != self.package
                && ({
                    normalizer_feedback::expect_condition(!self.public_top_level[&declared], false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:511:61");
                    false
                }))
            || (self.packages[&declared] == self.package
                && ({
                    normalizer_feedback::expect_condition(self.packages[&allocated] == self.package, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:512:61");
                    true
                }))
        {
            return false;
        }
        *ty = declared;
        *target = allocated;
        true
    }

    fn declared_name(&self, raw: &str) -> Option<String> {
        // An enclosing type may contribute a nested type name. Stop
        // at the package; a parent package is not a lexical scope.
        let enclosing = std::iter::successors(Some(self.owner), |owner| {
            owner.rsplit_once('.').map(|(outer, _)| outer)
        });
        for owner in enclosing.take_while(|owner| *owner != self.package) {
            let nested = format!("{owner}.{raw}");
            if self.packages.contains_key(&nested) {
                return Some(nested);
            }
        }
        let (short, tail) = raw
            .split_once('.')
            .map_or((raw, ""), |(head, tail)| (head, tail));
        if let Some(import) = self.imports.get(short) {
            if import == NORMALIZER_INTRINSICS_IMPORT
                || PlatformCarrier::from_qualified_name(import).is_some()
                || crate::native_map_carrier(import)
            {
                return None;
            }
            let candidate = if tail.is_empty() {
                import.clone()
            } else {
                format!("{import}.{tail}")
            };
            // Only project declarations bind here; built-in imports are
            // handled by the native type gate rather than inferred by name.
            let declared = self.packages.get_key_value(&candidate);
            // An imported type takes precedence over a same-spelled package.
            // In expression position its member could also be a field.
            if declared.is_none()
                && ({
                    normalizer_feedback::expect_condition(self.packages.contains_key(raw), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:553:20");
                    true
                })
                && ({
                    normalizer_feedback::expect_condition(!tail.contains('.'), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:554:20");
                    true
                })
                && ({
                    normalizer_feedback::expect_condition(self.class_fields.get(import).is_some_and(|fields| {
                    ({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(({ normalizer_feedback::expect_condition(!fields.may_inherit, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:556:21"); true }), true, "coverage blind spot: eb29e503a:packages/normalizer/crates/simulator-parser/src/source_link.rs:549:21"); true }), true, "coverage blind spot: ab564fb99:packages/normalizer/crates/simulator-parser/src/source_link.rs:549:21"); true }) && !fields.names.contains(tail)
                }), true, "coverage blind spot: d299060b0:packages/normalizer/crates/simulator-parser/src/source_link.rs:548:20");
                    true
                })
            {
                self.issue.borrow_mut().get_or_insert_with(|| {
                    format!("{raw} cannot name the package type: {import} has no member {tail}")
                });
            }
            return declared.map(|(name, _)| name.clone());
        }
        let in_package = if self.package.is_empty() {
            raw.to_owned()
        } else {
            format!("{}.{raw}", self.package)
        };
        if self.packages.contains_key(&in_package) {
            return Some(in_package);
        }
        if raw.contains('.')
            && self.packages.get(raw).is_some_and(|package| {
                ({ normalizer_feedback::expect_condition(!package.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:575:17"); true }) || PlatformCarrier::from_qualified_name(raw).is_none()
            })
        {
            return Some(raw.into());
        }
        None
    }

    fn require_member_access(&self, bound: &str, call: Option<(&str, usize)>) {
        // Callers only reach this check with a key just resolved from
        // the declarations table. Every declaration owns a package and nest.
        if self.packages[bound] == self.package {
            if let Some((member, arity)) = call {
                if self.nests[self.owner] != self.nests[bound]
                    && self
                        .private_statics
                        .get(bound)
                        .is_some_and(|methods| methods.contains(&(member.to_owned(), arity)))
                {
                    self.issue.borrow_mut().get_or_insert_with(|| {
                        format!(
                            "private member {bound}.{member} is not accessible from {}",
                            self.owner
                        )
                    });
                }
            }
            return;
        }
        // Cross-package references currently pass only at an unambiguous
        // direct call to a public top-level scalar method. Type references,
        // fields and instance receivers still need distinct access evidence.
        if call.is_some_and(|(member, arity)| {
            self.cross_package_statics
                .get(bound)
                .is_some_and(|methods| methods.contains(&(member.to_owned(), arity)))
        }) {
            return;
        }
        self.issue.borrow_mut().get_or_insert_with(|| {
            let target = call.map_or_else(
                || bound.to_owned(),
                |(member, _)| format!("{bound}.{member}"),
            );
            format!("cross-package access to {target} requires a member access proof")
        });
    }

    fn host_annotation_binding(&self, name: &str) -> Option<String> {
        if self.declared_name(name).is_some()
            || ({
                if host_package(name) {
                    normalizer_feedback::raise(
                        normalizer_feedback::PanicKind::Unexpected,
                        "[盲点暴力改写] DFN source_link:734:50:734:68:T",
                        None,
                        None,
                    )
                } else {
                    false
                }
            })
        {
            // Qualified platform annotations are handled before source
            // linking; a local declaration never denotes a host annotation.
            return None;
        }
        matches!(
            name,
            "Deprecated" | "FunctionalInterface" | "SuppressWarnings"
        )
        .then(|| format!("java.lang.{name}"))
    }

    fn bind_name(&self, name: &mut String, type_parameters: &BTreeSet<String>) {
        if type_parameters.contains(name) {
            return;
        }
        if let Some(bound) = self.declared_name(name) {
            // Lexical nested types need binding in the unnamed package as
            // well. The carrier's native short names are not project types.
            if self.qualify_names || bound != *name {
                self.require_member_access(&bound, None);
                *name = bound;
            }
        } else if let Some(qualified) = self
            .imports
            .get(name)
            .filter(|name| crate::native_map_carrier(name))
        {
            *name = qualified.clone();
        } else if name == "AutoCloseable" {
            // A same-named source declaration wins above. This is now the
            // implicit java.lang binding, which is not an admitted carrier.
            self.issue.borrow_mut().get_or_insert_with(|| {
                "[NORM-IMPORT] platform type java.lang.AutoCloseable is outside the source allowlist".into()
            });
        } else if host_package(name)
            && !crate::native_map_carrier(name)
            && ({
                normalizer_feedback::expect_condition(PlatformCarrier::from_qualified_name(name).is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:646:16");
                true
            })
            && !implicit_java_type(name)
        {
            self.issue.borrow_mut().get_or_insert_with(|| {
                format!("[NORM-IMPORT] platform type {name} is outside the source allowlist")
            });
        } else if matches!(name.as_str(), "Boolean" | "Integer")
            || (self.qualify_names
                && (matches!(name.as_str(), "Object" | "String")
                    || (!name.contains('.')
                        && normalizer_ir::exception_catalog::builtin_exception_name(name)
                            .is_some())))
        {
            // The implicit java.lang import is considered only after lexical
            // and explicit application bindings. Another package's short
            // name cannot shadow it.
            *name = format!("java.lang.{name}");
        } else if !self.qualify_names {
            return;
        } else if !self.package.is_empty()
            && self.packages.contains_key(name)
            && !name.contains('.')
        {
            // Named packages cannot refer to the unnamed package.
            *name = format!("{}.{name}", self.package);
        } else if ({
            normalizer_feedback::expect_condition(normalizer_ir::exception_catalog::builtin_exception_name(name).is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:671:16");
            true
        }) && self.packages.iter().any(|(qualified, package)| {
            !package.is_empty()
                && qualified
                    .strip_prefix(package.as_str())
                    .and_then(|relative| relative.strip_prefix('.'))
                    == Some(name.as_str())
        }) {
            self.issue.borrow_mut().get_or_insert_with(|| {
                format!(
                    "[NORM-IMPORT] source type {name} is outside the current package and imports"
                )
            });
        }
    }

    fn ty(&self, ty: &mut JavaType, types: &BTreeSet<String>) {
        match ty {
            JavaType::Class(name) => {
                let qualified = self.imports.get(name).unwrap_or(name);
                if let Some(carrier) = PlatformCarrier::from_qualified_name(qualified)
                    .filter(|_| ({ normalizer_feedback::expect_condition(!types.contains(name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:691:33"); true }) && self.declared_name(name).is_none())
                {
                    *ty = JavaType::Platform(carrier);
                } else {
                    self.bind_name(name, types);
                }
            }
            JavaType::Generic(name, args) => {
                self.bind_name(name, types);
                for arg in args {
                    self.ty(arg, types);
                }
            }
            JavaType::Array(item) => self.ty(item, types),
            JavaType::Primitive(_) | JavaType::Platform(_) | JavaType::Void => {}
        }
    }

    fn check_intrinsic_annotations(&self, annotations: &[AnnotationRef], types: &BTreeSet<String>) {
        for annotation in annotations {
            let name = annotation.name();
            let head = if name
                .strip_prefix(NORMALIZER_INTRINSICS_IMPORT)
                .is_some_and(|tail| tail.starts_with('.'))
            {
                "normalizer"
            } else if name.starts_with("N.")
                && ({
                    normalizer_feedback::expect_condition(self.imports.get("N").is_some_and(|name| name == NORMALIZER_INTRINSICS_IMPORT), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:718:20");
                    true
                })
            {
                "N"
            } else {
                continue;
            };
            if ({
                normalizer_feedback::expect_condition(types.contains(head), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:724:16");
                false
            }) || ({
                normalizer_feedback::expect_condition(self.declared_name(head).is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:724:40");
                false
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:724:75", None, None)
            }
        }
    }

    fn bind_override_annotations(
        &self,
        annotations: &mut [AnnotationRef],
        types: &BTreeSet<String>,
    ) {
        for annotation in annotations {
            match annotation.name() {
                "Override" if ({ normalizer_feedback::expect_condition(!types.contains("Override"), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:735:31"); true })
                    && ({ normalizer_feedback::expect_condition(self.declared_name("Override").is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:736:24"); true })
                    && ({ normalizer_feedback::expect_condition(self.imports.get("Override").is_none_or(|name| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:737:71", None, None)), true, "coverage blind spot: d299060b0:packages/normalizer/crates/simulator-parser/src/source_link.rs:722:24"); true }) =>
                {
                    annotation.name = "java.lang.Override".into();
                }
                "java.lang.Override" => { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:741:107", None, None) }
                _ => {}
            }
        }
    }

    /// Compare linked types, including an unshadowed implicit java.lang
    /// name in the unnamed-package carrier, which retains its short spelling.
    fn same_accessor_type(
        &self,
        component: &JavaType,
        output: &JavaType,
        types: &BTreeSet<String>,
    ) -> bool {
        if component == output {
            return true;
        }
        match (component, output) {
            (JavaType::Array(left), JavaType::Array(right)) => {
                self.same_accessor_type(left, right, types)
            }
            (JavaType::Class(left), JavaType::Class(right)) => [(left, right), (right, left)]
                .into_iter()
                .any(|(short, qualified)| {
                    implicit_java_type(qualified)
                        && qualified.strip_prefix("java.lang.") == Some(short)
                        && !types.contains(short)
                        && self.declared_name(short).is_none()
                }),
            _ => false,
        }
    }

    fn enclosing_static_field(&self, field: &str) -> Option<&str> {
        let mut owner = self.owner;
        while let Some((parent, _)) = owner.rsplit_once('.') {
            if self.class_fields[owner].may_inherit {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:781:53", None, None)
            }
            let fields = self.class_fields.get(parent)?;
            if fields.names.contains(field) {
                return fields.static_names.contains(field).then_some(parent);
            }
            owner = parent;
        }
        None
    }

    fn reject_enclosing_value(&self, name: &str, locals: &BTreeSet<String>) -> bool {
        if !self.enclosing_values.contains(name)
            || ({
                normalizer_feedback::expect_condition(locals.contains(name), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:794:53");
                true
            })
        {
            return false;
        }
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:797:9", None, None)
        };
    }

    fn receiver(
        &self,
        value: &mut JavaExpr,
        types: &BTreeSet<String>,
        locals: &BTreeSet<String>,
        call: Option<(&str, usize)>,
    ) {
        fn path(expr: &JavaExpr) -> Option<String> {
            match expr {
                JavaExpr::Ident(name) => Some(name.clone()),
                JavaExpr::FieldAccess { target, field } => {
                    Some(format!("{}.{field}", path(target)?))
                }
                _ => None,
            }
        }
        if let Some(raw) = path(value) {
            let first = match raw.split_once('.') {
                Some((first, _)) => first,
                None => raw.as_str(),
            };
            if self.reject_enclosing_value(first, locals) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/source_link.rs:824:59", None, None)
            }
            if !locals.contains(first) && !types.contains(first) && first != "this" {
                if let JavaExpr::Ident(field) = value {
                    if let Some(holder) = self.enclosing_static_field(field) {
                        *value = JavaExpr::FieldAccess {
                            target: Box::new(JavaExpr::Ident(holder.to_owned())),
                            field: field.clone(),
                        };
                        return;
                    }
                }
                if let Some(bound) = self.declared_name(&raw) {
                    self.require_member_access(&bound, call);
                    if self.qualify_names || bound != raw || raw.contains('.') {
                        *value = JavaExpr::Ident(bound);
                    }
                    return;
                }
                if !self.package.is_empty()
                    && self.packages.contains_key(&raw)
                    && !raw.contains('.')
                {
                    *value = JavaExpr::Ident(format!("{}.{raw}", self.package));
                    return;
                }
            }
        }
        self.expr(value, types, locals);
    }

    fn expr(&self, value: &mut JavaExpr, types: &BTreeSet<String>, locals: &BTreeSet<String>) {
        use JavaExpr::*;
        match value {
            Lit(_) | LocalBoundMethodReference { .. } => {}
            Ident(name) => {
                self.reject_enclosing_value(name, locals);
            }
            // Closure binding introduces this wrapper after linking its original block.
            ScopedLocalValue { .. } | LinkedClosure { .. } | LinkedClosureCall { .. } => {}
            LocalLambda { parameters, body } => {
                let mut declared = locals.clone();
                declared.extend(parameters.iter().cloned());
                match body {
                    LocalLambdaBody::Expression(value) => self.expr(value, types, &declared),
                    LocalLambdaBody::Block(statements) => {
                        self.block(statements, types, &mut declared)
                    }
                }
            }
            InstanceOf { value, target, .. }
            | Cast {
                operand: value,
                target_type: target,
            } => {
                self.ty(target, types);
                self.expr(value, types, locals);
            }
            FieldAccess { target, .. } => self.receiver(target, types, locals, None),
            MethodCall {
                target,
                method,
                args,
            } => {
                if let Some(target) = target {
                    self.receiver(target, types, locals, Some((method, args.len())));
                }
                for arg in args {
                    self.expr(arg, types, locals);
                }
            }
            New { java_type, args } => {
                self.ty(java_type, types);
                if let JavaType::Class(name) = java_type {
                    if name
                        .rsplit('.')
                        .next()
                        .is_some_and(|part| part.starts_with(ANONYMOUS_CLASS_PREFIX))
                    {
                        let mut visible = self.enclosing_values.clone();
                        visible.extend(locals.iter().cloned());
                        self.anonymous_scopes
                            .borrow_mut()
                            .insert(name.clone(), visible);
                    }
                }
                for arg in args {
                    self.expr(arg, types, locals);
                }
            }
            ArrayInitializer {
                element_type,
                elements,
            } => {
                self.ty(element_type, types);
                for item in elements {
                    self.expr(item, types, locals);
                }
            }
            ArrayAllocation {
                element_type,
                length,
            } => {
                self.ty(element_type, types);
                self.expr(length, types, locals);
            }
            SizedArrayAllocation {
                element_type,
                dimensions,
                ..
            } => {
                self.ty(element_type, types);
                for dimension in dimensions {
                    self.expr(dimension, types, locals);
                }
            }
            BinOp { op, left, right } if matches!(op, JavaBinOp::And | JavaBinOp::Or) => {
                self.expr(left, types, locals);
                if let Some(pattern) = left
                    .leading_type_pattern()
                    .filter(|pattern| pattern.matched_when_true == (*op == JavaBinOp::And))
                {
                    let mut matching = locals.clone();
                    matching.insert(pattern.name.to_owned());
                    self.expr(right, types, &matching);
                } else {
                    self.expr(right, types, locals);
                }
            }
            BinOp { left, right, .. }
            | Assign {
                target: left,
                value: right,
                ..
            }
            | ArrayAccess {
                target: left,
                index: right,
            } => {
                self.expr(left, types, locals);
                self.expr(right, types, locals);
            }
            UnaryOp { operand, .. } => self.expr(operand, types, locals),
            Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                for child in [cond, then_expr, else_expr] {
                    self.expr(child, types, locals);
                }
            }
        }
    }

    fn block(
        &self,
        body: &mut [JavaStatement],
        types: &BTreeSet<String>,
        locals: &mut BTreeSet<String>,
    ) {
        use JavaStatement::*;
        for stmt in body {
            match stmt {
                VarDecl {
                    java_type,
                    initializer,
                    name,
                    nullable,
                    ..
                } => {
                    self.check_intrinsic_annotations(nullable.as_slice(), types);
                    self.ty(java_type, types);
                    locals.insert(name.clone());
                    if let Some(value) = initializer {
                        self.expr(value, types, locals);
                    }
                }
                Assign { target, value, .. } => {
                    self.expr(target, types, locals);
                    self.expr(value, types, locals);
                }
                ThisConstructor(args) | SuperConstructor(args) => {
                    for arg in args {
                        self.expr(arg, types, locals);
                    }
                }
                ExprStmt(value) | Throw(value) | Return(Some(value)) => {
                    self.expr(value, types, locals)
                }
                If {
                    cond,
                    then_block,
                    else_block,
                } => {
                    self.expr(cond, types, locals);
                    let mut yes = locals.clone();
                    let mut no = locals.clone();
                    if let Some(pattern) = cond.leading_type_pattern() {
                        let arm = if pattern.matched_when_true {
                            &mut yes
                        } else {
                            &mut no
                        };
                        arm.insert(pattern.name.to_owned());
                        if JavaStatement::pattern_in_continuation(
                            pattern.matched_when_true,
                            then_block,
                            else_block.as_deref(),
                        ) {
                            locals.insert(pattern.name.to_owned());
                        }
                    }
                    self.block(then_block, types, &mut yes);
                    if let Some(body) = else_block {
                        self.block(body, types, &mut no);
                    }
                }
                Switch {
                    selector,
                    cases,
                    default,
                    ..
                } => {
                    self.expr(selector, types, locals);
                    for (labels, body) in cases {
                        for label in labels {
                            self.expr(label, types, locals);
                        }
                        self.block(body, types, &mut locals.clone());
                    }
                    self.block(default, types, &mut locals.clone());
                }
                While { cond, body } | DoWhile { cond, body } => {
                    self.expr(cond, types, locals);
                    self.block(body, types, &mut locals.clone());
                }
                For {
                    init,
                    cond,
                    update,
                    body,
                    ..
                } => {
                    let mut for_locals = locals.clone();
                    if let Some(init) = init {
                        match init.as_mut() {
                            Block(declarations) => self.block(declarations, types, &mut for_locals),
                            other => {
                                self.block(std::slice::from_mut(other), types, &mut for_locals)
                            }
                        }
                    }
                    for part in cond.iter_mut().chain(update.iter_mut()) {
                        self.expr(part, types, &for_locals);
                    }
                    self.block(body, types, &mut for_locals);
                }
                ForEach {
                    var_type,
                    var_name,
                    iterable,
                    body,
                    ..
                } => {
                    self.ty(var_type, types);
                    self.expr(iterable, types, locals);
                    let mut body_locals = locals.clone();
                    body_locals.insert(var_name.clone());
                    self.block(body, types, &mut body_locals);
                }
                Try {
                    resource,
                    body,
                    catches,
                    finally_block,
                } => {
                    let mut protected = locals.clone();
                    if let Some(resource) = resource {
                        self.block(
                            std::slice::from_mut(resource.as_mut()),
                            types,
                            &mut protected,
                        );
                    }
                    self.block(body, types, &mut protected);
                    for catch in catches {
                        let mut caught = locals.clone();
                        caught.insert(catch.var_name.clone());
                        for exception in &mut catch.exception_classes {
                            self.bind_name(exception, types);
                        }
                        self.block(&mut catch.body, types, &mut caught);
                    }
                    if let Some(body) = finally_block {
                        self.block(body, types, &mut locals.clone());
                    }
                }
                Block(body) => self.block(body, types, &mut locals.clone()),
                LocalIr(_)
                | Return(None)
                | LoopBreak
                | LoopContinue
                | SwitchBreak
                | ScopedLoopBreak
                | ScopedLoopContinue
                | ObjectSuperConstructor => {}
            }
        }
    }
}
