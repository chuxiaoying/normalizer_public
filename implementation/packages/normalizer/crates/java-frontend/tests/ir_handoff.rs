//! Inspect the actual public Java lowering handoff, without linking or running the engine.
use normalizer_ir::carrier::{Action, CallPart, LoweredEntry, Node, PrimitiveArrayComponent};
use normalizer_ir::executable::RegionExit;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn lower(source: &str) -> LoweredEntry {
    lower_at(source, "src/Entry.java#Entry.run").expect("Java must deliver IR")
}

fn lower_at(source: &str, locator: &str) -> Result<LoweredEntry, String> {
    lower_files(&[("src/Entry.java", source)], locator)
}

fn lower_files(files: &[(&str, &str)], locator: &str) -> Result<LoweredEntry, String> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let project = Project(std::env::temp_dir().join(format!(
        "normalizer-java-handoff-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )));
    for (name, source) in files {
        let path = project.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    java_frontend::lower(&project.0, locator)
}

#[test]
fn private_static_startup_reference_cannot_be_reassigned_through_an_instance() {
    let files = [
        (
            "src/app/Beans.java",
            "package app;
            import steps.Service;
            import steps.Controller;
            public class Beans {
                private static Service service = new Service();
                static final Controller ROOT = new Controller();
                static { ROOT.setService(service); }
                void clearService() { this.service = null; }
            }",
        ),
        (
            "src/steps/Service.java",
            "package steps;
            public class Service { public int quote(int units) { return units * 2; } }",
        ),
        (
            "src/steps/Controller.java",
            "package steps;
            public class Controller {
                private Service service;
                public void setService(Service service) { this.service = service; }
                public int quote(int units) { return service.quote(units); }
            }",
        ),
    ];
    let Err(error) = lower_files(&files, "src/app/Beans.java#app.Beans.ROOT.quote") else {
        panic!("an instance-qualified store cannot rebind the certified static reference");
    };
    assert!(error.contains("NORM-ENTRY-ASSEMBLY"), "{error}");
    assert!(error.contains("cannot reassign a static field used by the certified startup assembly"));
}

#[test]
fn published_class_entry_binds_the_declared_member_and_the_allocated_override() {
    let files = [
        ("src/app/Beans.java", "package app;
            import services.Base;
            import services.Retail;
            public class Beans { public static final Base ROOT = new Retail(); }"),
        ("src/services/Base.java", "package services;
            public class Base { public int quote(int units) { return units; } }"),
        ("src/services/Retail.java", "package services;
            public class Retail extends Base {
                @Override public int quote(int units) { return units + 3; }
                public int internal(int units) { return units + 7; }
            }"),
    ];
    let locator = "src/app/Beans.java#app.Beans.ROOT.quote";
    let lowered = lower_files(&files, locator).expect("the source types prove a public upcast");
    assert_eq!(lowered.context.function, locator);
    assert_eq!(lowered.entry, "services.Retail.quote");
    let body = &lowered.functions[&lowered.entry];
    assert_eq!(body.origin.path, "src/services/Retail.java");
    assert!(matches!(&body.body, Node::Add { left, .. }
        if matches!(left.as_ref(), Node::Var { name } if name == "units")));

    let Err(error) = lower_files(&files, "src/app/Beans.java#app.Beans.ROOT.internal") else {
        panic!("a member available only on the allocation is not a published entry");
    };
    assert!(error.contains("no entry method matches"), "{error}");
}

#[test]
fn acquired_local_map_keeps_its_presence_test_in_the_handoff() {
    let lowered = lower(
        "class Captions {}
         class Entry {
             static int run() {
                 Captions captions;
                 /* @normalizer-ir captions = value.map_empty(text, text?) */
                 return captions == null ? 0 : 1;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected map initialization and return");
    };
    let [.., Action::LocalMapEmpty { binding }, Action::Return { value: Node::If { cond, .. } }] =
        steps.as_slice()
    else {
        panic!("expected the return to branch after the map initialization");
    };
    let Node::Not { value } = cond.as_ref() else {
        panic!("comparison to null must negate the presence check");
    };
    let Node::ReferencePresent { value } = value.as_ref() else {
        panic!("the condition must test the acquired map");
    };
    assert_eq!(binding, "captions");
    assert!(matches!(value.as_ref(), Node::Var { name } if name == binding));
}

#[test]
fn integral_array_components_survive_the_public_number_array_type() {
    let lowered = lower(
        "class Entry {
             static long run(int[] parcels, long[] deliveries) {
                 return (long) deliveries.length - parcels.length;
             }
         }",
    );
    let context = &lowered.context;
    assert_eq!(context.parameters["parcels"].ty, "number[]");
    assert_eq!(context.parameters["deliveries"].ty, "number[]");
    let components = &context.integral_array_components.parameters;
    assert_eq!(components["parcels"], PrimitiveArrayComponent::Int);
    assert_eq!(components["deliveries"], PrimitiveArrayComponent::Long);
    let Node::Sub { left, right } = &lowered.functions[&lowered.entry].body else {
        panic!("expected subtraction of the two source lengths");
    };
    for (node, expected) in [(left, "deliveries"), (right, "parcels")] {
        assert!(matches!(node.as_ref(), Node::ArrayLength { array }
            if matches!(array.as_ref(), Node::Var { name } if name == expected)));
    }

    let state = lower_at(
        "import normalizer.intrinsics.N;
         class Receiver {
             @N.EntryState short[] values;
             long get(long[] values) { return (long) this.values.length - values.length; }
         }
         class Entry { static final Receiver INSTANCE = new Receiver(); }",
        "src/Entry.java#Entry.INSTANCE.get",
    ).expect("mixed components may belong to different sources with the same name");
    assert_eq!(state.context.integral_array_components.parameters["values"], PrimitiveArrayComponent::Long);
    assert_eq!(state.context.integral_array_components.states["values"], PrimitiveArrayComponent::Short);
}

#[test]
fn replacing_an_array_state_keeps_the_old_acquisition_and_the_new_reference() {
    use normalizer_ir::executable::ValueType as Ty;

    let lowered = lower_at(
        "import normalizer.intrinsics.N;
         class Receiver {
             @N.EntryState int[] values;
             int run(int[] input) {
                 Receiver alias = this;
                 int[] old = alias.values;
                 alias.values = input;
                 return old.length - alias.values.length;
             }
         }
         class Entry { static final Receiver INSTANCE = new Receiver(); }",
        "src/Entry.java#Entry.INSTANCE.run",
    ).expect("an array state field preserves its declared reference type");
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the read, assignment, and return in source order");
    };
    let [
        Action::Let { name: alias, .. },
        Action::Let { name: old, value: Node::ObjectField { object, field, returns } },
        Action::StoreObjectField { object: target, field: written, value: Node::Var { name: source } },
        Action::Return { value: Node::Sub { left, right } },
    ] = steps.as_slice() else {
        panic!("the prior read and later assignment must remain separate");
    };
    assert_eq!(alias, "alias");
    assert_eq!(old, "old");
    assert_eq!(*returns, Ty::Seq(Box::new(Ty::Integer)));
    assert_eq!(field, "values");
    assert_eq!(written, field);
    assert_eq!(source, "input");
    assert!(matches!(object.as_ref(), Node::Var { name } if name == alias));
    assert!(matches!(target, Node::Var { name } if name == alias));
    assert!(matches!(left.as_ref(), Node::ArrayLength { array }
        if matches!(array.as_ref(), Node::Var { name } if name == old)));
    assert!(matches!(right.as_ref(), Node::ArrayLength { array }
        if matches!(array.as_ref(), Node::ObjectField { field, .. } if field == written)));
}

#[test]
fn a_static_receiver_replacement_in_a_helper_prevents_the_entry_handoff() {
    let diagnostic = lower_at(
        "class Receiver { int run() { return 7; } }
         class Entry { static Receiver INSTANCE = new Receiver(); }
         class Helper {
             static void replace(Entry owner) { owner.INSTANCE = new Receiver(); }
         }",
        "src/Entry.java#Entry.INSTANCE.run",
    ).err().expect("a source write to the selected receiver must invalidate its identity");
    assert!(diagnostic.contains("NORM-ENTRY-ASSEMBLY"));
    assert!(diagnostic.contains("the selected static receiver is assigned outside its assembly"));
}

#[test]
fn replacing_a_record_state_preserves_the_previous_reference() {
    let lowered = lower_at(
        "import normalizer.intrinsics.N;
         class Quota { int units; }
         class Receiver {
             @N.EntryState Quota quota;
             int run(Quota input) {
                 Quota old = this.quota;
                 this.quota = input;
                 return old.units - this.quota.units;
             }
         }
         class Entry { static final Receiver INSTANCE = new Receiver(); }",
        "src/Entry.java#Entry.INSTANCE.run",
    ).expect("a direct state root write must carry the acquired reference");
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected separate acquisition, write, and reads");
    };
    let [
        Action::Let { name: old, value: Node::ReadState { path } },
        Action::WriteState { target, value: Node::Var { name: input } },
        Action::Return { value: Node::Sub { left, right } },
    ] = steps.as_slice() else {
        panic!("expected the original reference followed by the root replacement");
    };
    assert_eq!(old, "old");
    assert_eq!(path, &["quota"]);
    assert_eq!(target, path);
    assert_eq!(input, "input");
    assert!(matches!(left.as_ref(), Node::ObjectField { object, field, .. }
        if field == "units" && matches!(object.as_ref(), Node::Var { name } if name == old)));
    assert!(matches!(right.as_ref(), Node::ObjectField { object, field, .. }
        if field == "units" && matches!(object.as_ref(), Node::ReadState { path } if path == target)));
}

#[test]
fn closed_startup_capacity_does_not_replace_the_entry_array_length() {
    let lowered = lower_at(
        "import normalizer.intrinsics.N;
         class Receiver {
             @N.EntryState int[] values;
             int read() { return values.length; }
         }
         class Base {}
         class Entry extends Base {
             static final Receiver INSTANCE = new Receiver();
             static {
                 int initial = 1;
                 int capacity = initial + 2;
                 INSTANCE.values = new int[capacity];
             }
         }",
        "src/Entry.java#Entry.INSTANCE.read",
    )
    .expect("closed startup bindings can construct the pre-existing receiver");
    let state = &lowered.context.environment["values"];
    assert_eq!(state.source, "src/Entry.java#Entry.INSTANCE.values");
    assert_eq!(state.ty.as_deref(), Some("number[]"));
    assert!(matches!(
        &lowered.functions[&lowered.entry].body,
        Node::ArrayLength { array }
            if matches!(array.as_ref(), Node::ReadState { path } if path == &["values"])
    ));
}

#[test]
fn assembled_dependency_handoff_contains_initialized_and_default_fields() {
    let lowered = lower_at(
        "class Config { int offset = 19; int base; }
         class Reader {
             final Config config;
             Reader(Config config) { this.config = config; }
             int read() { return config.offset; }
         }
         class Entry { static final Reader INSTANCE = new Reader(new Config()); }",
        "src/Entry.java#Entry.INSTANCE.read",
    )
    .expect("the assembled config retains its closed startup values");
    let Node::ObjectField { object, field, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the entry still reads the field of the acquired dependency");
    };
    assert_eq!(field, "offset");
    let Node::AssemblyReference { identity, nominal, fields } = object.as_ref() else {
        panic!("expected the existing config reference, with its initial field values");
    };
    assert_eq!(identity, "Entry.INSTANCE:argument:0");
    assert_eq!(nominal, "Config");
    assert!(matches!(&fields["offset"], Node::Const(value)
        if value.value.as_lit().and_then(|lit| lit.as_integer()) == Some(19.into())));
    assert!(matches!(&fields["base"], Node::Const(value)
        if value.value.as_lit().and_then(|lit| lit.as_integer()) == Some(0.into())));
}

#[test]
fn interface_typed_assembly_selects_the_concrete_source_body() {
    let source = "interface Step { int step(int input); }
        class AddTwo implements Step {
            public int step(int input) { return input + 2; }
            public int internal(int input) { return input * 10; }
        }
        class Entry { static final Step INSTANCE = new AddTwo(); }";
    let locator = "src/Entry.java#Entry.INSTANCE.step";
    let lowered = lower_at(source, locator).expect("the interface declares the selected method");
    assert_eq!(lowered.entry, "AddTwo.step");
    assert_eq!(lowered.context.function, locator);
    assert!(matches!(lowered.functions[&lowered.entry].body, Node::Add { .. }));

    let Err(error) = lower_at(source, "src/Entry.java#Entry.INSTANCE.internal") else {
        panic!("an interface receiver may only call methods of its declared type");
    };
    assert!(error.contains("no entry method matches"), "{error}");
}

#[test]
fn a_source_call_keeps_the_returned_array_allocation_and_its_read() {
    let lowered = lower(
        "class Entry {
            static int run(int value) { int[] items = items(value); return items[1]; }
            static int[] items(int seed) { return new int[] {3, seed}; }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected to acquire the helper result before reading it");
    };
    let [
        Action::Let { name, value: Node::Invoke { function, args } },
        Action::Return { value: Node::ArrayRead { array, .. } },
    ] = steps.as_slice() else {
        panic!("expected the call and the original array read");
    };
    assert_eq!(name, "items");
    assert_eq!(function, "Entry.items");
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "value"));
    assert!(matches!(array.as_ref(), Node::Var { name } if name == "items"));
    let helper = &lowered.functions[function];
    assert_eq!(helper.returns, "seq<number>");
    assert!(matches!(&helper.body,
        Node::Action { steps, .. }
            if matches!(steps.as_slice(), [Action::Return { value: Node::NewIntegerArray { .. } }])));
}

#[test]
fn a_long_array_keeps_allocation_read_and_int_narrowing_in_the_handoff() {
    use normalizer_ir::carrier::NarrowIntegerStorage::SignedInt;

    let lowered = lower(
        "class Entry {
            static int run(int length) {
                long[] items = new long[length];
                return (int) items[0];
            }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the allocation and return to remain executable");
    };
    let [
        Action::Let { name, value: Node::ZeroIntegerArray { length, .. } },
        Action::Return { value: Node::NarrowInteger { storage: SignedInt, value } },
    ] = steps.as_slice() else {
        panic!("expected allocation followed by int narrowing, found {steps:?}");
    };
    assert!(matches!(length.as_ref(), Node::Var { name } if name == "length"));
    assert!(matches!(value.as_ref(), Node::ArrayRead { array, .. }
        if matches!(array.as_ref(), Node::Var { name: array_name } if array_name == name)));
}

#[test]
fn int_narrowing_wraps_assignment_and_postfix_update_results() {
    use normalizer_ir::carrier::NarrowIntegerStorage::SignedInt;

    let lowered = lower(
        "class Entry {
            static int run() {
                long value = 0L;
                int assigned = (int) (value = 4294967297L);
                return (int) value++;
            }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected an executable local assignment and update");
    };
    let [
        Action::Let { .. },
        Action::Let { value: Node::NarrowInteger { storage: SignedInt, value: assigned }, .. },
        Action::Return { value: Node::NarrowInteger { storage: SignedInt, value: updated } },
    ] = steps.as_slice() else {
        panic!("expected narrowing of both operand results, found {steps:?}");
    };
    assert!(matches!(assigned.as_ref(), Node::AssignLocal { name, .. } if name == "value"));
    assert!(matches!(updated.as_ref(), Node::UpdateIntegerLocal {
        name, delta: 1, yields_new: false, ..
    } if name == "value"));
}

#[test]
fn nullable_object_parameter_keeps_its_open_reference_and_original_value() {
    let lowered = lower(
        "import normalizer.intrinsics.N;
         class Entry {
             static Object run(@N.Nullable Object value) { return value; }
         }",
    );
    assert_eq!(lowered.context.parameters["value"].ty, "unknown");
    assert_eq!(lowered.context.returns, "unknown");
    assert!(lowered.context.open_references.contains("value"));
    assert!(matches!(
        &lowered.functions[&lowered.entry].body,
        Node::Var { name } if name == "value"
    ));
}

#[test]
fn nullable_record_parameter_return_keeps_the_borrowed_reference() {
    let lowered = lower(
        "import normalizer.intrinsics.N;
         class Data { int field; }
         class Entry {
             static Data run(@N.Nullable Data value) { return value; }
         }",
    );
    assert_eq!(lowered.context.parameters["value"].ty, "Data?");
    assert_eq!(lowered.context.returns, "Data");
    assert!(matches!(
        &lowered.functions[&lowered.entry].body,
        Node::Var { name } if name == "value"
    ));
}

#[test]
fn official_import_and_same_named_nested_intrinsic_class_keep_their_bindings() {
    let lowered = lower(
        r#"import normalizer.intrinsics.N;
         class normalizer {
             static class intrinsics {
                 static class N { static String label() { return "source"; } }
             }
         }
         class Entry {
             static String run(@N.Nullable String value) {
                 return value == null ? normalizer.intrinsics.N.label() : N.trim(" text ");
             }
         }"#,
    );
    assert_eq!(lowered.context.parameters["value"].ty, "text?");
    let Node::If { then, otherwise, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the null guard and original arms");
    };
    assert!(matches!(then.as_ref(), Node::Invoke { function, args }
        if function == "normalizer.intrinsics.N.label" && args.is_empty()));
    assert!(matches!(otherwise.as_ref(), Node::TrimText { .. }));
}

#[test]
fn source_type_qualifiers_do_not_bind_official_annotations() {
    for entry in [
        "class Entry {
             @normalizer.intrinsics.N.Nullable String label;
             static int run() { return 0; }
         }",
        "class Entry {
             @normalizer.intrinsics.N.Nullable static String run() { return null; }
         }",
        "class Entry {
             static int run(@normalizer.intrinsics.N.Nullable String value) { return 0; }
         }",
        "class Entry {
             static int run() {
                 @normalizer.intrinsics.N.Nullable String value = null;
                 return 0;
             }
         }",
        "class Entry {
             static class N {}
             static int run(@N.Nullable String value) { return 0; }
         }",
    ] {
        let source = format!(
            "import normalizer.intrinsics.N;
             class normalizer {{ static class intrinsics {{ static class N {{}} }} }}
             {entry}"
        );
        let error = lower_at(&source, "src/Entry.java#Entry.run")
            .err()
            .expect("source qualifiers must not activate official annotations");
        assert!(
            error.contains("[NORM-INTRINSIC-SHADOW]") && error.contains("resolves to a source type"),
            "{error}"
        );
    }
}

#[test]
fn platform_imports_and_same_named_nested_classes_keep_their_bindings() {
    let lowered = lower(
        "import java.math.BigDecimal;
         import java.time.LocalDate;
         class java {
             static class math {
                 static class BigDecimal { static int fee() { return 4; } }
             }
             static class time {
                 static class LocalDate { static int limit() { return 8; } }
             }
         }
         class Entry {
             static int run(BigDecimal amount, LocalDate date) {
                 return java.math.BigDecimal.fee() + java.time.LocalDate.limit();
             }
         }",
    );
    assert_eq!(lowered.context.parameters["amount"].ty, "number");
    assert_eq!(lowered.context.parameters["date"].ty, "date");
    let Node::Add { left, right } = &lowered.functions[&lowered.entry].body else {
        panic!("expected both source method invocations");
    };
    assert!(matches!(left.as_ref(), Node::Invoke { function, args }
        if function == "java.math.BigDecimal.fee" && args.is_empty()));
    assert!(matches!(right.as_ref(), Node::Invoke { function, args }
        if function == "java.time.LocalDate.limit" && args.is_empty()));
}

#[test]
fn imported_platform_constructor_does_not_bind_a_same_named_project_constructor() {
    let error = lower_at(
        "import java.math.BigDecimal;
         class java {
             static class math {
                 static class BigDecimal { BigDecimal(String text) {} }
             }
         }
         class Entry {
             static int run(int value) { return score(new BigDecimal(\"1.5\")); }
             static int score(BigDecimal amount) { return 7; }
         }",
        "src/Entry.java#Entry.run",
    )
    .err()
    .expect("the imported platform constructor has no project body");
    assert!(
        error.contains("[NORM-UNBOUND-CALL]") && error.contains("java.math.BigDecimal"),
        "{error}"
    );
}

#[test]
fn nullable_decimal_parameter_keeps_the_presence_test() {
    let lowered = lower(
        "import java.math.BigDecimal;
         import normalizer.intrinsics.N;
         class Entry {
             static int run(@N.Nullable BigDecimal amount) {
                 return amount == null ? 0 : 1;
             }
         }",
    );
    assert_eq!(lowered.context.parameters["amount"].ty, "number?");
    assert!(!lowered.context.open_references.contains("amount"));
    let Node::If { cond, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected both source return arms");
    };
    assert!(matches!(
        cond.as_ref(),
        Node::LocalReferenceEqual { left, right, different: false }
            if matches!(left.as_ref(), Node::Var { name } if name == "amount")
                && matches!(right.as_ref(), Node::Const(value) if value.value.is_null())
    ));
}

#[test]
fn borrowed_nested_field_does_not_include_a_static_singleton_in_the_layout() {
    let lowered = lower(
        "class Inner {
             static final Inner DEFAULT = new Inner();
             int value;
         }
         class Outer { Inner inner; }
         class Entry {
             static int run(Outer input) { return input.inner.value; }
         }",
    );
    let inner = &lowered.context.types["Inner"].fields;
    assert_eq!(inner.len(), 1);
    assert_eq!(inner["value"], "number");
    assert_eq!(lowered.context.types["Outer"].fields["inner"], "Inner");

    let Node::ObjectField { object, field, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the acquired instance field read");
    };
    assert_eq!(field, "value");
    assert!(matches!(
        object.as_ref(),
        Node::ObjectField { object, field, .. }
            if field == "inner" && matches!(object.as_ref(), Node::Var { name } if name == "input")
    ));
}

#[test]
fn inherited_nominal_test_keeps_the_allocated_class_and_all_matching_owners() {
    let lowered = lower(
        "class Parent {}
         class Middle extends Parent {}
         class Child extends Middle {}
         class Entry {
             static boolean run() {
                 Middle item = new Child();
                 return item instanceof Parent;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected object acquisition and the original type test");
    };
    let [
        Action::Let { name, value: Node::NewObject { nominal, .. } },
        Action::Return { value: Node::NominalTypeTest { value, accepted } },
    ] = steps.as_slice() else {
        panic!("expected the source allocation and a run-time nominal test");
    };
    assert_eq!(nominal, "Child");
    assert!(matches!(value.as_ref(), Node::Var { name: actual } if actual == name));
    let accepted: std::collections::BTreeSet<_> = accepted.iter().map(String::as_str).collect();
    assert_eq!(accepted, ["Child", "Middle", "Parent"].into_iter().collect());
}

#[test]
fn parameterized_type_test_observes_the_constructed_reference() {
    let lowered = lower(
        "final class Ticket<T> {
             final T reference;
             Ticket(T reference) { this.reference = reference; }
         }
         class Entry {
             static String label() { return \"issued\"; }
             static boolean run() {
                 return new Ticket<String>(label()) instanceof Ticket<String>;
             }
         }",
    );
    let Node::ReferencePresent { value } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a runtime reference test");
    };
    let Node::ConstructRecord {
        nominal,
        arguments,
        field_arguments,
    } = value.as_ref()
    else {
        panic!("the test must evaluate the generic construction");
    };
    assert_eq!(nominal, "Ticket");
    assert_eq!(field_arguments, &[("reference".into(), 0)]);
    assert!(
        matches!(arguments.as_slice(), [Node::Invoke { function, args }]
        if function == "Entry.label" && args.is_empty())
    );
}

#[test]
fn wide_array_type_test_and_equality_use_the_original_allocation() {
    let lowered = lower(
        "class Entry { static boolean run() {
            int[] counts = new int[] {2};
            Object wide = counts;
            return wide instanceof int[] && counts == wide;
        }}",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a native allocation and its widened alias");
    };
    let [Action::Let {
        name: source,
        value: Node::NewIntegerArray { .. },
    }, Action::Let {
        name: alias,
        value: Node::AsWideArrayReference { value, nominal },
    }, Action::Return {
        value: Node::If { cond, then, .. },
    }] = steps.as_slice()
    else {
        panic!("expected the type test to guard the original reference comparison");
    };
    assert_eq!(nominal, "int[]");
    assert!(matches!(value.as_ref(), Node::Var { name } if name == source));
    assert!(
        matches!(cond.as_ref(), Node::NominalTypeTest { value, accepted }
        if accepted.len() == 1 && accepted.contains(nominal)
            && matches!(value.as_ref(), Node::Var { name } if name == alias))
    );
    let Node::LocalReferenceEqual {
        left,
        right,
        different: false,
    } = then.as_ref()
    else {
        panic!("expected reference identity comparison on the matching path");
    };
    assert!(
        matches!(left.as_ref(), Node::AsWideArrayReference { value, nominal }
        if nominal == "int[]" && matches!(value.as_ref(), Node::Var { name } if name == source))
    );
    assert!(matches!(right.as_ref(), Node::Var { name } if name == alias));
}

#[test]
fn a_string_type_test_keeps_the_integer_division_inside_concatenation() {
    let lowered = lower(
        "class Entry { static boolean run(int divisor) {
            return (\"batch-\" + (64 / divisor)) instanceof String;
         }}",
    );
    let Node::WideTextTest { value } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original String type test");
    };
    let Node::TextConcat { left, right } = value.as_ref() else {
        panic!("expected the whole string concatenation");
    };
    assert!(matches!(left.as_ref(), Node::Const(_)));
    let Node::TextFromInteger { value } = right.as_ref() else {
        panic!("expected string conversion of the acquired integer");
    };
    assert!(matches!(value.as_ref(), Node::IntegerQuotient { right, remainder: false, zero_exception, .. }
        if zero_exception == "java.lang.ArithmeticException"
            && matches!(right.as_ref(), Node::Var { name } if name == "divisor")));
}

#[test]
fn decimal_string_conversion_reads_the_acquired_numeric_choice() {
    let lowered = lower(
        "class Entry { static String run(boolean primary) {
            double amount = primary ? 2.5 : -0.0;
            return \"price \" + amount;
        }}",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected numeric acquisition followed by text conversion");
    };
    let [
        Action::Let { name, value: Node::If { cond, then, otherwise } },
        Action::Return { value: Node::TextConcat { right, .. } },
    ] = steps.as_slice() else {
        panic!("expected the original choice and its string concatenation");
    };
    assert!(matches!(cond.as_ref(), Node::Var { name } if name == "primary"));
    assert!(matches!(then.as_ref(), Node::DisplayedDecimalLiteral { display, .. } if display == "2.5"));
    assert!(matches!(otherwise.as_ref(), Node::ExactDecimalNegation { value }
        if matches!(value.as_ref(), Node::DisplayedDecimalLiteral { display, .. } if display == "0.0")));
    assert!(matches!(right.as_ref(), Node::TextFromDisplayedDecimal { value }
        if matches!(value.as_ref(), Node::Var { name: actual } if actual == name)));
}

#[test]
fn a_nullable_text_choice_keeps_the_original_reference_comparison() {
    let lowered = lower(
        "class Entry { static boolean run(boolean completed) {
            String status = completed ? \"paid\" : null;
            return status != \"unpaid\";
         }}",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the local choice followed by the reference comparison");
    };
    let [
        Action::Let { name: status, value: Node::If { .. } },
        Action::Return { value: Node::LocalReferenceEqual { left, right, different: true } },
    ] = steps.as_slice() else {
        panic!("expected the nullable text choice and the original comparison");
    };
    assert_eq!(status, "status");
    assert!(matches!(left.as_ref(), Node::Var { name } if name == status));
    assert!(matches!(right.as_ref(), Node::Const(value)
        if value.value.as_lit().and_then(|text| text.text_units()) == Some("unpaid".encode_utf16().collect())));
}

#[test]
fn a_final_class_cannot_match_an_interface_it_does_not_implement() {
    let declarations =
        "interface Quote { int price(int units); }
         class Express implements Quote { public int price(int units) { return units; } }
         final class Other {}
         class Holder { static final class Nested {} }";
    let cases = [
        "Quote quote = new Express(); return quote instanceof Other;",
        "Quote quote = new Express(); return quote instanceof Holder.Nested;",
        "Other other = new Other(); return other instanceof Quote;",
    ];
    for body in cases {
        let source = format!("{declarations} class Entry {{ static boolean run() {{ {body} }} }}");
        let Err(error) = lower_at(&source, "src/Entry.java#Entry.run") else {
            panic!("a final class and an unimplemented interface cannot be cast compatible");
        };
        assert!(error.contains("NORM-SOURCE-TYPE") && error.contains("final class"), "{error}");
    }
}

#[test]
fn an_interface_type_test_and_call_use_the_same_selected_receiver() {
    let lowered = lower(
        "interface Quote { int price(int units); }
         class Express implements Quote {
             public int price(int units) { return units * 2 + 1; }
         }
         class Bulk implements Quote { public int price(int units) { return units + 1; } }
         class Entry { static int run(boolean express) {
             Quote quote = express ? new Express() : new Bulk();
             int minimum = quote instanceof Express ? 4 : 2;
             return quote.price(minimum);
         }}",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected an object selection, a type test and a virtual call");
    };
    let [
        Action::Let { name: quote, value: Node::If { .. } },
        Action::Let { name: minimum, value: Node::If { cond, .. } },
        Action::Return { value: Node::InvokeVirtual { receiver, args, .. } },
    ] = steps.as_slice() else {
        panic!("expected the selection, type test and virtual call in source order");
    };
    assert_eq!((quote.as_str(), minimum.as_str()), ("quote", "minimum"));
    assert!(matches!(cond.as_ref(), Node::NominalTypeTest { value, accepted }
        if matches!(value.as_ref(), Node::Var { name } if name == quote)
            && accepted.len() == 1 && accepted.contains("Express")));
    assert!(matches!(receiver.as_ref(), Node::Var { name } if name == quote));
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == minimum));
}

#[test]
fn a_wide_record_pattern_projects_the_reference_acquired_by_its_type_test() {
    let lowered = lower(
        "record Notice(String caption) {}
         class Entry { static String run(boolean structured) {
             Object label = structured ? new Notice(\"priority\") : \"unstructured\";
             if (label instanceof Notice notice) return notice.caption();
             return \"standard\";
         }}",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected one wide value and its matching branch");
    };
    let [Action::Let {
        name: source,
        value: Node::If {
            then, otherwise, ..
        },
    }, Action::Let {
        name: captured,
        value: Node::Var { name: acquired },
    }, Action::PatternBranch {
        condition: Node::NominalTypeTest { value, accepted },
        yes,
        ..
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected construction and both observations in source order");
    };
    assert_eq!(source, acquired);
    assert!(matches!(then.as_ref(), Node::AsWideValue { value }
        if matches!(value.as_ref(), Node::ConstructRecord { nominal, .. } if nominal == "Notice")));
    assert!(matches!(otherwise.as_ref(), Node::AsWideValue { value }
        if matches!(value.as_ref(), Node::Const(_))));
    assert!(matches!(value.as_ref(), Node::Var { name } if name == captured));
    assert_eq!(
        accepted.iter().map(String::as_str).collect::<Vec<_>>(),
        ["Notice"]
    );
    let [Action::Let {
        name: binding,
        value:
            Node::NominalTypeProjection {
                value,
                accepted: projected,
            },
    }, Action::Return {
        value: Node::ObjectField { object, field, .. },
    }] = yes.as_slice()
    else {
        panic!("expected the matching reference and a read from that object");
    };
    assert_eq!(accepted, projected);
    assert_eq!(field, "caption");
    assert!(matches!(value.as_ref(), Node::Var { name } if name == captured));
    assert!(matches!(object.as_ref(), Node::Var { name } if name == binding));
}

#[test]
fn virtual_object_return_reaches_the_source_null_test_as_a_wide_value() {
    use normalizer_ir::executable::ValueType::UnknownInput;

    let lowered = lower("interface Port { Object get(int x); }
        class Impl implements Port { public Object get(int x) { return x; } }
        class Entry {
            static int run(int x) { Port port = new Impl(); return port.get(x) == null ? 0 : 1; }
        }");
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the local receiver and the source return");
    };
    let [Action::Let { .. }, Action::Return { value: Node::If { cond, .. } }] = steps.as_slice() else {
        panic!("expected the virtual result to be tested before selecting an arm");
    };
    assert!(matches!(cond.as_ref(), Node::LocalReferenceEqual { left, .. }
        if matches!(left.as_ref(), Node::InvokeVirtual { targets, returns: UnknownInput, .. }
            if targets.contains_key("Impl"))));
}

#[test]
fn class_super_runs_the_parent_body_on_the_selected_override_receiver() {
    let lowered = lower(
        "class Base {
             int mark(int units) { return units + 4; }
             int quote(int units) { return this.mark(units); }
         }
         class Retail extends Base {
             int mark(int units) { return units + 10; }
             int quote(int units) { return super.quote(units) + 3; }
         }
         class Entry {
             static int run(boolean bulk) {
                 Base selected = new Retail();
                 return selected.quote(bulk ? 7 : 2);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the acquired receiver and method call");
    };
    let [
        Action::Let { name, .. },
        Action::Return { value: Node::InvokeVirtual { receiver, args, targets, .. } },
    ] = steps.as_slice() else {
        panic!("expected runtime class dispatch");
    };
    assert!(matches!(receiver.as_ref(), Node::Var { name: receiver } if receiver == name));
    assert!(matches!(args.as_slice(), [Node::If { cond, .. }]
        if matches!(cond.as_ref(), Node::Var { name } if name == "bulk")));
    let Node::Add { left, .. } = &lowered.functions[&targets["Retail"]].body else {
        panic!("expected the override to add to the parent method result");
    };
    let Node::InvokeObject { function, args } = left.as_ref() else {
        panic!("expected super to invoke a fixed parent body");
    };
    assert_eq!(function, "owned:Retail:Base.quote");
    assert!(matches!(args.as_slice(), [Node::Var { name: receiver }, Node::Var { name }]
        if receiver == "this" && name == "units"));
    assert!(matches!(&lowered.functions[function].body, Node::InvokeObject { function, .. }
        if function == "owned:Retail:Retail.mark"));
}

#[test]
fn virtual_text_result_is_checked_after_the_selected_implementation_runs() {
    let lowered = lower(
        "import normalizer.intrinsics.N;
         interface Label { String read(); }
         class PrintedLabel implements Label {
             @N.Nullable public String read() { return \"label\"; }
         }
         class Entry {
             static String run() { Label label = new PrintedLabel(); return label.read(); }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the receiver allocation and the original return");
    };
    let [
        Action::Let { name, value: Node::NewObject { nominal, .. } },
        Action::Return { value: Node::AssertPresentText { value } },
    ] = steps.as_slice() else {
        panic!("expected the nonnullable return to check the acquired result: {steps:?}");
    };
    assert_eq!((name.as_str(), nominal.as_str()), ("label", "PrintedLabel"));
    let Node::InvokeVirtual { targets, receiver, .. } = value.as_ref() else {
        panic!("the presence check must consume the result of the virtual call");
    };
    assert!(matches!(receiver.as_ref(), Node::Var { name } if name == "label"));
    assert_eq!(targets.len(), 1);
    assert!(matches!(&lowered.functions[&targets["PrintedLabel"]].body, Node::Const(_)));
}

#[test]
fn virtual_call_without_a_source_implementation_is_kept_behind_its_guard() {
    let lowered = lower(
        "interface Fee { int apply(int value); }
         class Lookup {
             static native Fee acquire();
             static int read() { Fee receiver = Lookup.acquire(); return receiver.apply(7); }
         }
         class Entry {
             static int run() { if (false) return Lookup.read(); return 7; }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source guard to reach the engine");
    };
    let [Action::Branch { yes, .. }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected both the guarded call and the normal return: {steps:?}");
    };
    assert!(matches!(yes.as_slice(), [Action::Return { value: Node::Invoke { function, .. } }]
        if function == "Lookup.read"));
    let Node::Action { steps, .. } = &lowered.functions["Lookup.read"].body else {
        panic!("expected the acquisition and the dependent virtual call");
    };
    assert!(matches!(steps.as_slice(),
        [Action::Let { value: Node::UnavailableCall { target, .. }, .. },
         Action::Return { value: Node::InvokeVirtual { targets, receiver, args, .. } }]
        if target == "Lookup.acquire" && targets.is_empty() && args.len() == 1
            && matches!(receiver.as_ref(), Node::Var { name } if name == "receiver")));
}

#[test]
fn a_checked_interface_upcast_preserves_both_operands_of_reference_equality() {
    for (comparison, first, second, different) in
        [("parent == child", "parent", "child", false), ("child != parent", "child", "parent", true)]
    {
        let lowered = lower(&format!(
            "interface Parent {{ int fee(int units); }}
             final class Child implements Parent {{ public int fee(int units) {{ return units; }} }}
             class Entry {{ static boolean run() {{
                 Child child = new Child();
                 Parent parent = child;
                 return {comparison};
             }} }}"
        ));
        let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
            panic!("expected the allocation, upcast and reference comparison");
        };
        let [Action::Let { name: child, .. },
             Action::Let { name: parent, value: Node::Var { name: alias } },
             Action::Return { value: Node::LocalReferenceEqual { left, right, different: actual } }] =
            steps.as_slice()
        else {
            panic!("the interface local must hold the already allocated reference");
        };
        assert_eq!((child.as_str(), parent.as_str(), alias.as_str()), ("child", "parent", "child"));
        assert!(matches!(left.as_ref(), Node::Var { name } if name == first));
        assert!(matches!(right.as_ref(), Node::Var { name } if name == second));
        assert_eq!(*actual, different);
    }
}

#[test]
fn a_static_field_declared_as_an_interface_keeps_its_assembled_receiver() {
    let sources = [
        (
            "interface Service { int read(int value); }
             class Standard implements Service {
                 public int read(int value) { return value + 1; }
                 public int implementationOnly(int value) { return value + 2; }
             }",
            "owned:Standard:Standard.read",
        ),
        (
            "interface Service { default int read(int value) { return value + 1; } }
             class Standard implements Service {
                 public int implementationOnly(int value) { return value + 2; }
             }",
            "owned:Standard:Service.read",
        ),
    ];
    for (declarations, target) in sources {
        let source = format!(
            "{declarations}
             class Registry {{ static final Service INSTANCE = new Standard(); }}
             class Entry {{ static int run(int value) {{ return Registry.INSTANCE.read(value); }} }}"
        );
        let graph = lower(&source);
        let Node::InvokeObject { function, args } = &graph.functions[&graph.entry].body else {
            panic!("expected to invoke the method using the assembled object");
        };
        assert!(function.ends_with(target));
        assert!(matches!(args.as_slice(),
            [Node::AssemblyReference { identity, nominal, .. }, Node::Var { name }]
            if identity == "src/Entry.java#Registry.INSTANCE" && nominal == "Standard" && name == "value"));
        assert!(matches!(graph.functions[function].body, Node::Add { .. }));

        let wrong_member = source.replace("INSTANCE.read(", "INSTANCE.implementationOnly(");
        let Err(error) = lower_at(&wrong_member, "src/Entry.java#Entry.run") else {
            panic!("a method absent from the declared interface cannot be called");
        };
        assert!(error.contains("NORM-UNBOUND-CALL"), "{error}");
    }
}

#[test]
fn a_static_call_keeps_the_body_bound_through_an_interface_field() {
    let lowered = lower(
        "class Helper { int bump(int input) { return input + 2; } }
         interface Globals { Helper ENTRY = new Helper(); }
         class Entry { static int run(int input) { return Globals.ENTRY.bump(input); } }",
    );
    let Node::InvokeObject { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a call on the object held in the interface field");
    };
    assert!(function.ends_with(":Helper.bump"));
    assert!(matches!(args.as_slice(), [Node::AssemblyReference { identity, nominal, .. }, Node::Var { name }]
        if identity == "src/Entry.java#Globals.ENTRY" && nominal == "Helper" && name == "input"));
    assert!(matches!(lowered.functions[function].body, Node::Add { .. }));
}

#[test]
fn an_interface_field_with_an_illegal_modifier_cannot_become_a_static_receiver() {
    for modifier in ["private", "protected", "transient"] {
        let source = format!(
            "class Helper {{ int bump(int input) {{ return input + 2; }} }}
             interface Globals {{ {modifier} Helper ENTRY = new Helper(); }}
             class Entry {{ static int run(int input) {{ return Globals.ENTRY.bump(input); }} }}"
        );
        let Err(error) = lower_at(&source, "src/Entry.java#Entry.run") else {
            panic!("Java must reject an explicitly {modifier} interface field");
        };
        assert!(error.contains("[JAVA-FIELD-MODIFIER]"), "{error}");
    }
}

#[test]
fn a_static_wrapper_retains_the_identity_returned_by_its_assembled_helper() {
    let lowered = lower(
        "class Tariff {
            static final Tariff RETAIL = new Tariff();
            private Tariff selected() { return this; }
            int quote(int units) { return selected() == this ? units * 2 : units; }
         }
         class Entry { static int run(int units) { return Tariff.RETAIL.quote(units); } }",
    );
    let Node::InvokeObject { function: quote, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the outer call to acquire its assembled receiver");
    };
    assert!(matches!(args.as_slice(), [Node::AssemblyReference { identity, nominal, .. }, Node::Var { name }]
        if identity == "src/Entry.java#Tariff.RETAIL" && nominal == "Tariff" && name == "units"));
    let Node::If { cond, .. } = &lowered.functions[quote].body else {
        panic!("expected the original identity-dependent conditional");
    };
    let Node::LocalReferenceEqual { left, right, different: false } = cond.as_ref() else {
        panic!("expected the original test of object identity");
    };
    let Node::InvokeObject { function: selected, args } = left.as_ref() else {
        panic!("expected the helper call to pass on the acquired receiver");
    };
    assert!(selected.ends_with(":Tariff.selected"));
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "this"));
    assert!(matches!(&lowered.functions[selected].body, Node::Var { name } if name == "this"));
    assert!(matches!(right.as_ref(), Node::Var { name } if name == "this"));
}

#[test]
fn two_assembled_fields_keep_their_receiver_and_method_at_each_call() {
    let lowered = lower(
        "class PortA { int f(int x) { return x; } }
         class PortB { int g(int x) { return x; } }
         class Entry {
             static final PortA A = new PortA();
             static final PortB B = new PortB();
             static int run(int x) { return A.f(x) + B.g(x); }
         }",
    );
    let Node::Add { left, right } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the two calls in source operand order");
    };
    for (node, field, class, target) in [
        (left, "A", "PortA", "PortA.f"),
        (right, "B", "PortB", "PortB.g"),
    ] {
        let Node::InvokeObject { function, args } = node.as_ref() else {
            panic!("expected {field} to be passed as the instance receiver");
        };
        assert!(function.ends_with(target));
        assert!(matches!(args.as_slice(), [Node::AssemblyReference { identity, nominal, .. }, Node::Var { name }]
            if identity == &format!("src/Entry.java#Entry.{field}") && nominal == class && name == "x"));
        assert!(matches!(&lowered.functions[function].body, Node::Var { name } if name == "x"));
    }
}

#[test]
fn two_instances_using_one_port_declaration_keep_separate_bound_endpoints() {
    let lowered = lower(
        "import normalizer.intrinsics.N;
         class Probe { native int read(int input); }
         class Entry {
             static final Entry A = new Entry(new Probe());
             static final Entry B = new Entry(new Probe());
             @N.External private final Probe probe;
             Entry(Probe probe) { this.probe = probe; }
             int sample(int input) { return probe.read(input); }
             static int run() { return A.sample(1) + B.sample(2); }
         }",
    );
    let Node::Add { left, right } = &lowered.functions[&lowered.entry].body else {
        panic!("expected both source invocations as add operands");
    };
    let mut contracts = Vec::new();
    for (operand, endpoint) in [
        (left, "src/Entry.java#Entry.A.probe.read"),
        (right, "src/Entry.java#Entry.B.probe.read"),
    ] {
        let Node::InvokeObject { function, .. } = operand.as_ref() else {
            panic!("expected to invoke the assembled object's method");
        };
        let Node::ExternalCall { contract, endpoint: actual, .. } =
            &lowered.functions[function].body
        else {
            panic!("expected the original external call in the callee body");
        };
        assert_eq!(actual, endpoint);
        assert!(lowered.ports.contains_key(contract));
        contracts.push(contract);
    }
    assert_ne!(contracts[0], contracts[1]);
}

#[test]
fn interface_default_uses_the_receiver_named_by_a_qualified_static_field() {
    let lowered = lower(
        "interface Parent {
             int adjust(int input);
             default int read(int input) { return Holder.INSTANCE.adjust(input); }
         }
         interface Child extends Parent {}
         class Impl implements Child { public int adjust(int input) { return input * 2; } }
         class Holder { static final SourceOffset INSTANCE = new SourceOffset(); }
         class SourceOffset { int adjust(int input) { return input + 7; } }
         class Entry {
             static int run(int value) { Child ref = new Impl(); return ref.read(value); }
         }",
    );
    let default = &lowered.functions["owned:Impl:Parent.read"].body;
    let Node::InvokeObject { function, args } = default else {
        panic!("expected the default body to call the object named by the qualified field");
    };
    assert!(function.ends_with(":SourceOffset.adjust"));
    assert!(matches!(args.as_slice(), [Node::AssemblyReference { identity, nominal, .. }, Node::Var { name }]
        if identity == "src/Entry.java#Holder.INSTANCE" && nominal == "SourceOffset" && name == "input"));
    assert!(matches!(&lowered.functions[function].body, Node::Add { .. }));
}

#[test]
fn private_generic_helper_does_not_enter_the_default_dispatch_table() {
    let lowered = lower(
        "interface Service {
             default int read(boolean large) { return large ? 19 : 12; }
             private <Item> int read(Item item) { return 4; }
         }
         class Impl implements Service {}
         class Entry {
             static int run(boolean large) { Service svc = new Impl(); return svc.read(large); }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected construction followed by default dispatch");
    };
    let [Action::Let { .. }, Action::Return {
        value: Node::InvokeVirtual { targets, .. },
    }] = steps.as_slice()
    else {
        panic!("expected a virtual call on the interface reference");
    };
    assert_eq!(targets.len(), 1);
    assert!(matches!(
        &lowered.functions[&targets["Impl"]].body,
        Node::If { .. }
    ));
    assert_eq!(lowered.functions.len(), 2);
}

#[test]
fn unused_abstract_generic_declarations_still_reject_an_erased_signature_collision() {
    let source = "interface Lookup<T> {
                      T read(T value);
                      Object read(Object value);
                  }
                  interface Raw extends Lookup { int available(int quantity); }
                  class Entry { static int run(int units) { return units; } }";
    let Err(error) = lower_at(source, "src/Entry.java#Entry.run") else {
        panic!("unused interface declarations still need distinct erased signatures");
    };
    assert!(error.contains("[NORM-CLASS-SHAPE]"), "{error}");
    assert!(error.contains("location=Lookup"), "{error}");
}

#[test]
fn private_generic_helper_cannot_duplicate_the_erased_default_signature() {
    let Err(error) = lower_at(
        "interface Service {
             default int read(Object item) { return 19; }
             private <Item> int read(Item item) { return 4; }
         }
         class Entry { static int run() { return 0; } }",
        "src/Entry.java#Entry.run",
    ) else {
        panic!("the generic parameter has the same erased type as Object");
    };
    assert!(error.contains("NORM-OVERLOAD"));
}

#[test]
fn an_assembled_final_field_keeps_its_constructor_argument_in_ir() {
    let declarations = [
        "class Counter {
             final int delta;
             Counter(int delta) { this.delta = delta; }
             int add(int delta) { return delta + this.delta; }
         }",
        "record Counter(int delta) {
             int add(int delta) { return delta + this.delta; }
         }",
    ];
    for receiver in declarations {
        let source = format!(
            "{receiver} class Entry {{ static final Counter INSTANCE = new Counter(5); }}"
        );
        let lowered = lower_at(&source, "src/Entry.java#Entry.INSTANCE.add")
            .expect("the selected assembly proves the final field");
        let Node::Add { left, right } = &lowered.functions[&lowered.entry].body else {
            panic!("both source operands must survive");
        };
        assert!(matches!(left.as_ref(), Node::Var { name } if name == "delta"));
        assert!(matches!(right.as_ref(), Node::Const(value)
            if value.value.as_lit().unwrap().as_integer().unwrap().to_string() == "5"));
        assert!(lowered.context.environment.is_empty());
    }
}

#[test]
fn startup_interface_calls_keep_the_selected_allocation_identity() {
    let setup = "interface Step { int apply(int units); }
         class First implements Step { public int apply(int units) { return units + 1; } }
         class Second implements Step { public int apply(int units) { return units + 2; } }";
    let constructors = [
        (
            "class Counter {
                 private Step step;
                 Counter(Step initial, Step selected) { this.step = initial; this.step = selected; }
                 int run(int units) { return step.apply(units); }
             }
             class Entry { static final Counter INSTANCE = new Counter(new First(), new Second()); }",
            "Entry.INSTANCE:argument:1",
        ),
        (
            "class Counter {
                 private Step step;
                 void setStep(Step selected) { this.step = selected; }
                 int run(int units) { return step.apply(units); }
             }
             class Entry {
                 static final Second HELPER = new Second();
                 static final Counter INSTANCE = new Counter();
                 static { INSTANCE.setStep(HELPER); }
             }",
            "Entry.HELPER",
        ),
    ];
    for (source, expected_identity) in constructors {
        let lowered = lower_at(&format!("{setup} {source}"), "src/Entry.java#Entry.INSTANCE.run")
            .expect("the startup assignment binds the actual interface implementation");
        let Node::InvokeVirtual { receiver, args, .. } = &lowered.functions[&lowered.entry].body
        else {
            panic!("expected the original dispatch through the declared interface");
        };
        assert!(matches!(receiver.as_ref(), Node::AssemblyReference { identity, nominal, .. }
            if identity == expected_identity && nominal == "Second"));
        assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "units"));
    }
}

#[test]
fn assembly_keeps_the_identity_of_a_specialized_generic_dependency() {
    let lowered = lower_assembled(
        "final class Step<Item> {
             int advance(int value) { return value + 1; }
         }
         class Entry {
             static final Entry INSTANCE = new Entry(new Step<String>());
             private final Step<java.lang.String> step;
             Entry(Step<java.lang.String> step) { this.step = step; }
             int run(int value) { return step.advance(value); }
         }",
        "src/Entry.java#Entry.INSTANCE.run",
    );
    let Node::InvokeObject { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a call to the source method on the assembled dependency");
    };
    assert!(function.ends_with(":Step.advance"));
    assert!(lowered.functions.contains_key(function));
    assert!(matches!(args.as_slice(), [
        Node::AssemblyReference { identity, nominal, fields },
        Node::Var { name }
    ] if identity == "Entry.INSTANCE:argument:0" && nominal == "Step"
        && fields.is_empty() && name == "value"));
}

#[test]
fn assembled_dependency_uses_the_inherited_body_on_its_allocated_object() {
    let lowered = lower_at(
        "class Base {
             Base() {}
             int offset(int value) { return value + 2; }
         }
         class Step extends Base {}
         class Counter {
             private final Step step;
             Counter(Step step) { this.step = step; }
             int run(int value) { return step.offset(value); }
         }
         class Entry { static final Counter INSTANCE = new Counter(new Step()); }",
        "src/Entry.java#Entry.INSTANCE.run",
    )
    .expect("an empty parent constructor preserves the assembled dependency");
    let Node::InvokeObject { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the dependency call on the allocated object");
    };
    assert_eq!(function, "owned:Step:Base.offset");
    assert!(matches!(args.as_slice(), [
        Node::AssemblyReference { nominal, .. }, Node::Var { name },
    ] if nominal == "Step" && name == "value"));
}

#[test]
fn inherited_entry_helper_still_dispatches_through_the_assembled_receiver() {
    let lowered = lower_at(
        "class Pricing {
             int rate(int value) { return value + 2; }
             int total(int value) { return rate(value); }
         }
         class Entry extends Pricing {
             static final Entry INSTANCE = new Entry();
             int rate(int value) { return value + 5; }
             int run(int value) { return total(value); }
         }",
        "src/Entry.java#Entry.INSTANCE.run",
    )
    .expect("the inherited helper may call an override on the same entry receiver");
    let Node::Invoke { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the inherited source call");
    };
    assert_eq!(function, "Pricing.total");
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "value"));
    assert!(matches!(&lowered.functions[function].body,
        Node::Invoke { function, .. } if function == "Entry.rate"));
}

#[test]
fn an_assembled_final_field_keeps_its_constructor_local_separate_from_the_reader() {
    let lowered = lower_at(
        "class Entry {
            static final Entry INSTANCE = new Entry();
            private final int seed;
            Entry() { int base = 2; seed = base + 1; }
            int run(int base) { return seed + base; }
         }",
        "src/Entry.java#Entry.INSTANCE.run",
    )
    .expect("the constructor's local computation is a closed field initializer");
    let Node::Add { left, right } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source field read and method argument");
    };
    assert!(matches!(right.as_ref(), Node::Var { name } if name == "base"));
    let Node::LetValue { name, initializer, body, .. } = left.as_ref() else {
        panic!("expected the constructor's local declaration before the field value");
    };
    assert_ne!(name, "base");
    assert!(matches!(initializer.as_ref(), Node::Const(value)
        if value.value.as_lit().unwrap().as_integer().unwrap().to_string() == "2"));
    assert!(matches!(body.as_ref(), Node::Add { left, right }
        if matches!(left.as_ref(), Node::Var { name: local } if local == name)
            && matches!(right.as_ref(), Node::Const(value)
                if value.value.as_lit().unwrap().as_integer().unwrap().to_string() == "1")));
    assert!(lowered.context.environment.is_empty());
}

#[test]
fn a_singleton_holder_with_inert_superclasses_keeps_its_declared_field_identity() {
    let lowered = lower(
        "class Root {}
         class Base extends Root {}
         class Delegate { int read() { return 23; } }
         class Holder extends Base {
             static final Delegate GLOBAL = new Delegate();
         }
         class Entry {
             static int run() { return Holder.GLOBAL.read(); }
         }",
    );
    let Node::InvokeObject { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a call on the source singleton");
    };
    assert!(function.ends_with(":Delegate.read"));
    assert!(
        matches!(args.as_slice(), [Node::AssemblyReference { identity, nominal, fields }]
        if identity == "src/Entry.java#Holder.GLOBAL" && nominal == "Delegate" && fields.is_empty())
    );
}

#[test]
fn a_source_factory_binds_the_allocated_singleton_and_its_constructor_argument() {
    let lowered = lower(
        "class Service {
             static final Service INSTANCE = create();
             private final int offset;
             private static Service create() { return new Service(2); }
             private Service(int offset) { this.offset = offset; }
             int add(int value) { return value + offset; }
         }
         class Entry {
             static int run(int value) { return Service.INSTANCE.add(value); }
         }",
    );
    let Node::InvokeObject { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a call on the assembled receiver");
    };
    let [Node::AssemblyReference {
        identity,
        nominal,
        fields,
    }, Node::Var { name }] = args.as_slice()
    else {
        panic!("expected the factory's allocated identity followed by the business argument");
    };
    assert_eq!(identity, "src/Entry.java#Service.INSTANCE");
    assert_eq!(nominal, "Service");
    assert_eq!(name, "value");
    assert!(function.ends_with(":Service.add"));
    assert!(matches!(&fields["offset"], Node::Const(value)
        if value.value.as_lit().and_then(|lit| lit.as_integer()) == Some(2.into())));
    assert!(!lowered.functions.contains_key("Service.create"));
}

#[test]
fn an_assembled_singleton_carries_its_constant_and_constructor_dependency() {
    let lowered = lower(
        "class Step { int advance(int value) { return value + 1; } }
         class Service {
             static final Service INSTANCE = new Service(new Step());
             private final int offset = 2;
             private final Step step;
             Service(Step step) { this.step = step; }
             int run(int value) { return step.advance(value) + offset; }
         }
         class Entry {
             static int run(int value) { return Service.INSTANCE.run(value); }
         }",
    );
    let Node::InvokeObject { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the call on the assembled service");
    };
    let [Node::AssemblyReference {
        identity,
        nominal,
        fields,
    }, Node::Var { name }] = args.as_slice()
    else {
        panic!("expected the assembly identity and the original input");
    };
    assert_eq!(identity, "src/Entry.java#Service.INSTANCE");
    assert_eq!(nominal, "Service");
    assert_eq!(name, "value");
    assert!(matches!(&fields["offset"], Node::Const(value)
        if value.value.as_lit().and_then(|lit| lit.as_integer()) == Some(2.into())));
    assert!(matches!(&fields["step"], Node::AssemblyReference {
        identity: dependency, nominal, ..
    } if dependency == &format!("{identity}:argument:0") && nominal == "Step"));
    let Node::Add { left, right } = &lowered.functions[function].body else {
        panic!("expected a method call and the configured offset");
    };
    assert!(
        matches!(left.as_ref(), Node::InvokeObject { function, args }
        if function.ends_with(":Step.advance") && matches!(args.as_slice(),
            [Node::ObjectField { field, .. }, Node::Var { name }]
                if field == "step" && name == "value"))
    );
    assert!(matches!(right.as_ref(), Node::ObjectField { field, .. } if field == "offset"));
}

#[test]
fn a_static_call_through_an_assembled_field_acquires_the_primary_before_its_actual() {
    let lowered = lower_at(
        "class Price { static int quote(int input) { return input * 2; } }
         class Entry {
            static final Entry INSTANCE = new Entry(new Price());
            private final Price price;
            Entry(Price price) { this.price = price; }
            int run(int input) { return this.price.quote(input); }
         }",
        "src/Entry.java#Entry.INSTANCE.run",
    )
    .expect("a source field can be the primary of a static call");
    let Node::InvokeArguments { function, arguments, .. } = &lowered.functions[&lowered.entry].body
    else {
        panic!("expected acquisition of the original primary before the static call");
    };
    assert_eq!(function, "Price.quote");
    assert!(matches!(arguments.as_slice(),
        [CallPart::Discard { value: Node::AssemblyReference { identity, nominal, .. } },
         CallPart::Value { value: Node::Var { name } }]
        if identity == "Entry.INSTANCE:argument:0" && nominal == "Price" && name == "input"));
}

#[test]
fn a_later_local_only_shadows_the_enclosing_static_receiver_after_its_declaration() {
    let lowered = lower_at(
        "class Worker { int adjust(int value) { return value + 7; } }
         class Alternate { int adjust(int value) { return value + 100; } }
         class Outer {
            static final Worker primary = new Worker();
            static class Entry {
                static int run(int value) {
                    int before = primary.adjust(value);
                    Alternate primary = new Alternate();
                    int after = primary.adjust(value);
                    return before + after;
                }
            }
         }",
        "src/Entry.java#Outer.Entry.run",
    )
    .expect("each call site has its own lexical receiver");
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original local declarations");
    };
    let [Action::Let { value: Node::InvokeObject { function: before, args: static_args }, .. },
         Action::Let { name, value: Node::NewObject { nominal, .. } },
         Action::Let { value: Node::InvokeObject { function: after, args }, .. },
         Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected both calls and the local allocation between them: {steps:?}");
    };
    assert!(before.ends_with(":Worker.adjust"));
    assert!(matches!(static_args.as_slice(), [Node::AssemblyReference { identity, nominal, .. }, Node::Var { name }]
        if identity == "src/Entry.java#Outer.primary" && nominal == "Worker" && name == "value"));
    assert_eq!(name, "primary");
    assert_eq!(nominal, "Alternate");
    assert_eq!(after, "owned:Alternate:Alternate.adjust");
    assert!(matches!(args.as_slice(), [Node::Var { name: receiver }, Node::Var { name: value }]
        if receiver == "primary" && value == "value"));
}

#[test]
fn an_unavailable_instance_call_keeps_the_original_receiver_and_argument() {
    let lowered = lower_at(
        "class Entry {
            static final Entry INSTANCE = new Entry();
            private native int estimate(int units);
            int run(int units) {
                if (false) return this.estimate(units);
                return units * 2;
            }
        }",
        "src/Entry.java#Entry.INSTANCE.run",
    )
    .expect("the call must reach IR for the engine to decide reachability");
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected source actions");
    };
    let [Action::Branch { condition, yes, .. }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected the original guard and following return");
    };
    assert!(matches!(condition, Node::Const(value) if value.value.as_bool() == Some(false)));
    assert!(matches!(yes.as_slice(),
        [Action::Return { value: Node::UnavailableCall { target, operands, check_object_receiver: true, .. } }]
        if target == "Entry.estimate"
            && matches!(operands.as_slice(),
                [Node::EntryReceiverReference { nominal, fields }, Node::Var { name }]
                if nominal == "Entry" && fields.is_empty() && name == "units")));
}

#[test]
fn returning_the_entry_receiver_carries_its_proved_fields_on_the_same_identity() {
    let lowered = lower_assembled(
        "class Quote {
             final int amount = 7;
             Quote() {}
             Quote snapshot() { return this; }
         }
         class Entry { static final Quote INSTANCE = new Quote(); }",
        "src/Entry.java#Entry.INSTANCE.snapshot",
    );
    let Node::EntryReceiverReference { nominal, fields } = &lowered.functions[&lowered.entry].body
    else {
        panic!("expected the returned object to retain its entry receiver identity");
    };
    assert_eq!(nominal, "Quote");
    assert!(matches!(&fields["amount"], Node::Const(value)
        if value.value.as_lit().and_then(|lit| lit.as_integer()) == Some(7.into())));
}

#[test]
fn a_nested_record_uses_its_qualified_constructor_and_component() {
    let lowered = lower(
        "class Entry {
            record Tariff(int levy) {}
            static int run(int amount) { return new Tariff(amount).levy(); }
        }",
    );
    let Node::ObjectField { object, field, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the generated component access");
    };
    assert_eq!(field, "levy");
    assert!(matches!(object.as_ref(),
        Node::ConstructRecord { nominal, arguments, field_arguments }
        if nominal == "Entry.Tariff"
            && matches!(arguments.as_slice(), [Node::Var { name }] if name == "amount")
            && field_arguments == &[("levy".to_owned(), 0)]));
}

#[test]
fn closed_overloads_keep_the_selected_source_method_and_original_argument() {
    let lowered = lower(
        "class Fees {
            static int quote(int units) { return units + 1; }
            static int quote(long units) { return units == 4L ? 10 : 11; }
         }
         class Entry {
            static int run(boolean wide) {
                return wide ? Fees.quote(4L) : Fees.quote(4);
            }
         }",
    );
    let Node::If { cond, then, otherwise } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original conditional call sites");
    };
    assert!(matches!(cond.as_ref(), Node::Var { name } if name == "wide"));
    let call = |node: &Node| {
        let Node::Invoke { function, args } = node else {
            panic!("expected a bound source call");
        };
        assert!(matches!(args.as_slice(), [Node::Const(value)]
            if value.value.as_lit().unwrap().as_integer().unwrap().to_string() == "4"));
        function.clone()
    };
    let wide = call(then);
    let narrow = call(otherwise);
    assert_ne!(wide, narrow);
    assert!(matches!(lowered.functions[&wide].body, Node::If { .. }));
    assert!(matches!(lowered.functions[&narrow].body, Node::Add { .. }));
}

#[test]
fn integer_constants_keep_their_declaring_owner_and_unexecuted_initializers() {
    let lowered = lower(
        "class Limits {
             private static final int BASE = 12;
             static final int PRIORITY = BASE + 7;
         }
         class Entry {
             static int run(int BASE) { return BASE + Limits.PRIORITY; }
         }",
    );
    let call = |node: &Node| match node {
        Node::Invoke { function, args } if args.is_empty() => function.clone(),
        _ => panic!("expected the bound constant initializer"),
    };
    let Node::Add { left, right } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original sum");
    };
    assert!(matches!(left.as_ref(), Node::Var { name } if name == "BASE"));
    let priority = &lowered.functions[&call(right)];
    assert_eq!(priority.origin.excerpt, "PRIORITY");
    let Node::Add { left, right } = &priority.body else {
        panic!("expected the unevaluated initializer");
    };
    let base = &lowered.functions[&call(left)];
    assert_eq!(base.origin.excerpt, "BASE");
    assert!(matches!(&base.body, Node::Const(value)
        if value.value.as_lit().unwrap().as_integer().unwrap().to_string() == "12"));
    assert!(matches!(right.as_ref(), Node::Const(value)
        if value.value.as_lit().unwrap().as_integer().unwrap().to_string() == "7"));
    assert!(lowered.heap_fields.is_empty());
}

#[test]
fn qualified_static_call_reads_the_original_blank_final_initializer() {
    let lowered = lower(
        "class Fees {
             private static final int HANDLING;
             static { HANDLING = 3 + 1; }
             static int quote(int quantity) { return quantity + HANDLING; }
         }
         class Entry {
             static int run(boolean express) { return Fees.quote(express ? 5 : 2); }
         }",
    );
    let Node::Invoke { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a static call with the original argument");
    };
    assert!(matches!(args.as_slice(), [Node::If { cond, .. }]
        if matches!(cond.as_ref(), Node::Var { name } if name == "express")));
    let Node::Add { left, right } = &lowered.functions[function].body else {
        panic!("expected the helper to read its declaring owner's field");
    };
    assert!(matches!(left.as_ref(), Node::Var { name } if name == "quantity"));
    let Node::Invoke { function, args } = right.as_ref() else {
        panic!("expected the bound initializer");
    };
    assert!(args.is_empty());
    let initializer = &lowered.functions[function];
    assert_eq!(initializer.origin.excerpt, "HANDLING");
    assert!(matches!(&initializer.body, Node::Add { .. }));
    assert!(lowered.context.startup_checks.is_empty());
}

#[test]
fn blank_final_static_field_cannot_use_constant_expression_narrowing() {
    let result = lower_at(
        "class Fees {
             static final int HANDLING;
             static { HANDLING = 4; }
         }
         class Entry {
             static int run() { byte amount = Fees.HANDLING; return amount; }
         }",
        "src/Entry.java#Entry.run",
    );
    let error = result
        .err()
        .expect("a blank final field may not implicitly narrow to byte");
    assert!(error.contains("nonconstant int binding HANDLING cannot implicitly narrow to Java byte"));
}

#[test]
fn constructor_delegation_keeps_a_static_helper_as_an_ordered_operand() {
    let lowered = lower(
        "class Fee {
            int units;
            Fee(boolean priority) { this(weight(priority)); }
            Fee(int units) { this.units = units; }
            private static int weight(boolean priority) { return priority ? 7 : 2; }
         }
         class Entry {
            static int run(boolean priority) { return new Fee(priority).units; }
         }",
    );
    let Node::ObjectField { object, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the field read after construction");
    };
    let Node::Construct { initializer, args, .. } = object.as_ref() else {
        panic!("expected the selected constructor invocation");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "priority"));
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected constructor actions");
    };
    assert!(matches!(steps.as_slice(), [
        Action::Discard { value: Node::InvokeObject { function, args } },
        Action::Return { .. },
    ] if function != initializer && matches!(args.as_slice(), [
         Node::Var { name }, Node::Invoke { function, args },
    ] if name == "this" && function == "Fee.weight"
        && matches!(args.as_slice(), [Node::Var { name }] if name == "priority"))));
}

#[test]
fn source_super_constructor_runs_on_the_same_object_before_the_child_update() {
    let lowered = lower(
        "class Base {
            int units;
            Base(int initial) { this.units = initial; }
         }
         class Child extends Base {
            Child(boolean bulk) { super(bulk ? 7 : 4); units += 3; }
         }
         class Entry {
            static int run(boolean bulk) { return new Child(bulk).units; }
         }",
    );
    let entry = &lowered.functions[&lowered.entry].body;
    let Node::ObjectField { object, field, .. } = entry else {
        panic!("expected a field read on the constructed object");
    };
    assert_eq!(field, "units");
    let Node::Construct {
        nominal,
        initializer,
        args,
        fields,
    } = object.as_ref()
    else {
        panic!("expected a single construction");
    };
    assert_eq!(nominal, "Child");
    assert!(fields.contains_key("units"));
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "bulk"));
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected executable child constructor");
    };
    let [Action::Discard {
        value: Node::InvokeObject {
            function: base,
            args,
        },
    }, Action::StoreObjectField {
        object,
        field,
        value: Node::Add { left, right },
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected the parent call before the child update");
    };
    let [Node::Var { name }, Node::If {
        cond,
        then,
        otherwise,
    }] = args.as_slice()
    else {
        panic!("expected a receiver and a conditional argument");
    };
    assert_eq!(name, "this");
    assert!(matches!(cond.as_ref(), Node::Var { name } if name == "bulk"));
    for (branch, expected) in [(then, "7"), (otherwise, "4"), (right, "3")] {
        assert!(matches!(branch.as_ref(), Node::Const(value)
            if value.value.as_lit().unwrap().as_integer().unwrap().to_string() == expected));
    }
    assert_eq!(field, "units");
    assert!(matches!(object, Node::Var { name } if name == "this"));
    assert!(
        matches!(left.as_ref(), Node::ObjectField { object, field, .. }
        if field == "units" && matches!(object.as_ref(), Node::Var { name } if name == "this"))
    );
    let base = &lowered.functions[base];
    assert_eq!(base.origin.excerpt, "Base");
    let Node::Action { steps, .. } = &base.body else {
        panic!("expected executable parent constructor");
    };
    assert!(matches!(steps.as_slice(), [
        Action::StoreObjectField { object: Node::Var { name: receiver }, field, value: Node::Var { name } },
        Action::Return { .. },
    ] if receiver == "this" && field == "units" && name == "initial"));
}

fn lower_assembled(source: &str, locator: &str) -> LoweredEntry {
    lower_at(source, locator).expect("Java must deliver assembled IR")
}

#[test]
fn a_static_startup_call_acquires_its_primary_before_its_argument() {
    let lowered = lower_assembled(
        "final class Step {}
         class Counter {
             static void verify(Step configured) {
                 if (configured == null) throw new IllegalStateException();
             }
             int run(int value) { return value + 2; }
         }
         class Entry {
             static final Step HELPER = new Step();
             static final Counter INSTANCE = new Counter();
             static { INSTANCE.verify(HELPER); }
         }",
        "src/Entry.java#Entry.INSTANCE.run",
    );
    let [check] = lowered.context.startup_checks.as_slice() else {
        panic!("expected a single pre-entry check");
    };
    let Node::Action { steps, .. } = &lowered.functions[check].body else {
        panic!("expected an executable pre-entry check");
    };
    let [Action::Discard {
        value:
            Node::InvokeArguments {
                function,
                arguments,
                defaults,
            },
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected a static call followed by normal completion");
    };
    assert_eq!(function, "Counter.verify");
    assert!(defaults.is_empty());
    assert!(matches!(arguments.as_slice(), [
        CallPart::Discard { value: Node::AssemblyReference { identity: primary, nominal: receiver, .. } },
        CallPart::Value { value: Node::AssemblyReference { identity: actual, nominal: parameter, .. } },
    ] if primary == "Entry.INSTANCE" && receiver == "Counter"
        && actual == "Entry.HELPER" && parameter == "Step"));
    assert!(
        matches!(&lowered.functions[function].body, Node::Action { steps, .. }
        if matches!(steps.as_slice(),
            [Action::Branch { condition: Node::LocalReferenceEqual { .. }, yes, no, .. },
             Action::Return { .. }]
                if no.is_empty() && matches!(yes.as_slice(), [Action::Throw { class, .. }]
                    if class == "java.lang.IllegalStateException")))
    );
}

#[test]
fn startup_scalar_configuration_uses_the_injected_identity() {
    let lowered = lower_assembled(
        "class Service {
             int units;
             int quote() { return units; }
         }
         class Counter {
             private Service service;
             void inject(Service value) { service = value; }
             int run() { return service.quote(); }
         }
         class Entry {
             static final Service SERVICE = new Service();
             static final Counter INSTANCE = new Counter();
             static { SERVICE.units = initial(2); INSTANCE.inject(SERVICE); }
             private static int initial(int base) { return base + 1; }
         }",
        "src/Entry.java#Entry.INSTANCE.run",
    );
    let [check] = lowered.context.startup_checks.as_slice() else {
        panic!("expected one startup field write");
    };
    let Node::Action { steps, .. } = &lowered.functions[check].body else {
        panic!("expected an executable startup field write");
    };
    let [Action::StoreObjectField {
        object:
            Node::AssemblyReference {
                identity,
                nominal,
                fields,
            },
        field,
        value: Node::Invoke { function, args },
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected a source call whose result is stored before entry");
    };
    assert_eq!(identity, "Entry.SERVICE");
    assert_eq!(nominal, "Service");
    assert_eq!(field, "units");
    assert!(matches!(&fields[field], Node::Const(default)
        if default.value.as_lit().and_then(|lit| lit.as_integer()) == Some(0.into())));
    assert_eq!(function, "Entry.initial");
    assert!(matches!(args.as_slice(), [Node::Const(base)]
        if base.value.as_lit().and_then(|lit| lit.as_integer()) == Some(2.into())));
    let Node::InvokeObject { args, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected entry to call the injected service");
    };
    assert!(matches!(args.as_slice(), [
        Node::AssemblyReference { identity: injected, nominal: target, .. }
    ] if injected == identity && target == nominal));
}

#[test]
fn startup_constructor_configuration_uses_the_injected_identity() {
    let lowered = lower_assembled(
        "class Service {
             private final int units;
             Service(int units) { this.units = units; }
             int quote(int quantity) { return units + quantity; }
         }
         class Counter {
             private Service service;
             void inject(Service value) { service = value; }
             int run(int quantity) { return service.quote(quantity); }
         }
         class Entry {
             static final Service SERVICE = new Service(2);
             static final Counter INSTANCE = new Counter();
             static { INSTANCE.inject(SERVICE); }
         }",
        "src/Entry.java#Entry.INSTANCE.run",
    );
    let [check] = lowered.context.startup_checks.as_slice() else {
        panic!("expected one constructor configuration before entry");
    };
    let Node::Action { steps, .. } = &lowered.functions[check].body else {
        panic!("expected executable startup actions");
    };
    let [Action::Discard {
        value:
            Node::AssemblyReference {
                identity,
                nominal,
                fields,
            },
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected the constructor's field layout on the assembled dependency");
    };
    assert_eq!(identity, "Entry.SERVICE");
    assert_eq!(nominal, "Service");
    assert!(matches!(&fields["units"], Node::Const(value)
        if value.value.as_lit().and_then(|lit| lit.as_integer()) == Some(2.into())));
    let Node::InvokeObject { args, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected entry to call the injected service");
    };
    assert!(
        matches!(args.as_slice(), [Node::AssemblyReference { identity: injected, .. }, Node::Var { .. }]
        if injected == identity)
    );
}

#[test]
fn receiver_startup_checks_keep_their_guards_in_a_separate_pre_entry_graph() {
    let lowered = lower_assembled(
        r#"class Step {
             static {
                 int minimum = 0;
                 int maximum = 100;
                 if (minimum > maximum) throw new IllegalStateException("step");
             }
             int advance(int value) { return value + 2; }
         }
         class Counter {
             private Step step;
             void setStep(Step configured) { this.step = configured; }
             int add(int value) { return step.advance(value); }
         }
         class Entry {
             static final Step FIRST = new Step();
             static final Step SECOND = new Step();
             static final Counter INSTANCE = new Counter();
             static { INSTANCE.setStep(SECOND); }
             static {
                 int minimum = 0;
                 int maximum = 100;
                 if (minimum > maximum) throw new IllegalStateException("entry");
             }
         }"#,
        "src/Entry.java#Entry.INSTANCE.add",
    );
    let [dependency, host] = lowered.context.startup_checks.as_slice() else {
        panic!("expected one startup check per class");
    };
    assert!(dependency.starts_with("Step:"));
    assert!(host.starts_with("Entry:"));
    for key in [dependency, host] {
        let function = &lowered.functions[key];
        assert!(function.params.is_empty());
        assert_eq!(function.returns, "unit");
        let Node::Action { steps, .. } = &function.body else {
            panic!("expected the static initializer operations");
        };
        let [Action::Let { name: first, .. }, Action::Let { name: second, .. }, Action::Branch { condition, yes, no }, Action::Return { .. }] =
            steps.as_slice()
        else {
            panic!("expected both local acquisitions before the startup guard");
        };
        assert!(matches!(condition, Node::Gt { left, right }
            if matches!(left.as_ref(), Node::Var { name } if name == first)
                && matches!(right.as_ref(), Node::Var { name } if name == second)));
        assert!(
            matches!(yes.as_slice(), [Action::Throw { class, payload: Some(_) }]
            if class == "java.lang.IllegalStateException")
        );
        assert!(no.is_empty());
    }
    assert_eq!(lowered.context.parameters.len(), 1);
    assert_eq!(lowered.context.parameters["value"].position, 0);
    assert!(matches!(
        lowered.functions[&lowered.entry].body,
        Node::InvokeObject { .. }
    ));
}

#[test]
fn record_array_count_preserves_public_fields_and_binds_scalar_columns() {
    let lowered = lower("import normalizer.intrinsics.N;
        class Ticket { int number; }
        class Review { int id; @N.Nullable Ticket ticket; Object payload; @N.Nullable String label; }
        class Entry {
            static int run(Review[] reviews) {
                int total;
                /* @normalizer-ir total = count from reviews as review */
                return total;
            }
        }");
    let fields = &lowered.context.types["Review"].fields;
    assert_eq!(fields["ticket"], "Ticket?");
    assert_eq!(fields["payload"], "unknown");
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source count and return");
    };
    let layout = steps.iter().find_map(|action| match action {
        Action::CheckedRelation { source_layout, .. } => source_layout.as_deref(),
        _ => None,
    }).expect("expected the checked row layout");
    assert!(layout.fields.keys().map(String::as_str).eq(["id", "label"]));
    assert!(layout.nullable_text.contains("label"));
}

#[test]
fn record_array_field_hands_off_the_actual_subscript_call() {
    let graph = lower("class Row { int score; }
        class Entry {
            static int run(Row[] rows, int offset) { return rows[index(offset)].score; }
            static int index(int offset) { return offset + 1; }
        }");
    let Node::RecordArrayField { array, index, field, returns } = &graph.functions[&graph.entry].body else {
        panic!("expected an ordered field read on the original array");
    };
    assert_eq!(field, "score");
    assert_eq!(*returns, normalizer_ir::executable::ValueType::Integer);
    assert!(matches!(array.as_ref(), Node::Var { name } if name == "rows"));
    assert!(matches!(index.as_ref(), Node::Invoke { function, args }
        if function.ends_with(".index")
            && matches!(args.as_slice(), [Node::Var { name }] if name == "offset")));
}

#[test]
fn array_iteration_hands_off_the_selected_array_and_the_actual_body() {
    let entry = lower("class Entry {
        static int run(boolean priority) {
            int[] debits = priority ? new int[] {4, 2} : new int[] {1};
            int stock = 10;
            for (int debit : debits) stock -= debit;
            return stock;
        }
    }");
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected source actions");
    };
    let Action::ForEachIntegerArray { array: Node::Var { name }, item, body } = &steps[2] else {
        panic!("expected iteration over the acquired local");
    };
    assert_eq!((name.as_str(), item.as_str()), ("debits", "debit"));
    assert!(matches!(body.as_slice(),
        [Action::AssignLocal { name, value: Node::Sub { left, right } }]
            if name == "stock" && matches!(left.as_ref(), Node::Var { name } if name == "stock")
                && matches!(right.as_ref(), Node::Var { name } if name == item)
    ));
}

#[test]
fn nested_sum_hands_off_inner_bindings_before_their_uses() {
    use normalizer_ir::local::relation::{Clause, Operation, Scalar};

    let entry = lower("class Entry { static int run(int[][] batches) {
        int total;
        /* @normalizer-ir total = sum from batches as row
           yield sum from row as row let net = row - 2 where net > 0 yield net */
        return total;
    } }");
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected the source query and return");
    };
    let query = steps.iter().find_map(|action| match action {
        Action::CheckedRelation { query, .. } => Some(query),
        _ => None,
    }).expect("expected the checked matrix query");
    let Operation::NestedSum { alias, clauses, value } = &query.operation else {
        panic!("expected the inner sum over the current outer row");
    };
    assert_eq!(query.source, "batches");
    assert_eq!((query.alias.as_str(), alias.as_str()), ("row", "row"));
    assert!(matches!(clauses.as_slice(), [Clause::Let(name, _), Clause::Where(_)] if name == "net"));
    assert!(matches!(value, Scalar::Path(path) if path == &["net"]));
}

#[test]
fn a_local_integer_matrix_hands_off_ordered_rows_and_outer_filter() {
    use normalizer_ir::local::relation::{Clause, Operation, Scalar};

    let entry = lower("class Entry {
        static int run(int[] first, int[] second, boolean enabled) {
            int[][] matrix = new int[][] { first, second, first };
            int total;
            /* @normalizer-ir total = sum from matrix as group where enabled
               yield sum from group as value yield value */
            return total;
        }
    }");
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected local matrix assembly, sum, and return");
    };
    assert!(matches!(steps.first(), Some(Action::Let { name, value: Node::NewIntegerMatrix { rows } })
        if name == "matrix" && matches!(rows.as_slice(),
            [Node::Var { name: first }, Node::Var { name: second }, Node::Var { name: again }]
            if first == "first" && second == "second" && again == "first")));
    assert!(steps.iter().any(|step| matches!(step, Action::CheckedRelation { query, .. }
        if query.source == "matrix"
            && matches!(query.clauses.as_slice(), [Clause::Where(Scalar::Path(path))] if path == &["enabled"])
            && matches!(query.operation, Operation::NestedSum { .. }))));
}

#[test]
fn record_text_array_length_uses_the_explicit_accessor() {
    let graph = lower("record Manifest(String[] codes) {
        public java.lang.String[] codes() { return codes; }
    }
    class Entry {
        static int run() {
            String[] codes = new String[] { \"live\", null };
            return new Manifest(codes).codes().length;
        }
    }");
    let Node::Action { steps, .. } = &graph.functions[&graph.entry].body else {
        panic!("expected array construction followed by the length read");
    };
    let [
        Action::Let { name, value: Node::NewTextArray { values } },
        Action::Return { value: Node::ArrayLength { array } },
    ] = steps.as_slice() else {
        panic!("expected the array to be constructed before invoking its record accessor");
    };
    assert_eq!(name, "codes");
    assert_eq!(values.len(), 2);
    let Node::InvokeObject { function, args } = array.as_ref() else {
        panic!("the length must be taken from the explicit accessor result");
    };
    assert!(matches!(args.as_slice(), [Node::ConstructRecord { .. }]));
    assert!(matches!(graph.functions[function].body, Node::ObjectField { ref field, .. } if field == "codes"));
}

#[test]
fn matrix_argument_reaches_the_helpers_checked_query() {
    use normalizer_ir::local::relation::Operation;

    let entry = lower("class Entry {
        static int run(int[][] incoming) { return total(incoming); }
        static int total(int[][] rows) {
            int count;
            /* @normalizer-ir count = sum from rows as row yield sum from row as item yield item */
            return count;
        }
    }");
    let Node::Invoke { function, args } = &entry.functions[&entry.entry].body else {
        panic!("expected the source helper call");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "incoming"));
    let Node::Action { steps, .. } = &entry.functions[function].body else {
        panic!("expected query actions inside the helper");
    };
    assert!(steps.iter().any(|step| matches!(step, Action::CheckedRelation { query, .. }
        if query.source == "rows" && matches!(query.operation, Operation::NestedSum { .. }))));
}

#[test]
fn inferred_integral_loop_variable_uses_the_acquired_array() {
    let entry = lower("class Entry {
        static int run(char[] codes) {
            int total = 0;
            for (var code : codes) total += code;
            return total;
        }
    }");
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected the source accumulation");
    };
    assert!(matches!(&steps[1],
        Action::AssignLocal { name, value: Node::SumAcquiredIntegerArray { array, initial, offset: 0 } }
            if name == "total" && matches!(array.as_ref(), Node::Var { name } if name == "codes")
                && matches!(initial.as_ref(), Node::Var { name } if name == "total")
    ));
}

#[test]
fn integer_and_decimal_state_keep_their_own_execution_domains() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
        class Entry {
            @N.EntryState int count;
            @N.EntryState double value;
            Entry(double start) { this.value = start; }
            double read() { return value; }
        }
        class Beans { static final Entry ENTRY = new Entry(7L); }",
        "src/Entry.java#Beans.ENTRY.read",
    );
    let state = &entry.context.environment;
    assert_eq!(state["count"].ty.as_deref(), Some("number"));
    assert_eq!(state["value"].ty.as_deref(), Some("number"));
    assert!(!state["count"].exact_decimal);
    assert!(state["value"].exact_decimal);
    assert!(matches!(
        &entry.functions[&entry.entry].body,
        Node::ReadState { path } if path == &["value"]
    ));
}

#[test]
fn entry_state_root_assignment_keeps_the_parameter_reference_and_later_read() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
        class Holder { int value; }
        class Entry {
            @N.EntryState Holder holder;
            int run(Holder input) {
                holder = input;
                return holder.value;
            }
        }
        class Beans { static final Entry ENTRY = new Entry(); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    assert_eq!(entry.context.environment["holder"].ty.as_deref(), Some("Holder"));
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected the state write before the field read");
    };
    let [Action::WriteState { target, value: Node::Var { name } },
        Action::Return { value: Node::ObjectField { object, field, .. } }] = steps.as_slice() else {
        panic!("expected to store the reference and read from the updated root, found {steps:?}");
    };
    assert_eq!(target, &["holder"]);
    assert_eq!(name, "input");
    assert_eq!(field, "value");
    assert!(matches!(object.as_ref(), Node::ReadState { path } if path == &["holder"]));
}

#[test]
fn statically_assembled_long_array_length_reads_the_entry_snapshot() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
         class Entry {
             @N.EntryState long[] values;
             int length() { return values.length; }
         }
         class Beans {
             static final Entry ENTRY = new Entry();
             static { ENTRY.values = new long[2]; }
         }",
        "src/Entry.java#Beans.ENTRY.length",
    );
    assert_eq!(entry.context.environment["values"].ty.as_deref(), Some("number[]"));
    assert!(matches!(&entry.functions[&entry.entry].body, Node::ArrayLength { array }
        if matches!(array.as_ref(), Node::ReadState { path } if path == &["values"])));
}

#[test]
fn entry_graph_carries_only_referenced_ports_including_calls_behind_a_literal_guard() {
    let source = "import normalizer.intrinsics.N;
        class Entry {
            @N.External private final Client client;
            Entry(Client client) { this.client = client; }
            int local() { return 7; }
            int conditional() { return false ? client.read() : 7; }
        }
        class Client { native int read(); }
        class Beans { static final Entry ENTRY = new Entry(new Client()); }";
    let local = lower_assembled(source, "src/Entry.java#Beans.ENTRY.local");
    assert!(local.ports.is_empty());
    let conditional = lower_assembled(source, "src/Entry.java#Beans.ENTRY.conditional");
    assert_eq!(conditional.ports.keys().collect::<Vec<_>>(), ["Entry.client.read"]);
}

#[test]
fn receipt_fields_and_visible_source_helpers_have_separate_contracts() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
        class Profile {
            int score;
            int getScore() { return score; }
            static int addOne(int value) { return value + 1; }
        }
        class Entry {
            @N.External private final Client client;
            Entry(Client client) { this.client = client; }
            int run() { Profile p = client.read(); return Profile.addOne(p.getScore()); }
        }
        class Client { native Profile read(); }
        class Beans { static final Entry ENTRY = new Entry(new Client()); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    let ty = entry.ports["Entry.client.read"].returns.resolve().unwrap();
    let normalizer_ir::executable::ValueType::Record(fields) = ty else { panic!("expected receipt fields") };
    assert_eq!(fields.keys().collect::<Vec<_>>(), ["score"]);
    assert!(entry.functions.contains_key("Profile.addOne"));
}

#[test]
fn immutable_request_passes_the_acquired_object_and_its_instance_field_contract() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
        class Metadata {}
        class Packet { static final Metadata META = new Metadata(); final int units; Packet(int units) { this.units = units; } }
        class Entry {
            @N.External private final Port port;
            Entry(Port port) { this.port = port; }
            int run(Packet packet) { return port.send(packet); }
        }
        class Port { native int send(Packet packet); }
        class Beans { static final Entry ENTRY = new Entry(new Port()); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    let parameter = &entry.ports["Entry.port.send"].params[0];
    let normalizer_ir::executable::ValueType::Record(fields) = parameter.typ.resolve().unwrap() else {
        panic!("expected a record argument")
    };
    assert_eq!(fields.keys().collect::<Vec<_>>(), ["units"]);
    let Node::ExternalCall { endpoint, args, record_arguments, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected an external call")
    };
    assert_eq!(endpoint, "src/Entry.java#Beans.ENTRY.port.send");
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "packet"));
    assert!(matches!(record_arguments.get(&0), Some(normalizer_ir::carrier::RecordSnapshot::Nominal(owner)) if owner == "Packet"));
}

#[test]
fn protected_and_cleanup_updates_remain_in_their_own_regions() {
    let entry = lower("class Entry {
        static int run(int units) {
            try { units++; } finally { units--; }
            return units;
        }
    }");
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected an unwind followed by the return")
    };
    let [Action::Unwind { protected, cleanup }, Action::Return { value: Node::Var { name } }] = steps.as_slice() else {
        panic!("expected both source suites and the following return")
    };
    assert_eq!(name, "units");
    for (suite, expected_delta) in [(protected, 1), (cleanup, -1)] {
        assert!(matches!(suite.as_slice(),
            [Action::Discard { value: Node::UpdateIntegerLocal { name, delta, .. } }]
            if name == "units" && *delta == expected_delta));
    }
}

#[test]
fn request_projection_keeps_the_acquired_receiver_and_the_actual_field() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
        interface Quantity { int units(); }
        class Packet implements Quantity {
            private final int stock;
            Packet(int stock) { this.stock = stock; }
            public int units() { return stock; }
        }
        class Entry {
            @N.External private final Port port;
            Entry(Port port) { this.port = port; }
            int run(int units) { Quantity q = new Packet(units); return port.send(q); }
        }
        class Port { native int send(Quantity request); }
        class Beans { static final Entry ENTRY = new Entry(new Port()); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected construction and call")
    };
    let [Action::Let { name, .. }, Action::Return { value: Node::ExternalCall { args, record_arguments, .. } }] = steps.as_slice() else {
        panic!("expected one acquired argument")
    };
    assert!(matches!(args.as_slice(), [Node::Var { name: value }] if value == name));
    let normalizer_ir::carrier::RecordSnapshot::Projected(owners) = &record_arguments[&0] else {
        panic!("expected a source-proved projection")
    };
    assert_eq!(owners["Packet"]["units"], "stock");
}

#[test]
fn receipt_method_takes_the_acquired_record_before_its_arguments() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
        class Profile {
            int score;
            long adjusted(int bonus) { return (long) score + bonus; }
        }
        class Entry {
            @N.External private final Client client;
            Entry(Client client) { this.client = client; }
            long run() { Profile p = client.read(); return p.adjusted(5); }
        }
        class Client { native Profile read(); }
        class Beans { static final Entry ENTRY = new Entry(new Client()); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else { panic!("expected ordered source statements") };
    let [Action::Let { name, value: Node::ExternalCall { .. } }, Action::Return { value: Node::Invoke { function, args } }] =
        steps.as_slice() else { panic!("expected one receipt and its source method") };
    assert!(matches!(&args[..], [Node::Var {name: receiver}, Node::Const(_)] if receiver == name));
    let callee = &entry.functions[function];
    assert_eq!(callee.params[0].name, "this");
    assert_eq!(callee.params[0].typ, "record<score:number>");
    assert_eq!(callee.params[1].name, "bonus");
}

#[test]
fn missing_source_root_reports_its_path_at_the_public_java_handoff() {
    let root = std::env::temp_dir().join(format!("normalizer-java-missing-root-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let project = Project(root);
    let missing = project.0.join("missing");
    let Err(error) = java_frontend::lower(&missing, "src/HelloWorld.java#HelloWorld.addOne") else {
        panic!("a missing source root produced IR");
    };
    assert!(
        error.starts_with(&format!("[SOURCE-WALK-FAILED] {}:", missing.display())),
        "{error}"
    );
}

#[test]
fn a_zero_significand_with_a_large_exponent_retains_its_decimal_ir_type() {
    use normalizer_ir::executable::ValueType;

    let entry = lower("class Entry { static double run() { return 0.0e3000000000; } }");
    let Node::Const(value) = &entry.functions[&entry.entry].body else {
        panic!("expected the exact source literal");
    };
    assert_eq!(value.ty, ValueType::Decimal);
    assert_eq!(value.value.as_lit().unwrap().as_integer().unwrap(), 0.into());
}

#[test]
fn literal_condition_preserves_both_arms_and_the_unavailable_call() {
    let lowered = lower(
        "class Entry {
            static native int read();
            static int run() { return false ? read() : 7; }
        }",
    );
    let Node::If {
        cond,
        then,
        otherwise,
    } = &lowered.functions[&lowered.entry].body
    else {
        panic!("Java compiler folded the source conditional before handoff");
    };
    assert!(matches!(cond.as_ref(), Node::Const(c) if c.value.as_bool() == Some(false)));
    assert!(
        matches!(then.as_ref(), Node::UnavailableCall { location, target, operands, .. }
        if location.contains("Entry.run") && target == "Entry.read" && operands.is_empty())
    );
    assert!(
        matches!(otherwise.as_ref(), Node::Const(c) if c.value.as_lit().unwrap().as_integer().unwrap().to_string() == "7")
    );
}

#[test]
fn text_compound_field_acquires_the_computed_receiver_once_before_the_operand() {
    let lowered = lower(
        r#"class Label { String text; }
         class Entry {
            static Label pick(Label label) { return label; }
            static String suffix() { return "!"; }
            static int run() {
                Label label = new Label();
                pick(label).text += suffix();
                return 1;
            }
         }"#,
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original local and the compound field operation");
    };
    let [Action::Let { .. }, Action::Scope { body }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected the compound field scope: {steps:?}");
    };
    let [Action::Let { name, value: Node::Invoke { function, args } },
         Action::StoreObjectField { object, field, value: Node::TextConcatDisplayingNull { left, right } }]
         = body.as_slice() else {
        panic!("expected one acquisition and the matching field store: {body:?}");
    };
    assert_eq!(function, "Entry.pick");
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "label"));
    assert_eq!(field, "text");
    assert!(matches!(object, Node::Var { name: stored } if stored == name));
    assert!(matches!(left.as_ref(), Node::ObjectField { object, field, .. }
        if field == "text" && matches!(object.as_ref(), Node::Var { name: read } if read == name)));
    assert!(matches!(right.as_ref(), Node::Invoke { function, args }
        if function == "Entry.suffix" && args.is_empty()));
}

#[test]
fn integral_decimal_compound_field_keeps_the_receiver_read_and_store() {
    let lowered = lower(
        "class Box { int count; }
         class Entry {
             static Box pick(Box box) { return box; }
             static int run() {
                 Box box = new Box();
                 pick(box).count += 2.0;
                 return box.count;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the compound field operation");
    };
    let [Action::Let { .. }, Action::Scope { body }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected one compound field scope");
    };
    let [
        Action::Let { name, value: Node::Invoke { function, .. } },
        Action::StoreObjectField { object, field, value: Node::Add { left, right } },
    ] = body.as_slice() else {
        panic!("expected receiver acquisition followed by an addition and a store");
    };
    assert_eq!(function, "Entry.pick");
    assert_eq!(field, "count");
    assert!(matches!(object, Node::Var { name: stored } if stored == name));
    assert!(matches!(
        left.as_ref(),
        Node::ObjectField { object, field, .. }
            if field == "count" && matches!(object.as_ref(), Node::Var { name: read } if read == name)
    ));
    assert!(matches!(
        right.as_ref(),
        Node::Const(value)
            if value.value.as_lit().and_then(|lit| lit.as_integer()) == Some(2.into())
    ));
}

#[test]
fn a_low_bit_mask_acquires_its_operand_once_for_the_positive_residue() {
    let lowered = lower(
        "class Entry {
             static int select(int input) { return input; }
             static int run(int input) { return select(input) & 7; }
         }",
    );
    let Node::LetValue { name, initializer, body, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the mask must bind the acquired remainder");
    };
    let Node::IntegerQuotient { left, right, remainder: true, .. } = initializer.as_ref() else {
        panic!("the mask must use the existing signed remainder");
    };
    assert!(matches!(left.as_ref(), Node::Invoke { function, .. } if function == "Entry.select"));
    assert!(matches!(right.as_ref(), Node::Const(constant)
        if constant.value.as_lit().and_then(|lit| lit.as_integer()) == Some(8.into())));
    let Node::If { cond, then, otherwise } = body.as_ref() else {
        panic!("the positive residue must keep its sign correction");
    };
    let is_remainder = |node: &Node| matches!(node, Node::Var { name: used } if used == name);
    assert!(matches!(cond.as_ref(), Node::Lt { left, .. } if is_remainder(left)));
    assert!(matches!(then.as_ref(), Node::Add { left, .. } if is_remainder(left)));
    assert!(is_remainder(otherwise));
}

#[test]
fn signed_word_literals_retain_their_operators_and_width_in_ir() {
    use normalizer_ir::carrier::{SignedShift, WordWidth};

    let lowered = lower(
        "class Entry {
            static long run(boolean selected) {
                return selected ? (-9L >> 65) : (~(3L << 34));
            }
         }",
    );
    let Node::If { cond, then, otherwise } = &lowered.functions[&lowered.entry].body else {
        panic!("expected both original conditional arms");
    };
    assert!(matches!(cond.as_ref(), Node::Var { name } if name == "selected"));
    assert!(matches!(then.as_ref(), Node::WordShift {
        width: WordWidth::Int64, operator: SignedShift::Right, value, distance,
    } if matches!(value.as_ref(), Node::Neg { .. }) && matches!(distance.as_ref(), Node::Const(_))));
    assert!(matches!(otherwise.as_ref(), Node::WordComplement {
        width: WordWidth::Int64, value,
    } if matches!(value.as_ref(), Node::WordShift {
        width: WordWidth::Int64, operator: SignedShift::Left, value, distance,
    } if matches!(value.as_ref(), Node::Const(_)) && matches!(distance.as_ref(), Node::Const(_)))));
}

#[test]
fn generic_identity_preserves_the_reference_acquired_by_its_source_argument() {
    let lowered = lower(
        "class Charge {
             final int units;
             Charge(int units) { this.units = units; }
         }
         class Entry {
             private static <String> String retain(String source) { return source; }
             static int run(int units) {
                 Charge charge = retain(new Charge(units));
                 return charge.units;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a local binding and a field read");
    };
    let [Action::Let {
        name,
        value:
            Node::InvokeArguments {
                function,
                arguments,
                defaults,
            },
    }, Action::Return {
        value: Node::ObjectField { object, field, .. },
    }] = steps.as_slice()
    else {
        panic!("expected the source call to precede the field read");
    };
    assert!(defaults.is_empty());
    assert!(matches!(arguments.as_slice(), [
        CallPart::Value { value: Node::Construct { nominal, args, .. } }
    ] if nominal == "Charge" && matches!(args.as_slice(), [Node::Var { name }] if name == "units")));
    let callee = &lowered.functions[function];
    assert_eq!(callee.params[0].typ, "ref?");
    assert_eq!(callee.returns, "ref?");
    assert!(matches!(&callee.body, Node::Var { name } if name == "source"));
    assert!(matches!(object.as_ref(), Node::Var { name: acquired } if acquired == name));
    assert_eq!(field, "units");
}

#[test]
fn generic_constructor_keeps_even_unused_arguments_once_in_source_order() {
    let lowered = lower(
        "class Pair<T> {
            final T first;
            final T second;
            final T audit;
            Pair(T a, T b) { this.first = a; this.second = a; this.audit = a; }
        }
        class Entry {
            static native String first();
            static native String second();
            static String run() {
                Pair<String> p = new Pair<String>(first(), second());
                return p.second;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("constructor acquisition disappeared from Java IR");
    };
    let [Action::Let {
        value:
            Node::ConstructRecord {
                arguments,
                field_arguments,
                ..
            },
        ..
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected object construction and return in Java IR");
    };
    let targets = arguments
        .iter()
        .map(|operand| match operand {
            Node::UnavailableCall { target, .. } => target.as_str(),
            _ => panic!("constructor argument was replaced: {operand:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(targets, ["Entry.first", "Entry.second"]);
    assert_eq!(
        field_arguments,
        &[("first".into(), 0), ("second".into(), 0), ("audit".into(), 0)]
    );
}

#[test]
fn generic_constructor_selects_a_field_after_acquiring_both_arguments() {
    let lowered = lower(
        "class Choice<T> {
             final T selected;
             final T fallback;
             Choice(T preferred, T fallback) {
                 this.selected = null == preferred ? fallback : preferred;
                 this.fallback = fallback;
             }
         }
         class Entry {
             static String alternate() { return \"regular\"; }
             static String run(boolean priority) {
                 Choice<String> choice = new Choice<String>(priority ? \"express\" : null, alternate());
                 return choice.selected + choice.fallback;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the constructed product to be bound before its fields are read");
    };
    let Action::Let {
        value:
            Node::LetValue {
                name: preferred,
                initializer,
                body,
                ..
            },
        ..
    } = &steps[0]
    else {
        panic!("expected the first constructor argument to be acquired");
    };
    assert!(matches!(initializer.as_ref(), Node::If { .. }));
    let Node::LetValue {
        name: fallback,
        initializer,
        body,
        ..
    } = body.as_ref()
    else {
        panic!("expected the second constructor argument to be acquired before field selection");
    };
    assert!(
        matches!(initializer.as_ref(), Node::Invoke { function, .. } if function == "Entry.alternate")
    );
    let Node::ConstructRecord {
        arguments,
        field_arguments,
        ..
    } = body.as_ref()
    else {
        panic!("expected both fields on the newly constructed object");
    };
    assert_eq!(
        field_arguments,
        &[("selected".into(), 0), ("fallback".into(), 1)]
    );
    assert!(
        matches!(arguments.as_slice(), [Node::If { cond, then, otherwise }, Node::Var { name }]
        if matches!(cond.as_ref(), Node::TextNullTest { value, different: false }
            if matches!(value.as_ref(), Node::Var { name } if name == preferred))
            && matches!(then.as_ref(), Node::Var { name } if name == fallback)
            && matches!(otherwise.as_ref(), Node::Var { name } if name == preferred)
            && name == fallback)
    );
}

#[test]
fn generic_product_field_reads_respect_each_instantiated_reference_type() {
    let lowered = lower(
        "class String {}
         class Box<T> {
             final T value;
             Box(T value) { this.value = value; }
             boolean empty() { return value == null; }
         }
         class Entry {
             static boolean run() {
                 Box<java.lang.String> text = new Box<>(\"text\");
                 Box<String> local = new Box<>(new String());
                 return text.empty() || local.empty();
             }
         }",
    );
    assert!(lowered.functions.values().any(|function| {
        matches!(&function.body, Node::TextNullTest { value, .. } if
            matches!(value.as_ref(), Node::ObjectField { returns: normalizer_ir::executable::ValueType::Text, .. }))
    }));
    assert!(lowered.functions.values().any(|function| {
        matches!(&function.body, Node::LocalReferenceEqual { left, .. } if
            matches!(left.as_ref(), Node::ObjectField { returns: normalizer_ir::executable::ValueType::Ref, .. }))
    }));
}

#[test]
fn a_generic_product_runs_its_implicit_super_constructor_on_the_same_receiver() {
    let lowered = lower(
        r#"class Base {
               int revision;
               Base() { revision = 11; }
           }
           class Product<T> extends Base {
               final T label;
               Product(T label) { this.label = label; }
           }
           class Entry {
               static int run() { return new Product<String>("sample").revision; }
           }"#,
    );
    let Node::ObjectField { object, field, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a read of the inherited field");
    };
    assert_eq!(field, "revision");
    let Node::Construct {
        initializer,
        fields,
        ..
    } = object.as_ref()
    else {
        panic!("expected construction to retain the superclass invocation");
    };
    assert!(fields.contains_key("revision") && fields.contains_key("label"));
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected executable constructor steps");
    };
    let [Action::Discard {
        value: Node::InvokeObject { function, args },
    }, Action::StoreObjectField {
        object: Node::Var { name },
        field,
        ..
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected superclass invocation before the child field store: {steps:?}");
    };
    assert_eq!(function, "owned:Product:Base.Base");
    assert_eq!((name.as_str(), field.as_str()), ("this", "label"));
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "this"));
}

#[test]
fn a_generic_product_initializes_its_static_integer_on_first_allocation() {
    let source = r#"class Product<T> {
                      static int revision;
                      static { revision = 2 + 3; }
                      final T label;
                      final int amount;
                      Product(T label, int amount) { this.label = label; this.amount = amount; }
                  }
                  class Entry {
                      static int unused(int amount) { return amount; }
                      static int run(int amount) { return new Product<String>("name", amount).amount; }
                  }"#;
    let unused = lower_at(source, "src/Entry.java#Entry.unused").unwrap();
    assert_eq!(unused.functions.len(), 1);
    let used = lower(source);
    let Node::ObjectField { object, .. } = &used.functions[&used.entry].body else {
        panic!("expected the original product field read");
    };
    let Node::InitializeOnce { key, body, .. } = object.as_ref() else {
        panic!("expected first-use initialization before product allocation");
    };
    let Node::ConstructRecord {
        field_arguments, ..
    } = body.as_ref()
    else {
        panic!("expected the specialized instance layout");
    };
    assert_eq!(
        field_arguments,
        &[("label".into(), 0), ("amount".into(), 1)]
    );
    let Node::Action { steps, .. } = &used.functions[key].body else {
        panic!("expected executable startup");
    };
    let [Action::Catch { body, .. }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected class initializer and its failure handler");
    };
    let [Action::Scope { body }] = body.as_slice() else {
        panic!("expected the initializer's own scope");
    };
    assert!(matches!(body.as_slice(),
        [Action::InitializeStaticField { owner, field, value: Node::Add { .. } }]
        if owner == "Product" && field == "revision"));
}

#[test]
fn generic_product_store_uses_the_alias_and_preserves_the_other_field() {
    let lowered = lower(
        r#"class Pair<X, Y> {
               X first;
               final Y second;
               Pair(X first, Y second) { this.first = first; this.second = second; }
           }
           class Entry {
               static String run() {
                   Pair<String, String> pair = new Pair<>("left", "right");
                   Pair<String, String> alias = pair;
                   alias.first = "changed";
                   return pair.first + pair.second;
               }
           }"#,
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original sequence of actions");
    };
    let [Action::Let {
        name: pair,
        value: Node::ConstructRecord { .. },
    }, Action::Let {
        name: alias,
        value: Node::Var { name: alias_source },
    }, Action::StoreObjectField {
        object: Node::Var { name: receiver },
        field,
        value: Node::Const(_),
    }, Action::Return {
        value: Node::TextConcatDisplayingNull { left, right },
    }] = steps.as_slice()
    else {
        panic!(
            "expected a store through the original alias before the ordered field reads: {steps:?}"
        );
    };
    assert_eq!(alias_source, pair);
    assert_eq!(receiver, alias);
    assert_eq!(field, "first");
    for (field, operand) in [("first", left), ("second", right)] {
        assert!(
            matches!(operand.as_ref(), Node::ObjectField { object, field: read, .. }
            if read == field && matches!(object.as_ref(), Node::Var { name } if name == pair))
        );
    }
}

#[test]
fn generic_product_default_dispatch_reads_the_same_receiver_and_proves_its_text_argument() {
    let lowered = lower(
        r#"interface Routed {
               default String decorate(java.lang.String text) { return "base/" + text; }
           }
           interface Express extends Routed {
               default String decorate(java.lang.String text) { return "express/" + text; }
               default String decorate(int id) { return "order/" + id; }
           }
           class Label<T> implements Express {
               final T text;
               Label(T text) { this.text = text; }
           }
           class Entry {
               static String run(boolean priority) {
                   Label<String> label = new Label<>(priority ? "fast" : "regular");
                   return label.decorate(label.text);
               }
           }"#,
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the local construction before the return");
    };
    let [Action::Let {
        name,
        value: Node::ConstructRecord { .. },
    }, Action::Return {
        value: Node::InvokeObject { function, args },
    }] = steps.as_slice()
    else {
        panic!("expected the default call on the constructed object: {steps:?}");
    };
    assert_eq!(function, "owned:Label:Express.decorate@0");
    let [Node::Var { name: receiver }, Node::AssertPresentText { value }] = args.as_slice() else {
        panic!("expected the original receiver and its checked text argument: {args:?}");
    };
    assert_eq!(receiver, name);
    assert!(
        matches!(value.as_ref(), Node::ObjectField { field, object, .. }
        if field == "text" && matches!(object.as_ref(), Node::Var { name: field_owner } if field_owner == name))
    );
}

#[test]
fn generic_product_construction_preserves_the_integral_slot_and_its_actual() {
    for arguments in ["<String>", "<>"] {
        let source = format!("class Label<T> {{
            final T text;
            final int revision;
            Label(T text, int revision) {{ this.text = text; this.revision = revision; }}
         }}
         class Entry {{
            static int run(String text, int revision) {{
                Label<String> label = new Label{arguments}(text, revision);
                return label.revision;
            }}
         }}");
        let lowered = lower(&source);
        let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
            panic!("expected the original construction before the field read");
        };
        let [Action::Let { value: Node::ConstructRecord { arguments, field_arguments, .. }, .. },
             Action::Return { value: Node::ObjectField { field, returns, .. } }] = steps.as_slice()
        else {
            panic!("expected ordered constructor acquisition and a typed field read");
        };
        assert!(matches!(arguments.as_slice(), [Node::Var { name: text }, Node::Var { name: revision }]
            if text == "text" && revision == "revision"));
        assert_eq!(field_arguments, &[("text".into(), 0), ("revision".into(), 1)]);
        assert_eq!(field, "revision");
        assert_eq!(*returns, normalizer_ir::executable::ValueType::Integer);
        let wrong_width = source.replace("(text, revision)", "(text, 3L)");
        let Err(error) = lower_at(&wrong_width, "src/Entry.java#Entry.run") else {
            panic!("constructor invocation must reject narrowing a long actual to int");
        };
        assert!(error.contains("cannot implicitly narrow a long expression"), "{error}");
    }
}

#[test]
fn generated_generic_record_accessor_reads_the_constructed_component() {
    let lowered = lower(
        "record Caption<T>(T text) {
            Caption(T text) { this.text = text; }
         }
         class Entry {
            static boolean run(String requested) {
                Caption<String> caption = new Caption<String>(requested);
                return caption.text() == null;
            }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the local record construction before the component read");
    };
    let [Action::Let { name, value: Node::ConstructRecord { arguments, field_arguments, .. } },
         Action::Return { value: Node::TextNullTest { value, .. } }] = steps.as_slice()
    else {
        panic!("expected acquisition of the source constructor argument and component");
    };
    assert_eq!(name, "caption");
    assert!(matches!(arguments.as_slice(), [Node::Var { name }] if name == "requested"));
    assert_eq!(field_arguments, &[("text".to_owned(), 0)]);
    assert!(matches!(value.as_ref(), Node::ObjectField { object, field, .. }
        if field == "text" && matches!(object.as_ref(), Node::Var { name } if name == "caption")));
}

#[test]
fn post_test_loop_keeps_its_guard_and_continue_transfer() {
    let lowered = lower(
        "class Entry {
            static int run() {
                int result = 0;
                do { result = 7; continue; } while (false);
                return result;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected executable actions");
    };
    let [Action::Let { .. }, Action::PostTestLoop { body, condition }, Action::Return { .. }] =
        steps.as_slice()
    else {
        panic!("post-test loop must keep its guard");
    };
    assert!(matches!(condition, Node::Const(c) if c.value.as_bool() == Some(false)));
    assert!(matches!(
        body.as_slice(),
        [
            Action::AssignLocal { .. },
            Action::LeaveRegion {
                target: RegionExit::LoopNext
            }
        ]
    ));
}

#[test]
fn an_inherited_field_is_allocated_and_accessed_on_the_child_object() {
    let lowered = lower(
        "class Base { int amount; }
         class Child extends Base {}
         class Entry {
             static int run() {
                 Child child = new Child();
                 child.amount = 7;
                 return child.amount;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected object allocation, write and read");
    };
    let [Action::Let {
        name,
        value:
            Node::NewObject {
                nominal,
                fields,
                initializers,
            },
    }, Action::StoreObjectField {
        object,
        field: written,
        ..
    }, Action::Return {
        value:
            Node::ObjectField {
                object: read,
                field,
                ..
            },
    }] = steps.as_slice()
    else {
        panic!("expected one allocation followed by a field write and return");
    };
    assert_eq!(nominal, "Child");
    assert_eq!(
        fields["amount"]
            .value
            .as_lit()
            .unwrap()
            .as_integer()
            .unwrap()
            .to_string(),
        "0"
    );
    assert!(initializers.is_empty());
    assert_eq!(written, "amount");
    assert_eq!(field, written);
    assert!(matches!(object, Node::Var { name: target } if target == name));
    assert!(matches!(read.as_ref(), Node::Var { name: target } if target == name));
}

#[test]
fn instance_initializer_blocks_stay_between_field_stores_and_the_constructor_body() {
    let lowered = lower(
        "class Fee {
             int amount = 1;
             { int extra = 2; amount = extra; }
             int surcharge = 4;
             { amount += surcharge; }
             Fee(boolean extra) {
                 if (extra) amount += 3;
             }
         }
         class Entry {
             static int run(boolean express) { return new Fee(express).amount; }
         }",
    );
    let Node::ObjectField { object, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a field read on the constructed object");
    };
    let Node::Construct { initializer, .. } = object.as_ref() else {
        panic!("expected an executable constructor");
    };
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected an ordered initializer and constructor body");
    };
    let [Action::StoreObjectField { field: first, .. }, Action::Discard {
        value:
            Node::InvokeObject {
                function: first_block,
                args: first_args,
            },
    }, Action::StoreObjectField { field: second, .. }, Action::Discard {
        value:
            Node::InvokeObject {
                function: second_block,
                args: second_args,
            },
    }, Action::Branch {
        condition, yes, no, ..
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected field initializers interleaved with calls before the constructor branch");
    };
    assert_eq!(first, "amount");
    assert_eq!(second, "surcharge");
    for (function, args) in [(first_block, first_args), (second_block, second_args)] {
        assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "this"));
        let [parameter] = lowered.functions[function].params.as_slice() else {
            panic!("the initializer can only receive the instance");
        };
        assert_eq!(parameter.name, "this");
    }
    let Node::Action {
        steps: first_steps, ..
    } = &lowered.functions[first_block].body
    else {
        panic!("expected the first initializer operations");
    };
    assert!(matches!(first_steps.as_slice(), [
        Action::Let { name: local, value: Node::Const(value) },
        Action::StoreObjectField { field, value: Node::Var { name }, .. },
        Action::Return { .. },
    ] if name == "extra" && name == local && field == "amount"
        && value.value.as_lit().and_then(|lit| lit.as_integer()) == Some(2.into())));
    assert!(matches!(condition, Node::Var { name } if name == "extra"));
    assert!(
        matches!(yes.as_slice(), [Action::StoreObjectField { field, .. }] if field == "amount")
    );
    assert!(no.is_empty());
}

#[test]
fn a_native_decimal_field_widens_the_constructor_store_and_keeps_fractional_arithmetic() {
    use normalizer_ir::{carrier::ExactDecimalOperator, executable::ValueType};

    let lowered = lower(
        "class Rate {
            final double amount;
            Rate(int value) { this.amount = value; }
            double result() { return amount * 0.5; }
         }
         class Entry {
            static double run(int value) { return new Rate(value).result(); }
         }",
    );
    let Node::InvokeObject { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a call on the constructed Rate");
    };
    let [Node::Construct {
        fields,
        initializer,
        args: actuals,
        ..
    }] = args.as_slice()
    else {
        panic!("expected one allocated object carrying the constructor argument");
    };
    assert!(matches!(actuals.as_slice(), [Node::Var { name }] if name == "value"));
    assert_eq!(fields["amount"].ty, ValueType::Decimal);
    assert_eq!(
        fields["amount"]
            .value
            .as_lit()
            .and_then(|lit| lit.as_integer()),
        Some(0.into())
    );
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected executable construction");
    };
    assert!(matches!(steps.as_slice(), [
        Action::StoreObjectField {
            object: Node::Var { name: receiver },
            field,
            value: Node::WidenInteger { value },
        },
        Action::Return { .. },
    ] if receiver == "this" && field == "amount"
        && matches!(value.as_ref(), Node::Var { name } if name == "value")));
    assert!(matches!(&lowered.functions[function].body,
        Node::ExactDecimalBinary { operator: ExactDecimalOperator::Mul, left, right }
        if matches!(left.as_ref(), Node::ObjectField { field, returns: ValueType::Decimal, .. }
            if field == "amount")
            && matches!(right.as_ref(), Node::Const(value) if value.ty == ValueType::Decimal)));
}

#[test]
fn fresh_object_field_initializer_is_an_ir_operation_not_a_folded_default() {
    let lowered = lower(
        "class Boxed { int n = -(-2); }
        class Entry {
            static int run() { Boxed box = new Boxed(); return box.n; }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected object acquisition before the field read");
    };
    let [Action::Let {
        value:
            Node::NewObject {
                fields,
                initializers,
                ..
            },
        ..
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected fresh object and a return");
    };
    assert_eq!(
        fields["n"]
            .value
            .as_lit()
            .unwrap()
            .as_integer()
            .unwrap()
            .to_string(),
        "0"
    );
    let [(field, Node::Neg { value })] = initializers.as_slice() else {
        panic!("expected the field initializer as executable IR");
    };
    assert_eq!(field, "n");
    assert!(matches!(value.as_ref(), Node::Neg { .. }));
}

#[test]
fn nullable_local_retains_the_store_and_ordered_concatenation_in_ir() {
    let lowered = lower(
        r#"import normalizer.intrinsics.N;
        class Entry {
            static String run(boolean show) {
                @N.Nullable String prefix = null;
                if (show) prefix = "X";
                return prefix + "!";
            }
        }"#,
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the local slot and conditional write");
    };
    let [Action::Let {
        name,
        value: Node::Const(init),
    }, Action::Branch {
        condition: Node::Var { name: guard },
        yes,
        no,
    }, Action::Return {
        value: Node::TextConcatDisplayingNull { left, right },
    }] = steps.as_slice()
    else {
        panic!("expected a nullable initialization, branch and ordered concatenation");
    };
    assert_eq!(name, "prefix");
    assert!(init.value.is_null());
    assert_eq!(guard, "show");
    assert!(no.is_empty());
    assert!(
        matches!(yes.as_slice(), [Action::AssignLocal { name, value: Node::Const(_) }] if name == "prefix")
    );
    assert!(matches!(left.as_ref(), Node::Var { name } if name == "prefix"));
    assert!(
        matches!(right.as_ref(), Node::Const(c) if c.value.as_lit().is_some_and(|v| v.text_units() == Some(vec![33])))
    );
}

#[test]
fn an_indexed_conditional_hands_off_the_selected_receiver() {
    let entry = lower("class Entry {
        static int run(boolean priority) {
            int[] express = {4, 12};
            int[] regular = {5};
            return (priority ? express : regular)[1];
        }
    }");
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected the original local arrays");
    };
    let Some(Action::Return { value: Node::ArrayRead { array, .. } }) = steps.last() else {
        panic!("expected one indexed read");
    };
    let Node::If { cond, then, otherwise } = array.as_ref() else {
        panic!("the selected array is the receiver of the read");
    };
    for (node, source) in [(cond, "priority"), (then, "express"), (otherwise, "regular")] {
        assert!(matches!(node.as_ref(), Node::Var { name } if name == source));
    }
}

#[test]
fn short_array_store_and_read_share_the_acquired_array() {
    let entry = lower("class Entry {
        static int run(int slot) {
            short[] counts = {4, 10};
            counts[slot] = 7;
            return counts[slot];
        }
    }");
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected the original allocation, write and read");
    };
    let [Action::Let { name, value: Node::NewIntegerArray { .. } },
        Action::StoreArray { array, index, .. },
        Action::Return { value: Node::ArrayRead { array: receiver, index: subscript, .. } }
    ] = steps.as_slice() else {
        panic!("expected an ordinary indexed write and read");
    };
    assert!(matches!(array, Node::Var { name: target } if target == name));
    assert_eq!(receiver.as_ref(), array);
    assert!(matches!(index, Node::Var { name } if name == "slot"));
    assert_eq!(subscript.as_ref(), index);
}

#[test]
fn discarded_array_increment_acquires_the_array_and_index_once() {
    let lowered = lower(
        "class Entry {
             static int index() { return 0; }
             static int run(int[] values) {
                 values[index()]++;
                 return values.length;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the entry actions");
    };
    let [Action::Scope { body }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected the checked array update before returning");
    };
    let [
        Action::Let { name: array_name, value: Node::Var { name: source } },
        Action::Let { name: index_name, value: Node::Invoke { function, args } },
        Action::StoreArray { array, index, value: Node::Add { left, right }, out_of_bounds },
    ] = body.as_slice() else {
        panic!("expected one array acquisition, one index call, and the write");
    };
    assert_eq!(source, "values");
    assert_eq!(function, "Entry.index");
    assert!(args.is_empty());
    assert!(matches!(array, Node::Var { name } if name == array_name));
    assert!(matches!(index, Node::Var { name } if name == index_name));
    assert!(matches!(left.as_ref(), Node::ArrayRead { array: old_array, index: old_index, out_of_bounds: read_bounds }
        if old_array.as_ref() == array && old_index.as_ref() == index && read_bounds == out_of_bounds));
    assert!(matches!(right.as_ref(), Node::Const(value) if value.value.as_lit().and_then(|lit| lit.as_integer()) == Some(1.into())));
}

#[test]
fn covariant_array_store_hands_off_the_original_array_index_and_rhs() {
    let lowered = lower(
        "record Row(int id) {}
        record Other(int id) {}
        class Entry {
            static Other make(int id) { return new Other(id); }
            static int run(Row[] rows, int index, int value) {
                Object[] view = rows;
                view[index] = make(value);
                return view.length;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected alias binding, checked write and length observation");
    };
    let [
        Action::Let { name, value: Node::Var { name: source } },
        Action::StoreArray { array, index, value: Node::Invoke { function, args }, .. },
        Action::Return { value: Node::ArrayLength { array: receiver } },
    ] = steps.as_slice() else {
        panic!("expected the original store operands, got {steps:?}");
    };
    assert_eq!(source, "rows");
    assert!(matches!(array, Node::Var { name: target } if target == name));
    assert_eq!(receiver.as_ref(), array);
    assert!(matches!(index, Node::Var { name } if name == "index"));
    assert_eq!(function, "Entry.make");
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "value"));
}

#[test]
fn local_array_allocation_does_not_replace_the_bound_relation_input() {
    let lowered = lower(
        "class Entry {
            static int run(int[] values) {
                int[] hints = {5};
                int fallback = hints[0];
                int answer;
                /* @normalizer-ir answer = first from values else fallback */
                return answer;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected executable allocation and relation");
    };
    let [Action::Let {
        name: array,
        value: Node::NewIntegerArray { values },
    }, Action::Let { name: fallback, .. }, Action::CheckedRelation { query, .. }, Action::Return {
        value: Node::Var { name: returned },
    }] = steps.as_slice()
    else {
        panic!("expected allocation and element read before the borrowed relation");
    };
    assert_eq!(array, "hints");
    assert_eq!(values.len(), 1);
    assert_eq!(fallback, "fallback");
    assert_eq!(query.source, "values");
    assert_eq!(query.binding, "answer");
    assert_eq!(returned, "answer");
}

#[test]
fn borrowed_identity_is_written_by_the_ir_not_replaced_in_the_frontend() {
    let lowered = lower(
        "class Offset { int value; }
        class Link { Offset current; }
        class Entry {
            static int run(Offset input) {
                Link link = new Link();
                link.current = input;
                return link.current.value;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a local object, a store and a subsequent read");
    };
    let [Action::Let {
        name,
        value: Node::NewObject { .. },
    }, Action::StoreObjectField {
        object: Node::Var { name: receiver },
        field,
        value: Node::Var { name: input },
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("the reference store must remain in executable IR");
    };
    assert_eq!(name, "link");
    assert_eq!(receiver, "link");
    assert_eq!(field, "current");
    assert_eq!(input, "input");
}

#[test]
fn nested_handler_and_outer_finally_remain_independent_ir_actions() {
    let lowered = lower(
        r#"class Entry {
            static native void finish();
            static int run(boolean fail) {
                try {
                    try {
                        if (fail) throw new RuntimeException("original");
                        return 7;
                    } catch (RuntimeException seen) { throw seen; }
                } finally {
                    finish();
                }
            }
        }"#,
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected executable protected region");
    };
    let [Action::Unwind { protected, cleanup }] = steps.as_slice() else {
        panic!("outer cleanup must remain in the handoff");
    };
    let [Action::Handle { body, handlers }] = protected.as_slice() else {
        panic!("nested handler must stay inside the protected region");
    };
    assert!(matches!(
        body.as_slice(),
        [Action::Branch { .. }, Action::Return { .. }]
    ));
    let [handler] = handlers.as_slice() else {
        panic!("expected one catch");
    };
    assert!(matches!(handler.body.as_slice(), [Action::Rethrow { enclosing_handlers: 0 }]));
    assert!(
        matches!(cleanup.as_slice(), [Action::Discard { value: Node::UnavailableCall { target, .. } }] if target == "Entry.finish")
    );
}

#[test]
fn text_matrix_parameter_keeps_its_nested_element_type_and_outer_length() {
    let lowered = lower("class Entry {
        static int run(java.lang.String[][] rows) { return rows.length; }
    }");
    assert_eq!(lowered.context.parameters["rows"].ty, "text[][]");
    let entry = &lowered.functions[&lowered.entry];
    assert_eq!(entry.params[0].typ, "seq<seq<text?>>");
    let Node::ArrayLength { array } = &entry.body else {
        panic!("expected to observe the borrowed outer array length");
    };
    assert!(matches!(array.as_ref(), Node::Var { name } if name == "rows"));
}

#[test]
fn source_exception_capture_uses_the_constructed_object_as_the_field_receiver() {
    let lowered = lower(
        "class OrderFailure extends RuntimeException {
             final int amount;
             OrderFailure(int amount) { this.amount = amount; }
         }
         class Entry {
             static int run(int amount) {
                 try { throw new OrderFailure(amount); }
                 catch (OrderFailure caught) { return caught.amount; }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a protected source throw");
    };
    let [Action::Handle { body, handlers }] = steps.as_slice() else {
        panic!("expected the source catch");
    };
    assert!(matches!(body.as_slice(),
        [Action::ThrowObject { value: Node::Construct { nominal, initializer, args, .. } }]
        if nominal == "OrderFailure" && initializer.contains("OrderFailure")
            && matches!(args.as_slice(), [Node::Var { name }] if name == "amount")));
    assert!(matches!(handlers.as_slice(), [handler] if handler.binding.as_deref() == Some("caught")
        && matches!(handler.body.as_slice(),
            [Action::Return { value: Node::ObjectField { object, field, .. } }]
            if field == "amount" && matches!(object.as_ref(), Node::Var { name } if name == "caught"))));
}

#[test]
fn rethrow_from_a_nested_handler_names_the_original_catch_depth() {
    let lowered = lower(
        r#"class RecoveryFailed extends RuntimeException {}
           class Entry {
               static int run() {
                   try { throw new RuntimeException("original"); }
                   catch (RuntimeException original) {
                       try { throw new RecoveryFailed(); }
                       catch (RecoveryFailed recovery) { throw original; }
                   }
               }
           }"#,
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected both the original throw and the recovery handler");
    };
    let [Action::Handle { body, handlers }] = steps.as_slice() else {
        panic!("expected the original protected region");
    };
    assert!(matches!(body.as_slice(), [Action::Throw { class, payload: Some(_) }]
        if class == "java.lang.RuntimeException"));
    let [outer] = handlers.as_slice() else {
        panic!("expected the original capture");
    };
    let [Action::Handle { body, handlers }] = outer.body.as_slice() else {
        panic!("expected the recovery throw under the original capture");
    };
    assert!(matches!(body.as_slice(), [Action::Throw { class, payload: None }]
        if class == "RecoveryFailed"));
    assert!(matches!(handlers.as_slice(), [handler]
        if matches!(handler.body.as_slice(), [Action::Rethrow { enclosing_handlers: 1 }])));
}

#[test]
fn inline_matrix_length_keeps_each_row_operand_in_order() {
    let lowered = lower(
        "class Entry {
            static int run(int[] cached, int capacity) {
                return (new int[][] { cached, null, new int[capacity] }).length;
            }
        }",
    );
    let Node::InlineMatrixLength { rows } = &lowered.functions[&lowered.entry].body else {
        panic!("expected an outer length observation");
    };
    assert!(matches!(rows.as_slice(),
        [Node::Var { name }, Node::Const(null), Node::ZeroIntegerArray { length, .. }]
        if name == "cached" && null.value.is_null()
            && matches!(length.as_ref(), Node::Var { name } if name == "capacity")
    ));
}

#[test]
fn nested_counted_loops_keep_their_acquired_bounds_and_execute_their_bodies() {
    use normalizer_ir::carrier::{AcquiredLoopBound, AcquiredLoopLimit};

    let entry = lower("class Entry {
        static int run(boolean wide) {
            int limit = wide ? 3 : 2;
            int count = 0;
            for (int row = 0; row < limit; row++) {
                for (int column = 0; column < row; column++) count += 1;
            }
            return count;
        }
    }");
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected setup, nested loops and return");
    };
    let nested = |action: &Action, slot: &str, local_end: &str| {
        assert!(matches!(action, Action::BoundedLoop {
            acquired_bound: Some(AcquiredLoopBound {
                counter, step: 1, limit: AcquiredLoopLimit::LocalEnd { end, start: 0, inclusive: false, .. },
            }),
            body, ..
        } if counter == slot && end == local_end && body.len() == 1));
    };
    let [_, _, outer, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected two local initializers followed by the source loop and return");
    };
    nested(outer, "row", "limit");
    let Action::BoundedLoop { body, .. } = outer else {
        unreachable!()
    };
    nested(&body[0], "column", "row");
}

#[test]
fn borrowed_matrix_length_observes_only_the_outer_array() {
    for component in ["byte", "short", "char", "int", "long"] {
        let source = format!(
            "class Entry {{ static int run({component}[][] rows) {{ return rows.length; }} }}"
        );
        let lowered = lower(&source);
        assert_eq!(lowered.context.parameters["rows"].ty, "number[][]");
        let Node::ArrayLength { array } = &lowered.functions[&lowered.entry].body else {
            panic!("expected a single outer length observation for {component}[][]");
        };
        assert!(matches!(array.as_ref(), Node::Var { name } if name == "rows"));
    }
}

#[test]
fn materialized_row_count_is_an_engine_array_length_observation() {
    let lowered = lower(
        "class Row { int id; }
        class Entry {
            static int run(int accountId) {
                Row[] rows;
                /* @normalizer-ir
                   rows = from bill as b where b.account_id == accountId yield { id: b.id }
                */
                return rows.length;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected relation acquisition followed by length");
    };
    let [Action::CheckedRelation { query, .. }, Action::Return {
        value: Node::ArrayLength { array },
    }] = steps.as_slice()
    else {
        panic!("the frontend must not replace length with a second query");
    };
    assert_eq!(query.binding, "rows");
    assert!(matches!(array.as_ref(), Node::Var { name } if name == "rows"));
}

#[test]
fn protected_local_writes_remain_in_their_own_ir_regions() {
    let lowered = lower(
        r#"class Entry {
            static int run(boolean fail) {
                int x = 1;
                try {
                    if (fail) { x = 2; throw new IllegalArgumentException(); }
                    x = 4;
                } catch (IllegalArgumentException caught) {
                    x = x + 7;
                } finally {
                    x = x * 2;
                }
                return x;
            }
        }"#,
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected local frame operations in executable IR");
    };
    let [Action::Let { name, .. }, Action::Unwind { protected, cleanup }, Action::Return { .. }] =
        steps.as_slice()
    else {
        panic!("declaration, cleanup and subsequent source return must remain ordered");
    };
    assert_eq!(name, "x");
    let [Action::Handle { body, handlers }] = protected.as_slice() else {
        panic!("catch must surround the original protected operations");
    };
    assert!(matches!(body.as_slice(),
        [Action::Branch { yes, no, .. }, Action::AssignLocal { name, .. }]
        if name == "x" && no.is_empty() && matches!(yes.as_slice(),
            [Action::AssignLocal { name, .. }, Action::Throw { .. }] if name == "x")
    ));
    assert!(
        matches!(handlers.as_slice(), [handler] if matches!(handler.body.as_slice(),
            [Action::AssignLocal { name, .. }] if name == "x"
        ))
    );
    assert!(matches!(cleanup.as_slice(), [Action::AssignLocal { name, .. }] if name == "x"));
}

#[test]
fn ordered_row_subscript_keeps_the_actual_bound_symbol_in_ir() {
    let lowered = lower(
        "class Row { int id; }
        class Entry {
            static int run(int accountId, int offset) {
                Row[] rows;
                /* @normalizer-ir
                   rows = from bill as b where b.account_id == accountId
                          order by b.id yield { id: b.id }
                */
                return rows[offset].id;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("ordered rows must be acquired before indexing");
    };
    let [Action::CheckedRelation { query, .. }, Action::Return {
        value: Node::OrderedRowField { row, field, .. },
    }] = steps.as_slice()
    else {
        panic!("the frontend must not replace indexing with an executed query");
    };
    assert_eq!(query.binding, "rows");
    assert_eq!(field, "id");
    assert!(matches!(row.as_ref(), Node::OrderedRowIndex {rows, index}
        if matches!(rows.as_ref(), Node::Var {name} if name == "rows")
        && matches!(index.as_ref(), Node::Var {name} if name == "offset")
    ));
}

#[test]
fn nonliteral_post_condition_and_slot_update_are_not_executed_at_handoff() {
    let lowered = lower(
        "class Entry {
            static int run(int value) {
                int count = 0;
                do { value = value + count; count++; } while (count < 1);
                return value;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("post-test loop must stay executable");
    };
    let [
        Action::Let { .. },
        Action::BoundedLoop { setup, body, condition, max_iterations: 0, .. },
        Action::Return { .. },
    ] = steps.as_slice()
    else {
        panic!("the first iteration and following condition must stay executable");
    };
    assert!(matches!(setup.as_slice(), [Action::Scope { body: first }] if first == body));
    assert!(matches!(condition, Node::Lt { left, right }
        if matches!(left.as_ref(), Node::Var { name } if name == "count")
            && matches!(right.as_ref(), Node::Const(value) if value.value.as_lit().and_then(|literal| literal.as_integer()) == Some(1.into()))
    ));
    assert!(matches!(body.as_slice(),
        [Action::AssignLocal { .. }, Action::Discard { value: Node::UpdateIntegerLocal {
            name, delta: 1, yields_new: false, storage: None,
        }}] if name == "count"
    ));
}

#[test]
fn bounded_while_keeps_the_array_read_before_the_counter_update() {
    let lowered = lower(
        "class Entry {
             static int run(int[] values) {
                 int index = 0;
                 int result = 0;
                 while (index < 2) {
                     result = values[index];
                     index++;
                 }
                 return result;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the native while loop in the executable frame");
    };
    let [Action::Let { name: counter, .. }, Action::Let { name: result, .. },
        Action::BoundedLoop { max_iterations: 2, setup, condition, update, body, .. },
        Action::Return { .. }] = steps.as_slice() else {
        panic!("expected the initial declarations and original loop");
    };
    assert_eq!(counter, "index");
    assert!(setup.is_empty() && update.is_empty());
    assert!(matches!(condition, Node::Lt { left, .. }
        if matches!(left.as_ref(), Node::Var { name } if name == counter)));
    assert!(matches!(body.as_slice(), [
        Action::AssignLocal { name, value: Node::ArrayRead { array, index, .. } },
        Action::Discard { value: Node::UpdateIntegerLocal { name: changed, delta: 1, .. } },
    ] if name == result && changed == counter
        && matches!(array.as_ref(), Node::Var { name } if name == "values")
        && matches!(index.as_ref(), Node::Var { name } if name == counter)));
}

#[test]
fn bounded_while_uses_the_resolved_predicate_without_replacing_the_call() {
    let lowered = lower(
        "class Entry {
             static int run() {
                 int index = 0;
                 int result = 5;
                 while (before(index)) {
                     result += 3;
                     index++;
                 }
                 return result;
             }
             static boolean before(int actual) { return actual < 2; }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original declarations, loop and return");
    };
    let [_, _, Action::BoundedLoop { max_iterations: 2, condition, body, .. }, _] =
        steps.as_slice() else {
        panic!("expected two possible iterations with the original test");
    };
    assert!(matches!(condition, Node::Invoke { function, args }
        if function == "Entry.before" && matches!(args.as_slice(), [Node::Var { name }] if name == "index")));
    assert!(matches!(body.as_slice(), [
        Action::AssignLocal { name, .. },
        Action::Discard { value: Node::UpdateIntegerLocal { name: counter, delta: 1, .. } },
    ] if name == "result" && counter == "index"));
}

#[test]
fn native_while_pretest_keeps_the_array_producer_inside_its_condition() {
    let lowered = lower(
        "class Entry {
             static int run() {
                 int result = 7;
                 while (counts()[0] != 0) result++;
                 return result;
             }
             static int[] counts() { return new int[]{0}; }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the actual while test and body in the executable frame");
    };
    let [Action::Let { .. }, Action::BoundedLoop { condition, setup, body, .. },
        Action::Return { .. }] = steps.as_slice() else {
        panic!("expected a single native loop");
    };
    assert!(setup.is_empty());
    let Node::Not { value } = condition else {
        panic!("expected the original inequality");
    };
    let Node::Eq { left, .. } = value.as_ref() else {
        panic!("expected the value comparison inside the inequality");
    };
    let Node::ArrayRead { array, .. } = left.as_ref() else {
        panic!("expected an array read in the condition");
    };
    assert!(matches!(array.as_ref(), Node::Invoke { function, args }
        if function == "Entry.counts" && args.is_empty()));
    assert!(matches!(body.as_slice(), [Action::Discard {
        value: Node::UpdateIntegerLocal { name, delta: 1, .. }
    }] if name == "result"));
}

#[test]
fn native_pre_test_loop_keeps_condition_and_body_in_the_handoff() {
    let lowered = lower(
        "class Entry {
            static int run() {
                int remaining = 0;
                while (remaining > 0) { remaining = remaining - 1; }
                return remaining;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the source loop must stay executable");
    };
    let [Action::Let { .. }, Action::BoundedLoop {
        max_iterations: 0,
        acquired_bound: None,
        setup,
        condition,
        update,
        body,
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("a zero-iteration candidate must retain the original pre-test and body");
    };
    assert!(setup.is_empty() && update.is_empty());
    assert!(matches!(condition, Node::Gt { .. }));
    assert!(matches!(body.as_slice(), [Action::AssignLocal { name, .. }] if name == "remaining"));
}

#[test]
fn zero_trip_assigned_for_preserves_initializer_condition_body_and_update() {
    let lowered = lower(
        "class Entry {
            static int run() {
                int value = 91;
                for (value = 2; value < 0; value++) { value = value + 21; }
                return value;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the initializer and loop must remain ordered actions");
    };
    let [Action::Let { .. }, Action::BoundedLoop {
        max_iterations: 0, acquired_bound: None, setup, condition, body, update,
    }, Action::Return { value: Node::Var { name } }] = steps.as_slice() else {
        panic!("the engine must receive the bounded loop and the following counter read");
    };
    assert_eq!(name, "value");
    assert!(matches!(setup.as_slice(), [Action::AssignLocal { name, value: Node::Const(_) }] if name == "value"));
    assert!(matches!(condition, Node::Lt { left, .. } if matches!(left.as_ref(), Node::Var { name } if name == "value")));
    for actions in [body, update] {
        assert!(matches!(actions.as_slice(), [Action::AssignLocal { name, value: Node::Add { .. } }] if name == "value"));
    }
}

#[test]
fn native_boolean_text_append_preserves_the_source_operand_in_ir() {
    let lowered = lower(
        r#"class Entry {
            static String run(boolean ready) {
                return "ready=" + ready;
            }
        }"#,
    );
    let body = &lowered.functions[&lowered.entry].body;
    let value = match body {
        Node::Action { steps, .. } => {
            let [Action::Return { value }] = steps.as_slice() else {
                panic!("only the original source return should remain");
            };
            value
        }
        value => value,
    };
    let Node::TextConcat { left, right } = value else {
        panic!("the frontend must preserve the concatenation operation");
    };
    assert!(matches!(left.as_ref(), Node::Const(_)));
    assert!(matches!(right.as_ref(), Node::If {cond, then, otherwise}
        if matches!(cond.as_ref(), Node::Var {name} if name=="ready")
        && matches!(then.as_ref(), Node::Const(_)) && matches!(otherwise.as_ref(), Node::Const(_))));
}

#[test]
fn local_var_inference_keeps_the_initializer_as_an_executable_expression() {
    let lowered = lower(
        "class Entry {
            static int run(int value) {
                var computed = value + 2;
                return computed;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("a source local must remain a real frame slot");
    };
    assert!(matches!(steps.as_slice(),
        [Action::Let { name, value: Node::Add { left, .. } },
         Action::Return { value: Node::Var { name: returned } }]
        if name == "computed" && returned == "computed"
         && matches!(left.as_ref(), Node::Var { name } if name == "value")
    ));
}

#[test]
fn blank_final_field_is_initialized_by_an_executable_constructor_store() {
    let lowered = lower(
        "class Entry {
            static int run(int value) { return new Amount(value).value; }
        }
        class Amount {
            final int value;
            Amount(int value) { this.value = value; }
        }",
    );
    assert!(lowered
        .functions
        .values()
        .any(|function| matches!(&function.body,
        Node::Action { steps, .. } if steps.iter().any(|step| matches!(step,
            Action::StoreObjectField { field, value: Node::Var { name }, .. }
            if field == "value" && name == "value")))));
}

#[test]
fn fresh_receiver_construction_precedes_the_original_method_arguments_in_ir() {
    let lowered = lower(
        "class Entry {
            static int run(int seed, int other) { return new Amount(seed).plus(other); }
        }
        class Amount {
            final int value;
            Amount(int seed) { this.value = seed; }
            int plus(int other) { return value + other; }
        }",
    );
    let body = &lowered.functions[&lowered.entry].body;
    let value = match body {
        Node::Action { steps, .. } => {
            let [Action::Return { value }] = steps.as_slice() else {
                panic!("expected the original source return");
            };
            value
        }
        value => value,
    };
    let Node::InvokeObject { function, args } = value else {
        panic!("method invocation must remain in executable IR");
    };
    assert!(function.contains("Amount.plus"));
    assert!(matches!(args.as_slice(),
        [Node::Construct { nominal, args, .. }, Node::Var { name }]
        if nominal == "Amount" && name == "other"
         && matches!(args.as_slice(), [Node::Var { name }] if name == "seed")
    ));
}

#[test]
fn a_field_chain_is_the_first_operand_of_the_selected_instance_call() {
    let lowered = lower(
        "class Rate { int quote(int units) { return units; } }
         class Cart { Rate rate; Cart(Rate rate) { this.rate = rate; } }
         class Desk { Cart cart; Desk(Cart cart) { this.cart = cart; } }
         class Entry {
             static int actual(int units) { return units + 1; }
             static int run(Desk desk, int units) { return desk.cart.rate.quote(actual(units)); }
         }",
    );
    let Node::InvokeObject { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original instance call");
    };
    assert!(function.ends_with("Rate.quote"));
    let [Node::ObjectField { object, field, .. }, Node::Invoke { function, args }] = args.as_slice()
    else {
        panic!("expected the field-chain receiver followed by the original actual");
    };
    assert_eq!(field, "rate");
    assert!(matches!(object.as_ref(), Node::ObjectField { object, field, .. }
        if field == "cart" && matches!(object.as_ref(), Node::Var { name } if name == "desk")));
    assert_eq!(function, "Entry.actual");
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "units"));
}

#[test]
fn a_conditional_interface_receiver_keeps_both_arms_and_virtual_targets() {
    let lowered = lower(
        "interface Rate { int quote(int units); }
         class First implements Rate { public int quote(int units) { return units + 1; } }
         class Second implements Rate { public int quote(int units) { return units + 2; } }
         class Entry {
             static int run(boolean first, int units) {
                 Rate yes = new First();
                 Rate no = new Second();
                 return (first ? yes : no).quote(units);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected declarations and the original invocation");
    };
    let [Action::Let { .. }, Action::Let { .. },
         Action::Return { value: Node::InvokeVirtual { targets, receiver, args, .. } }] =
        steps.as_slice()
    else {
        panic!("expected conditional virtual dispatch");
    };
    assert_eq!(targets.keys().map(String::as_str).collect::<Vec<_>>(), ["First", "Second"]);
    let Node::If { cond, then, otherwise } = receiver.as_ref() else {
        panic!("expected both original receiver arms");
    };
    for (operand, expected) in [(cond, "first"), (then, "yes"), (otherwise, "no")] {
        assert!(matches!(operand.as_ref(), Node::Var { name } if name == expected));
    }
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "units"));
}

#[test]
fn anonymous_interface_calls_share_the_source_allocation_through_an_alias() {
    let lowered = lower(
        "interface Policy { int quote(int units); }
         class Entry {
             static int run(int units) {
                 Policy policy = new Policy() {
                     int total = 4;
                     public int quote(int units) { total += units; return total; }
                 };
                 Policy alias = policy;
                 policy.quote(units);
                 return alias.quote(units);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected allocation, alias binding and two calls");
    };
    let [
        Action::Let { name: policy, value: Node::NewObject { nominal, .. } },
        Action::Let { name: alias, value: Node::Var { name: aliased } },
        Action::Discard { value: Node::InvokeVirtual { receiver: first, targets: first_targets, .. } },
        Action::Return { value: Node::InvokeVirtual { receiver: second, targets: second_targets, .. } },
    ] = steps.as_slice() else {
        panic!("expected a single allocation and two calls through its bindings: {steps:?}");
    };
    assert_eq!(aliased, policy);
    assert!(matches!(first.as_ref(), Node::Var { name } if name == policy));
    assert!(matches!(second.as_ref(), Node::Var { name } if name == alias));
    assert_eq!(first_targets, second_targets);
    assert!(first_targets.contains_key(nominal));
    let Node::Action { steps, .. } = &lowered.functions[&first_targets[nominal]].body else {
        panic!("expected the interface implementation to retain its field assignment");
    };
    assert!(matches!(steps.first(), Some(Action::StoreObjectField { field, .. }) if field == "total"));
}

#[test]
fn anonymous_interface_capture_cannot_resolve_as_a_same_named_type() {
    let result = lower_at(
        "interface Policy { int quote(int ignored); }
         class Service { final int score = 7; }
         class Price { static final int score = 100; }
         class Entry {
             static int run() {
                 Service Price = new Service();
                 Policy p = new Policy() {
                     public int quote(int ignored) { return Price.score; }
                 };
                 return p.quote(1);
             }
         }",
        "src/Entry.java#Entry.run",
    );
    let Err(issue) = result else {
        panic!("the enclosing local Price must never bind to the class Price");
    };
    assert!(issue.contains("[JAVA-ANONYMOUS-CAPTURE]"), "{issue}");
}

#[test]
fn interface_dispatch_reads_the_constructed_record_component() {
    let lowered = lower(
        "interface Counted { int units(); }
         record Receipt(int units) implements Counted {}
         class Entry {
             static int run(int value) {
                 Counted receipt = new Receipt(value);
                 return receipt.units();
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the allocation followed by the interface call");
    };
    let [Action::Let {
        value:
            Node::ConstructRecord {
                nominal,
                field_arguments,
                arguments,
            },
        ..
    }, Action::Return {
        value:
            Node::InvokeVirtual {
                targets,
                receiver,
                args,
                ..
            },
    }] = steps.as_slice()
    else {
        panic!("expected record construction and virtual dispatch");
    };
    assert_eq!(nominal, "Receipt");
    assert_eq!(field_arguments, &[("units".to_string(), 0)]);
    assert!(matches!(arguments.as_slice(), [Node::Var { name }] if name == "value"));
    assert!(matches!(receiver.as_ref(), Node::Var { name } if name == "receipt"));
    assert!(args.is_empty());
    let body = &lowered.functions[&targets["Receipt"]].body;
    assert!(matches!(body, Node::ObjectField { object, field, .. }
        if field == "units" && matches!(object.as_ref(), Node::Var { name } if name == "this")));
}

#[test]
fn declared_record_accessor_is_not_replaced_with_its_component_in_ir() {
    let lowered = lower(
        "class Entry { static int run(int value) { return new Amount(value).primary(); } }
        record Amount(int primary) { public int primary() { return this.primary + 1; } }",
    );
    let body = &lowered.functions[&lowered.entry].body;
    let value = match body {
        Node::Action { steps, .. } => {
            let [Action::Return { value }] = steps.as_slice() else {
                panic!("expected the original source return");
            };
            value
        }
        value => value,
    };
    let Node::InvokeObject { function, args } = value else {
        panic!("declared accessor must reach the engine as an instance call");
    };
    assert!(function.contains("Amount.primary"));
    assert!(matches!(args.as_slice(),
        [Node::ConstructRecord { nominal, arguments, field_arguments }]
        if nominal == "Amount" && field_arguments == &[("primary".to_string(), 0)]
            && matches!(arguments.as_slice(), [Node::Var { name }] if name == "value")
    ));
    let accessor = &lowered.functions[function].body;
    let operation = match accessor {
        Node::Action { steps, .. } => {
            let [Action::Return { value }] = steps.as_slice() else {
                panic!("expected the declared accessor return");
            };
            value
        }
        value => value,
    };
    assert!(matches!(operation, Node::Add { left, .. }
        if matches!(left.as_ref(), Node::ObjectField { field, .. } if field == "primary")));
}

#[test]
fn compact_record_updates_parameter_before_its_implicit_component_store() {
    let lowered = lower(
        "class Entry { static int run(int value) { return new Amount(value).primary(); } }
        record Amount(int primary) { Amount { primary = primary + 1; } }",
    );
    let body = &lowered.functions[&lowered.entry].body;
    let value = match body {
        Node::Action { steps, .. } => {
            let [Action::Return { value }] = steps.as_slice() else {
                panic!("expected the original source return");
            };
            value
        }
        value => value,
    };
    let Node::ObjectField { object, field, .. } = value else {
        panic!("the generated accessor must read the actual component");
    };
    assert_eq!(field, "primary");
    let Node::Construct {
        initializer, args, ..
    } = object.as_ref()
    else {
        panic!("compact construction must keep its executable body");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "value"));
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected an executable constructor");
    };
    assert!(matches!(steps.as_slice(),
        [Action::AssignLocal { name: parameter, value: Node::Add { left, .. } },
         Action::StoreObjectField { field, value: Node::Var { name }, .. },
         Action::Return { .. }]
        if parameter == "primary" && field == "primary" && name == "primary"
            && matches!(left.as_ref(), Node::Var { name } if name == "primary")));
}

#[test]
fn record_allocation_preserves_the_static_initializer_before_constructor_arguments() {
    let lowered = lower(
        "record Amount(int value) {
             static {
                 int minimum = 0;
                 int maximum = 100;
                 if (minimum > maximum) throw new IllegalStateException();
             }
         }
         class Entry {
             static int run(int value) { return new Amount(value).value(); }
         }",
    );
    let Node::ObjectField { object, field, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the record component read");
    };
    assert_eq!(field, "value");
    let Node::InitializeOnce {
        key,
        initializer,
        body,
        ..
    } = object.as_ref()
    else {
        panic!("class initialization must precede the record allocation");
    };
    assert!(
        matches!(initializer.as_ref(), Node::Invoke { function, args }
        if function == key && args.is_empty())
    );
    assert!(
        matches!(body.as_ref(), Node::ConstructRecord { arguments, .. }
        if matches!(arguments.as_slice(), [Node::Var { name }] if name == "value"))
    );
    let Node::Action { steps, .. } = &lowered.functions[key].body else {
        panic!("expected executable initialization steps");
    };
    let [Action::Catch { body, .. }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected the failure handler around the initializer");
    };
    let [Action::Scope { body }] = body.as_slice() else {
        panic!("expected a fresh scope for the source block");
    };
    assert!(
        matches!(body.as_slice(), [Action::Let { .. }, Action::Let { .. },
        Action::Branch { condition: Node::Gt { .. }, yes, .. }]
        if matches!(yes.as_slice(), [Action::Throw { class, .. }] if class == "java.lang.IllegalStateException"))
    );
}

#[test]
fn static_receiver_initializes_its_declaring_class_before_the_call_arguments() {
    let lowered = lower(
        "class Delegate { int calc(int value) { return value; } }
         class Holder {
             static final Delegate GLOBAL = new Delegate();
             static { if (true) throw new IllegalArgumentException(); }
         }
         class Entry { static int run(int amount) { return Holder.GLOBAL.calc(amount); } }",
    );
    let Node::InvokeObject { args, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a call on the selected singleton");
    };
    let [Node::InitializeOnce { key, body, .. }, Node::Var { name }] = args.as_slice() else {
        panic!("expected initialization in the receiver operand before the actual argument");
    };
    assert_eq!(key, "Holder:<class-initializer>");
    assert_eq!(name, "amount");
    assert!(
        matches!(body.as_ref(), Node::AssemblyReference { nominal, .. } if nominal == "Delegate")
    );
}

#[test]
fn record_static_constants_do_not_enter_compact_constructor_components() {
    let lowered = lower(
        "class Entry { static int run(int value) { return new Parcel(value).bill(); } }
         record Parcel(int units) {
            private static final int EXTRA = 3;
            Parcel { units = units + 1; }
            int bill() { return units + EXTRA; }
        }",
    );
    let Node::InvokeObject { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the call on the constructed record");
    };
    let [Node::Construct { initializer, args, .. }] = args.as_slice() else {
        panic!("expected a record allocated from the original argument");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "value"));
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected record constructor actions");
    };
    assert!(matches!(steps.as_slice(),
        [Action::AssignLocal { name, .. },
         Action::StoreObjectField { field, .. },
         Action::Return { .. }] if name == "units" && field == "units"));
    let Node::Add { right, .. } = &lowered.functions[function].body else {
        panic!("expected the original addition");
    };
    assert!(matches!(right.as_ref(), Node::Invoke { function, args }
        if args.is_empty() && lowered.functions[function].origin.excerpt == "EXTRA"));
    assert!(!lowered.heap_fields.contains_key("EXTRA"));
}

#[test]
fn record_constructor_keeps_the_guard_call_and_each_component_store() {
    let lowered = lower(
        "class Entry {
            static int run(int value) { return new Amount(value).units(); }
        }
        class Tariff { int adjust(int value) { return value + 1; } }
        record Amount(int units) {
            Amount(int units) {
                if (negative(units)) { this.units = 0; }
                else { this.units = new Tariff().adjust(units); }
            }
            private static boolean negative(int units) { return units < 0; }
        }",
    );
    let Node::ObjectField { object, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a component read on the constructed record");
    };
    let Node::Construct { initializer, .. } = object.as_ref() else {
        panic!("expected an executable record constructor");
    };
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected constructor actions");
    };
    let [Action::Branch { condition: Node::Invoke { function, args }, yes, no }, Action::Return { .. }] =
        steps.as_slice()
    else {
        panic!("expected both constructor arms guarded by a static source call");
    };
    assert!(function.contains("Amount.negative"));
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "units"));
    assert!(matches!(yes.as_slice(),
        [Action::StoreObjectField { field, value: Node::Const(_), .. }] if field == "units"));
    assert!(matches!(no.as_slice(),
        [Action::StoreObjectField { field, value: Node::InvokeObject { function, args }, .. }]
        if field == "units" && function.contains("Tariff.adjust")
            && matches!(args.as_slice(), [Node::NewObject { nominal, .. }, Node::Var { name }]
                if nominal == "Tariff" && name == "units")));
}

#[test]
fn record_constructor_delegates_to_the_checked_overload_on_the_same_receiver() {
    let lowered = lower(
        "record Rate(int units) {
            Rate(boolean extra) { this(extra ? 7 : 3); }
            Rate { units *= 2; }
        }
        class Entry {
            static int run(boolean extra) { return new Rate(extra).units(); }
        }",
    );
    let Node::ObjectField { object, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a component read on the constructed record");
    };
    let Node::Construct {
        initializer, args, ..
    } = object.as_ref()
    else {
        panic!("expected an executable record constructor");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "extra"));
    let overload = &lowered.functions[initializer];
    assert_eq!(overload.params[1].typ, "bool");
    let Node::Action { steps, .. } = &overload.body else {
        panic!("expected delegation in the overload");
    };
    let [Action::Discard {
        value: Node::InvokeObject { function, args },
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected a call to the canonical constructor");
    };
    assert_ne!(function, initializer);
    let [Node::Var { name }, Node::If { cond, then, otherwise }] = args.as_slice() else {
        panic!("delegation must keep the original receiver and conditional argument");
    };
    assert_eq!(name, "this");
    assert!(matches!(cond.as_ref(), Node::Var { name } if name == "extra"));
    for (arm, expected) in [(then, "7"), (otherwise, "3")] {
        assert!(matches!(arm.as_ref(), Node::Const(value)
            if value.value.as_lit().unwrap().as_integer().unwrap().to_string() == expected));
    }
    let Node::Action { steps, .. } = &lowered.functions[function].body else {
        panic!("expected the canonical constructor body");
    };
    assert!(matches!(steps.as_slice(), [
        Action::AssignLocal { name, value: Node::Mul { .. } },
        Action::StoreObjectField { field, value: Node::Var { name: parameter }, .. },
        Action::Return { .. },
    ] if name == "units" && field == "units" && parameter == "units"));
}

#[test]
fn native_throw_keeps_its_message_operand_for_the_engine_to_acquire() {
    let lowered = lower(
        "class Entry {
            static native String loadMessage();
            static int run(boolean invalid) {
                if (invalid) throw new IllegalArgumentException((String) loadMessage());
                return 7;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the throw must survive as an action");
    };
    let [Action::Branch { yes, no, .. }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected a branch followed by a normal return: {steps:?}");
    };
    assert!(no.is_empty());
    assert!(matches!(
        yes.as_slice(),
        [Action::Throw {
            class,
            payload: Some(Node::UnavailableCall { target, .. })
        }] if class == "java.lang.IllegalArgumentException" && target == "Entry.loadMessage"
    ));
}

#[test]
fn native_eager_boolean_keeps_both_operands_and_the_acquisition_mode() {
    use normalizer_ir::carrier::EagerBooleanOperator;
    let lowered = lower(
        "class Entry {
            static native boolean takeRight();
            static boolean run() { return false & takeRight(); }
        }",
    );
    let Node::EagerBoolean {
        operator,
        left,
        right,
    } = &lowered.functions[&lowered.entry].body
    else {
        panic!("native eager Boolean operation lost its IR evaluation mode");
    };
    assert_eq!(*operator, EagerBooleanOperator::And);
    assert!(matches!(left.as_ref(), Node::Const(value) if value.value.as_bool() == Some(false)));
    assert!(
        matches!(right.as_ref(), Node::UnavailableCall { target, .. } if target == "Entry.takeRight")
    );
}

#[test]
fn closure_capture_keeps_the_original_blank_slot_initializer_in_ir() {
    let lowered = lower(
        "import normalizer.intrinsics.N;
        interface Reader { int get(); }
        class Entry {
            static int run(int threshold) {
                int offset;
                if (N.currentTimeMillis() > threshold) { offset = 2; }
                else { offset = 3; }
                Reader reader = () -> offset;
                return reader.get();
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the caller should acquire its local before invoking a closure");
    };
    let [Action::Let {
        name,
        value: Node::If {
            cond,
            then,
            otherwise,
        },
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected a conditional initializer and the later return: {steps:?}");
    };
    assert_eq!(name, "offset");
    assert!(
        matches!(cond.as_ref(), Node::Gt { left, .. } if matches!(left.as_ref(), Node::ReadClock))
    );
    assert!(
        matches!(then.as_ref(), Node::Const(n) if n.value.as_lit().unwrap().as_integer().unwrap().to_string() == "2")
    );
    assert!(
        matches!(otherwise.as_ref(), Node::Const(n) if n.value.as_lit().unwrap().as_integer().unwrap().to_string() == "3")
    );
}

#[test]
fn closure_capture_keeps_nested_branches_and_branch_local_initializers_in_ir() {
    let lowered = lower(
        "interface Reader { int get(); }
         class Entry {
            static int run(boolean priority, boolean alternate, int supplied) {
                int fee;
                if (priority) { int base = supplied + 1; fee = base + 2; }
                else { if (alternate) { fee = 5; } else { fee = 6; } }
                Reader reader = () -> fee;
                return reader.get();
            }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the caller's initializer and closure call");
    };
    let [Action::Let { name, value: Node::If { cond, then, otherwise } }, Action::Return { .. }] =
        steps.as_slice()
    else {
        panic!("expected assignment before the invocation");
    };
    assert_eq!(name, "fee");
    assert!(matches!(cond.as_ref(), Node::Var { name } if name == "priority"));
    let Node::LetValue { name, initializer, body, .. } = then.as_ref() else {
        panic!("expected the acquired branch local");
    };
    assert_eq!(name, "base");
    assert!(matches!(initializer.as_ref(), Node::Add { left, .. }
        if matches!(left.as_ref(), Node::Var { name } if name == "supplied")));
    assert!(matches!(body.as_ref(), Node::Add { left, .. }
        if matches!(left.as_ref(), Node::Var { name } if name == "base")));
    assert!(matches!(otherwise.as_ref(), Node::If { cond, then, otherwise }
        if matches!(cond.as_ref(), Node::Var { name } if name == "alternate")
            && matches!(then.as_ref(), Node::Const(_))
            && matches!(otherwise.as_ref(), Node::Const(_))));
}

#[test]
fn closure_captures_an_acquired_array_without_reallocating_it_in_the_helper() {
    let lowered = lower(
        "interface Reader { int get(int value); }
         class Entry {
            static int run(int value) {
                int[] fees;
                fees = new int[] { 2 };
                Reader reader = item -> fees == fees ? item + 2 : item;
                return reader.get(value);
            }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original allocation and invocation");
    };
    let [Action::Let { name, value: Node::NewIntegerArray { values } },
         Action::Return { value: Node::Invoke { function, args } }] = steps.as_slice()
    else {
        panic!("expected a single acquisition before calling the lambda");
    };
    assert_eq!(name, "fees");
    assert!(matches!(values.as_slice(), [Node::Const(_)]));
    assert!(matches!(args.as_slice(), [Node::Var { name: input }, Node::Var { name: captured }]
        if input == "value" && captured == "fees"));
    let Node::If { cond, .. } = &lowered.functions[function].body else {
        panic!("the helper must keep the original identity test");
    };
    assert!(matches!(cond.as_ref(), Node::ArrayEqual { left, right }
        if matches!(left.as_ref(), Node::Var { name } if name == "fees")
            && matches!(right.as_ref(), Node::Var { name } if name == "fees")));
}

#[test]
fn lambda_class_qualifier_and_same_named_local_keep_separate_call_bindings() {
    let lowered = lower(
        "interface Reader { int get(int input); }
         class Rates { static int quote(int units) { return units + 3; } }
         class LocalRate { int quote(int units) { return units + 9; } }
         class Entry {
             static int run(int input) {
                 Reader before = units -> Rates.quote(units);
                 LocalRate Rates = new LocalRate();
                 Reader after = units -> Rates.quote(units);
                 return before.get(input) + after.get(input);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the receiver allocation followed by both calls");
    };
    let [Action::Let { name, .. }, Action::Return { value: Node::Add { left, right } }] =
        steps.as_slice()
    else {
        panic!("expected the source addition after allocation");
    };
    assert_eq!(name, "Rates");
    let Node::Invoke { function: static_lambda, args } = left.as_ref() else {
        panic!("expected the first lambda call");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "input"));
    assert!(matches!(&lowered.functions[static_lambda].body, Node::Invoke { function, args }
        if function == "Rates.quote" && matches!(args.as_slice(), [Node::Var { name }] if name == "units")));

    let Node::Invoke { function: instance_lambda, args } = right.as_ref() else {
        panic!("expected the second lambda call");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name: input }, Node::Var { name: captured }]
        if input == "input" && captured == "Rates"));
    assert!(matches!(&lowered.functions[instance_lambda].body, Node::InvokeObject { function, .. }
        if function.ends_with("LocalRate.quote")));
}

#[test]
fn a_lambda_field_receiver_is_acquired_inside_the_invoked_helper() {
    let lowered = lower(
        "interface Reader { int get(int value); }
         class Rate { int quote(int value) { return value; } }
         class Desk { Rate rate; Desk(Rate rate) { this.rate = rate; } }
         class Entry {
             static int run(int input) {
                 Desk desk = new Desk(new Rate());
                 Reader reader = value -> desk.rate.quote(value);
                 desk.rate = new Rate();
                 return reader.get(input);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the desk allocation, store and lambda invocation");
    };
    let [Action::Let { .. }, Action::StoreObjectField { field, .. },
         Action::Return { value: Node::Invoke { function, args } }] = steps.as_slice()
    else {
        panic!("expected the field store before the call");
    };
    assert_eq!(field, "rate");
    assert!(matches!(args.as_slice(), [Node::Var { name: input }, Node::Var { name: receiver }]
        if input == "input" && receiver == "desk"));
    let Node::InvokeObject { function, args } = &lowered.functions[function].body else {
        panic!("expected the helper to invoke the actual object");
    };
    assert!(function.ends_with("Rate.quote"));
    assert!(matches!(args.as_slice(), [Node::ObjectField { object, field, .. }, Node::Var { name }]
        if field == "rate" && name == "value"
            && matches!(object.as_ref(), Node::Var { name } if name == "desk")));
}

#[test]
fn java_lambda_block_preserves_the_early_return_and_later_local_initialization() {
    let lowered = lower(
        "interface Fee { int quote(int quantity); }
         class Entry {
             static int run(int units, int surcharge) {
                 Fee fee = quantity -> {
                     if (quantity > 4) return quantity + surcharge;
                     int handling = 2;
                     return quantity + handling;
                 };
                 return fee.quote(units);
             }
         }",
    );
    let Node::Invoke { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected invocation of the admitted local lambda");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name: input }, Node::Var { name: capture }]
        if input == "units" && capture == "surcharge"));
    let Node::Action { steps, .. } = &lowered.functions[function].body else {
        panic!("expected the lambda's source block");
    };
    let [Action::Branch { yes, no, .. }, Action::Let { name, .. }, Action::Return { value }] = steps.as_slice() else {
        panic!("expected the early return, local initializer and trailing return");
    };
    assert!(matches!(yes.as_slice(), [Action::Return { value: Node::Add { right, .. } }]
        if matches!(right.as_ref(), Node::Var { name } if name == "surcharge")));
    assert!(no.is_empty());
    assert_eq!(name, "handling");
    assert!(matches!(value, Node::Add { right, .. }
        if matches!(right.as_ref(), Node::Var { name } if name == "handling")));
}

#[test]
fn rebound_java_closure_keeps_its_assignment_and_invokes_the_lexical_slot() {
    let lowered = lower(
        "interface Reader { int get(int value); }
         class Entry {
             static int run(boolean priority, int input) {
                 Reader current = value -> value + 1;
                 if (priority) {
                     int delta = input + 3;
                     Reader expedited = value -> value + delta;
                     current = expedited;
                 }
                 return current.get(input);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected source actions for the rebinding");
    };
    let [Action::Let { name, value: Node::AllocateClosure { .. } },
         Action::Branch { yes, .. },
         Action::Return { value: Node::InvokeClosure { callee, arguments, .. } }] = steps.as_slice()
    else {
        panic!("expected allocation, conditional rebinding and invocation");
    };
    assert_eq!(name, "current");
    assert!(matches!(yes.as_slice(), [Action::Let { .. },
        Action::Let { value: Node::AllocateClosure { captures, .. }, .. },
        Action::AssignLocal { name, value: Node::Var { name: source } }]
        if name == "current" && source == "expedited"
            && matches!(captures.as_slice(), [Node::Var { name }] if name == "delta")));
    assert!(matches!(callee.as_ref(), Node::Var { name } if name == "current"));
    assert!(matches!(arguments.as_slice(), [CallPart::Value { value: Node::Var { name } }]
        if name == "input"));
}

#[test]
fn default_method_invokes_the_sam_on_its_own_acquired_receiver() {
    let lowered = lower(
        "interface Fee {
             int apply(int input);
             default int flat(int input) { return this.apply(input); }
         }
         class Entry {
             static int run(int input) {
                 Fee fee = value -> value + 7;
                 return fee.flat(input);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a lexical closure and a return");
    };
    let [Action::Let { name: receiver, value: Node::AllocateClosure { .. } },
         Action::Return { value: Node::Invoke { function, args } }] = steps.as_slice() else {
        panic!("expected to pass the created closure to the source default");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name }, Node::Var { name: input }]
        if name == receiver && input == "input"));
    let Node::InvokeClosure { callee, arguments, .. } = &lowered.functions[function].body else {
        panic!("expected the source default body to invoke its own receiver");
    };
    assert!(matches!(callee.as_ref(), Node::Var { name } if name == "this"));
    assert_eq!(arguments.len(), 1);
}

#[test]
fn default_overload_argument_can_initialize_a_blank_final_local() {
    let lowered = lower(
        "interface Fee {
             int apply(int input);
             default int apply(boolean flag) { return flag ? 4 : 5; }
         }
         class Entry {
             static int run(int input) {
                 final int acquired;
                 Fee fee = value -> value + 9;
                 return fee.apply((acquired = input) > 0) + acquired;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source lexical declaration and return");
    };
    assert!(matches!(steps.last(), Some(Action::Return { value: Node::Add { .. } })));
}

#[test]
fn lambda_dispatch_uses_the_concrete_types_of_an_abstract_capture() {
    let lowered = lower(
        "interface Pricing { int total(int units); }
         abstract class Tariff { abstract int quote(int units); }
         abstract class Standard extends Tariff {}
         class Retail extends Standard { int quote(int units) { return units + 2; } }
         class Wholesale extends Standard { int quote(int units) { return units - 5; } }
         class Entry {
             static int run(boolean retail, int units) {
                 Standard tariff = retail ? new Retail() : new Wholesale();
                 Pricing pricing = quantity -> tariff.quote(quantity);
                 return pricing.total(units);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected to acquire the concrete receiver before invoking the closure");
    };
    let [Action::Let { name, value: Node::If { .. } },
         Action::Return { value: Node::Invoke { function, args } }] = steps.as_slice() else {
        panic!("expected a conditional allocation and the linked call");
    };
    assert!(matches!(args.as_slice(), [Node::Var { name: units }, Node::Var { name: receiver }]
        if units == "units" && receiver == name));
    let Node::InvokeVirtual { targets, receiver, args, .. } = &lowered.functions[function].body else {
        panic!("expected dispatch through the acquired base-class reference");
    };
    assert_eq!(targets.keys().map(String::as_str).collect::<Vec<_>>(), ["Retail", "Wholesale"]);
    assert!(matches!(receiver.as_ref(), Node::Var { name } if name == "tariff"));
    assert!(matches!(args.as_slice(), [Node::Var { name }] if name == "quantity"));
}

#[test]
fn bound_method_reference_keeps_the_generic_product_receiver_and_its_method_body() {
    let lowered = lower(
        "interface Pricing { int total(int value); }
         class Rate<T> {
             final T approval;
             Rate(T approval) { this.approval = approval; }
             int quote(int value) { return approval == null ? value + 2 : value + 7; }
         }
         class Entry {
             static int run(boolean primary, int input) {
                 Rate<String> rate = new Rate<String>(primary ? \"accepted\" : null);
                 Pricing pricing = rate::quote;
                 return pricing.total(input);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source allocations and call");
    };
    let [Action::Let { name: rate, value: Node::ConstructRecord { arguments, .. } },
         Action::Let { name: captured, value: Node::Var { name: source } },
         Action::Branch { yes: on_null, .. },
         Action::Return { value: Node::Invoke { function: helper, args } }] = steps.as_slice() else {
        panic!("expected allocation, receiver acquisition and null check before invocation");
    };
    assert!(matches!(arguments.as_slice(), [Node::If { .. }]));
    assert_eq!(rate, source);
    assert!(matches!(on_null.as_slice(), [Action::Throw { class, .. }] if class == "java.lang.NullPointerException"));
    assert!(matches!(args.as_slice(), [Node::Var { name: input }, Node::Var { name: snapshot }]
        if input == "input" && snapshot == captured));
    let Node::InvokeObject { function, args } = &lowered.functions[helper].body else {
        panic!("expected the linked method to receive the captured object");
    };
    assert!(matches!(args.first(), Some(Node::Var { name }) if name == captured));
    let Node::If { cond, .. } = &lowered.functions[function].body else {
        panic!("expected the source method's conditional body");
    };
    assert!(matches!(cond.as_ref(), Node::TextNullTest { value, .. }
        if matches!(value.as_ref(), Node::ObjectField { field, object, .. }
            if field == "approval" && matches!(object.as_ref(), Node::Var { name } if name == "this"))));
}

#[test]
fn a_block_bound_method_reference_keeps_its_snapshot_and_null_check_inside_the_arm() {
    let lowered = lower(
        "interface Reader { int get(int value); }
         class Rate {
             final int base;
             Rate(int base) { this.base = base; }
             int quote(int value) { return base + value; }
         }
         class Entry {
             static int run(boolean primary, int input) {
                 if (primary) {
                     Rate rate = new Rate(2);
                     Reader reader = rate::quote;
                     return reader.get(input);
                 }
                 { Rate rate = new Rate(8); return rate.quote(input); }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected source lexical blocks");
    };
    let [Action::Branch { yes, no, .. }, Action::Scope { body: fallback }] = steps.as_slice() else {
        panic!("expected the original branch and following block");
    };
    assert!(no.is_empty());
    let [Action::Let { name: receiver, value: Node::Construct { .. } },
        Action::Let { name: snapshot, value: Node::Var { name: source } },
        Action::Branch { yes: on_null, .. },
        Action::Return { value: Node::Invoke { args, .. } }] = yes.as_slice()
    else {
        panic!("expected allocation, snapshot, null check, then invocation");
    };
    assert_eq!(receiver, "rate");
    assert_eq!(source, receiver);
    assert!(matches!(on_null.as_slice(), [Action::Throw { .. }]));
    assert!(matches!(args.as_slice(), [Node::Var { name: argument }, Node::Var { name: captured }]
        if argument == "input" && captured == snapshot));
    assert!(matches!(fallback.as_slice(),
        [Action::Let { name, value: Node::Construct { .. } }, Action::Return { .. }]
        if name == receiver));
}

#[test]
fn counted_header_binds_each_initializer_before_the_next_one() {
    let lowered = lower(
        "class Entry {
             static int run(int preparation) {
                 int total = 0;
                 for (int slot = 1, base = slot + preparation; slot < 8; slot += 3) {
                     total += slot + base;
                 }
                 return total;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the counted loop in the executable frame");
    };
    let [Action::Let { .. }, Action::BoundedLoop {
        max_iterations: 3, setup, update, ..
    }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected one loop with the proved count and original header");
    };
    assert!(matches!(setup.as_slice(),
        [Action::Let { name: slot, value: Node::Const(_) },
            Action::Let { name: base, value: Node::Add { left, right } }]
        if slot == "slot" && base == "base"
            && matches!(left.as_ref(), Node::Var { name } if name == slot)
            && matches!(right.as_ref(), Node::Var { name } if name == "preparation")));
    assert!(matches!(update.as_slice(), [Action::AssignLocal { name, .. }] if name == "slot"));
}

#[test]
fn switch_on_postfix_short_keeps_old_selector_and_narrow_storage_in_ir() {
    use normalizer_ir::carrier::NarrowIntegerStorage;

    let lowered = lower(
        "class Entry {
             static int run() {
                 short slot = 32767;
                 switch (slot++) {
                     case 32767: return slot;
                     default: return 0;
                 }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the local binding and native dispatch");
    };
    let [Action::Let { .. }, Action::Dispatch { selector, groups, .. }] = steps.as_slice() else {
        panic!("expected dispatch on the postfix expression");
    };
    assert!(matches!(selector, Node::UpdateIntegerLocal {
        name, delta: 1, yields_new: false, storage: Some(NarrowIntegerStorage::SignedShort),
    } if name == "slot"));
    assert_eq!(groups[0].labels, [32767]);
    assert!(matches!(groups[0].body.as_slice(), [Action::Return { value: Node::Var { name } }]
        if name == "slot"));
}

#[test]
fn trimmed_text_dispatch_keeps_the_intrinsic_and_original_nullable_operand() {
    let lowered = lower(
        "import normalizer.intrinsics.N;
         class Entry {
             static int run(@N.Nullable String code) {
                 switch (N.trim(code)) {
                     case \"open\": return 41;
                     default: return 17;
                 }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the native text dispatch");
    };
    let [Action::Dispatch { selector: Node::TrimText { value }, groups, .. }] = steps.as_slice() else {
        panic!("expected the intrinsic to run as the selector");
    };
    assert!(matches!(value.as_ref(), Node::Var { name } if name == "code"));
    assert_eq!(groups[0].text_labels.len(), 1);
    assert!(groups[1].fallback);
}

#[test]
fn switch_null_label_reaches_dispatch_with_the_original_text_selector() {
    let lowered = lower(
        "import normalizer.intrinsics.N;
         class Entry {
             static int run(@N.Nullable String mode) {
                 return switch (mode) {
                     case null -> -1;
                     default -> 0;
                 };
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the native reference dispatch");
    };
    let [Action::Dispatch { selector: Node::Var { name }, groups, .. }] = steps.as_slice() else {
        panic!("expected a single dispatch on the acquired selector");
    };
    assert_eq!(name, "mode");
    assert!(matches!(groups[0].text_labels.as_slice(), [label] if label.value.is_null()));
    assert!(groups[1].fallback);
}

#[test]
fn colon_switch_value_dispatch_keeps_the_prefix_before_the_next_yield() {
    let lowered = lower(
        "class Entry {
             static int run(int mode) {
                 int total = 1;
                 return switch (mode) {
                     case 0: total += 4;
                     case 1: yield total;
                     default: yield 20;
                 };
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original result frame");
    };
    let [Action::Let { .. }, Action::Dispatch { selector: Node::Var { name }, groups, .. }] =
        steps.as_slice() else {
        panic!("expected the local and the original dispatch");
    };
    assert_eq!(name, "mode");
    assert_eq!(groups[0].labels, [0]);
    assert!(groups[0].falls_through);
    assert!(matches!(groups[0].body.as_slice(), [Action::AssignLocal { name, .. }] if name == "total"));
    assert_eq!(groups[1].labels, [1]);
    assert!(!groups[1].falls_through);
    assert!(matches!(groups[1].body.as_slice(), [Action::Return { value: Node::Var { name } }] if name == "total"));
    assert!(groups[2].fallback);
}

#[test]
fn switch_enum_handoff_preserves_member_identity_and_nominal_type() {
    let lowered = lower(
        "enum Mode { EARLY, LATE }
         class Entry {
             static int run(boolean early) {
                 Mode mode = early ? Mode.EARLY : Mode.LATE;
                 return switch (mode) {
                     case EARLY -> 5;
                     case LATE -> 7;
                 };
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the entry action frame");
    };
    let [
        Action::Let { value: Node::If { then, otherwise, .. }, .. },
        Action::Dispatch { groups, enum_selector: true, .. },
    ] = steps.as_slice() else {
        panic!("expected the source choice and enum dispatch");
    };
    let Node::AssemblyReference { identity: early, nominal, .. } = then.as_ref() else {
        panic!("expected the first declared enum member");
    };
    let Node::AssemblyReference { identity: late, nominal: other_nominal, .. } = otherwise.as_ref() else {
        panic!("expected the second declared enum member");
    };
    assert_eq!(nominal, "Mode");
    assert_eq!(nominal, other_nominal);
    assert_ne!(early, late);
    assert_eq!(groups[0].reference_labels.as_slice(), [then.as_ref().clone()]);
    assert_eq!(groups[1].reference_labels.as_slice(), [otherwise.as_ref().clone()]);
}

#[test]
fn switch_colon_local_uses_one_slot_across_labels() {
    let lowered = lower(
        "class Entry {
             static int run(int mode) {
                 switch (mode) {
                     case 0: final int adjustment;
                     default: adjustment = 7; return adjustment;
                 }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original switch frame");
    };
    let [Action::Scope { body }] = steps.as_slice() else {
        panic!("expected the switch-local scope");
    };
    let [Action::DeclareLocal { name }, Action::Dispatch { groups, .. }] = body.as_slice() else {
        panic!("expected one pending local and the original dispatch");
    };
    assert_eq!(name, "adjustment");
    assert!(groups[0].body.is_empty());
    assert!(groups[0].falls_through);
    assert!(groups[1].fallback);
    assert!(matches!(groups[1].body.as_slice(), [
        Action::AssignLocal { name: assigned, .. },
        Action::Return { value: Node::Var { name: read } },
    ] if assigned == name && read == name));
}

#[test]
fn switch_colon_local_requires_assignment_on_direct_entry() {
    let result = lower_at(
        "class Entry {
             static int run(int mode) {
                 switch (mode) {
                     default: int adjustment = 3;
                     case 1: return adjustment;
                 }
             }
         }",
        "src/Entry.java#Entry.run",
    );
    let Err(error) = result else {
        panic!("the direct case entry must not read the skipped initializer");
    };
    assert!(error.contains("local adjustment must be assigned before it is read"), "{error}");
}

#[test]
fn switch_colon_local_blocks_overlapping_declarations() {
    let result = lower_at(
        "class Entry {
             static int run(int mode) {
                 switch (mode) {
                     default: int adjustment = 3; break;
                     case 1: int adjustment = 7; return adjustment;
                 }
                 return 0;
             }
         }",
        "src/Entry.java#Entry.run",
    );
    let Err(error) = result else {
        panic!("both colon labels are part of the same lexical block");
    };
    assert!(error.contains("duplicate local declaration adjustment"), "{error}");
}

#[test]
fn switch_value_arm_keeps_the_conditional_throw_before_the_yield() {
    let lowered = lower(
        "class Entry {
             static int run(int mode, boolean approved) {
                 return switch (mode) {
                     case 0 -> {
                         if (!approved) throw new IllegalArgumentException(\"approval required\");
                         yield 10;
                     }
                     default -> 20;
                 };
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original switch dispatch");
    };
    let [Action::Dispatch { selector: Node::Var { name }, groups, .. }] = steps.as_slice() else {
        panic!("expected dispatch on the source mode");
    };
    assert_eq!(name, "mode");
    assert!(matches!(groups[0].body.as_slice(), [
        Action::Branch { condition: Node::Not { value }, yes, no }, Action::Return { .. }
    ] if matches!(value.as_ref(), Node::Var { name } if name == "approved")
        && matches!(yes.as_slice(), [Action::Throw { class, payload: Some(_) }]
            if class == "java.lang.IllegalArgumentException")
        && no.is_empty()));
    assert!(matches!(groups[1].body.as_slice(), [Action::Return { .. }]));
}

#[test]
fn nested_switch_break_and_continue_keep_their_lexical_targets() {
    let lowered = lower(
        "class Entry {
             static int run(boolean active, boolean bypass, int mode) {
                 while (active) {
                     switch (mode) {
                         case 0 -> { if (bypass) break; continue; }
                         default -> { }
                     }
                     break;
                 }
                 return 1;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the surrounding while loop");
    };
    let [Action::BoundedLoop { body, .. }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected the loop and following return");
    };
    let [Action::Dispatch { groups, .. }, Action::LeaveRegion { target: RegionExit::LoopBreak }] =
        body.as_slice() else {
        panic!("expected the outer break to leave the loop");
    };
    assert!(matches!(groups[0].body.as_slice(), [
        Action::Branch { yes, .. }, Action::LeaveRegion { target: RegionExit::LoopNext },
    ] if matches!(yes.as_slice(), [Action::LeaveRegion { target: RegionExit::Switch }])));
}

#[test]
fn qualified_platform_string_dispatch_survives_a_project_string_type() {
    let lowered = lower(
        "class String { int priority; }
         class Entry {
             static int run(java.lang.String selector) {
                 return switch (selector) {
                     case \"urgent\" -> 2;
                     default -> 0;
                 };
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original text dispatch");
    };
    let [Action::Dispatch { selector: Node::Var { name }, groups, .. }] = steps.as_slice() else {
        panic!("expected dispatch on the source text parameter");
    };
    assert_eq!(name, "selector");
    assert_eq!(groups[0].text_labels.len(), 1);
    assert!(groups[1].fallback);
}

#[test]
fn switch_constant_integer_quotient_supplies_the_truncated_dispatch_label() {
    let lowered = lower(
        "class Entry {
             static int run(int selector) {
                 return switch (selector) {
                     case -7 / 2 -> 6;
                     default -> 1;
                 };
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original switch dispatch");
    };
    let [Action::Dispatch { selector: Node::Var { name }, groups, .. }] = steps.as_slice() else {
        panic!("expected dispatch on the source selector");
    };
    assert_eq!(name, "selector");
    assert_eq!(groups[0].labels, [-3]);
    assert!(groups[1].fallback);
}

#[test]
fn acquired_loop_start_keeps_one_linked_invocation_in_setup() {
    let lowered = lower(
        "class Entry {
             static int start() { return 2; }
             static int run() {
                 int sum = 0;
                 for (var i = start(); i < 4; i++) sum += i;
                 return sum;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected loop in the original entry frame");
    };
    let [_, Action::BoundedLoop { acquired_bound: Some(bound), setup, condition, .. }, _] =
        steps.as_slice() else {
        panic!("expected the bound to depend on the acquired source counter");
    };
    let [Action::Let { name, value: Node::Invoke { function, args } }] = setup.as_slice() else {
        panic!("the source initializer runs exactly once in setup");
    };
    assert_eq!(name, "i");
    assert!(function.ends_with(".start") && args.is_empty());
    assert_eq!(bound.counter, *name);
    assert_eq!(bound.step, 1);
    assert_eq!(bound.limit, normalizer_ir::carrier::AcquiredLoopLimit::FixedEnd {
        end: 4,
        inclusive: false,
        limits: (i64::from(i32::MIN), i64::from(i32::MAX)),
    });
    assert!(matches!(condition, Node::Lt { left, .. }
        if matches!(left.as_ref(), Node::Var { name: tested } if tested == name)));
}

#[test]
fn resource_release_keeps_the_bound_default_or_unavailable_call_in_ir() {
    let inherited = lower(
        "interface Closing extends AutoCloseable { default void close() {} }
         class Lease implements Closing {}
         class Entry {
             static int run() {
                 try (Lease lease = new Lease()) { return 1; }
             }
         }",
    );
    let Node::Action { steps, .. } = &inherited.functions[&inherited.entry].body else {
        panic!("expected the protected resource");
    };
    let [Action::ResourceScope { setup, present, release, body, .. }] = steps.as_slice() else {
        panic!("expected resource acquisition, body and release");
    };
    assert!(matches!(present, Node::ReferencePresent { value }
        if matches!(value.as_ref(), Node::Var { name } if name == "lease")));
    assert!(matches!(setup.as_slice(), [Action::Let { name, .. }] if name == "lease"));
    assert!(matches!(body.as_slice(), [Action::Return { .. }]));
    assert!(matches!(release, Node::InvokeObject { function, args }
        if function.contains("Closing.close")
            && matches!(args.as_slice(), [Node::Var { name }] if name == "lease")));

    let native = lower(
        "class Lease implements AutoCloseable { public native void close(); }
         class Entry {
             static int run() {
                 try (Lease lease = new Lease()) { return 1; }
             }
         }",
    );
    let Node::Action { steps, .. } = &native.functions[&native.entry].body else {
        panic!("expected the original resource scope");
    };
    assert!(matches!(steps.as_slice(), [Action::ResourceScope {
        release: Node::UnavailableCall { target, operands, .. }, ..
    }] if target == "Lease.close"
        && matches!(operands.as_slice(), [Node::Var { name }] if name == "lease")));
}

#[test]
fn nullable_resource_delivers_the_conditional_initializer_and_presence_test() {
    let lowered = lower(
        "class Lease implements AutoCloseable { public void close() {} }
         class Entry {
             static int run(boolean leased) {
                 try (var lease = leased ? new Lease() : null) { return 1; }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the resource scope");
    };
    let [Action::ResourceScope { setup, present, body, release, .. }] = steps.as_slice() else {
        panic!("expected acquisition and release in one resource scope");
    };
    assert!(matches!(setup.as_slice(), [Action::Let { name, value: Node::If { cond, otherwise, .. } }]
        if name == "lease" && matches!(cond.as_ref(), Node::Var { name } if name == "leased")
            && matches!(otherwise.as_ref(), Node::Const(value) if value.value.is_null())));
    assert!(matches!(present, Node::ReferencePresent { value }
        if matches!(value.as_ref(), Node::Var { name } if name == "lease")));
    assert!(matches!(body.as_slice(), [Action::Return { .. }]));
    assert!(matches!(release, Node::InvokeObject { args, .. }
        if matches!(args.as_slice(), [Node::Var { name }] if name == "lease")));
}

#[test]
fn source_and_platform_homonyms_keep_distinct_exception_classes_in_ir() {
    let lowered = lower(
        "class IllegalArgumentException extends RuntimeException {}
         class Entry {
             static int run(boolean source) {
                 try {
                     if (source) throw new IllegalArgumentException();
                     throw new java.lang.IllegalArgumentException();
                 } catch (IllegalArgumentException local) { return 12; }
                   catch (java.lang.IllegalArgumentException platform) { return 4; }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected exception handling in the original entry frame");
    };
    let [Action::Handle { body, handlers }] = steps.as_slice() else {
        panic!("expected both source throws in the protected region");
    };
    let [Action::Branch { yes, .. }, Action::Throw { class, .. }] = body.as_slice() else {
        panic!("expected separate source and platform throw sites");
    };
    assert_eq!(handlers.len(), 2);
    assert_eq!(handlers[0].classes, ["IllegalArgumentException"]);
    assert_eq!(handlers[1].classes, ["java.lang.IllegalArgumentException"]);
    assert!(matches!(yes.as_slice(), [Action::Throw { class, .. }]
        if class == "IllegalArgumentException"));
    assert_eq!(class, "java.lang.IllegalArgumentException");
}

#[test]
fn existing_resource_has_no_setup_and_releases_the_original_local() {
    let lowered = lower(
        "class Lease implements AutoCloseable {
             int units;
             public void close() { units += 1; }
         }
         class Entry {
             static int run() {
                 Lease lease = new Lease();
                 try (lease) { lease.units = 4; }
                 return lease.units;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the local declaration and protected resource");
    };
    let [Action::Let { name, .. }, Action::ResourceScope { setup, present, release, .. }, Action::Return { .. }] =
        steps.as_slice()
    else {
        panic!("expected resource scope between the original declaration and return");
    };
    assert!(setup.is_empty());
    assert!(matches!(present, Node::ReferencePresent { value }
        if matches!(value.as_ref(), Node::Var { name: tested } if tested == name)));
    assert!(matches!(release, Node::InvokeObject { function, args }
        if function.contains("Lease.close")
            && matches!(args.as_slice(), [Node::Var { name: receiver }] if receiver == name)));
}

#[test]
fn field_while_retains_its_heap_test_stores_and_final_cleanup() {
    use normalizer_ir::carrier::AcquiredLoopLimit;

    let lowered = lower(
        "class Stock { int units = 3; }
         class Entry {
             static int run() {
                 Stock stock = new Stock();
                 int total = 0;
                 try {
                     while (stock.units > 0) {
                         stock.units -= 1;
                         total += 2;
                     }
                     return total;
                 } finally { total += 1; }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected original method frame");
    };
    let [_, _, Action::Unwind { protected, cleanup }] = steps.as_slice() else {
        panic!("expected the allocated stock and the protected loop");
    };
    let [Action::BoundedLoop { acquired_bound: Some(bound), setup, condition, body, update, .. }, Action::Return { .. }] =
        protected.as_slice() else {
        panic!("the source loop and return must stay inside the protected region");
    };
    assert_eq!(bound.counter, "stock");
    assert_eq!(bound.step, -1);
    assert_eq!(bound.limit, AcquiredLoopLimit::FixedFieldEnd {
        field: "units".into(), end: 0, inclusive: false,
        limits: (i64::from(i32::MIN), i64::from(i32::MAX)),
    });
    assert!(setup.is_empty() && update.is_empty());
    assert!(matches!(condition, Node::Gt { left, .. }
        if matches!(left.as_ref(), Node::ObjectField { field, .. } if field == "units")));
    assert!(matches!(body.as_slice(), [Action::Scope { body: store }, Action::AssignLocal { name, .. }]
        if name == "total" && matches!(store.as_slice(),
            [Action::Let { value: Node::Var { name: receiver }, .. }, Action::StoreObjectField { field, .. }]
            if receiver == "stock" && field == "units")));
    assert!(matches!(cleanup.as_slice(), [Action::AssignLocal { name, .. }] if name == "total"));
}

#[test]
fn symbolic_while_keeps_the_original_test_and_body_with_last_iteration_evidence() {
    use normalizer_ir::carrier::AcquiredLoopLimit;
    let lowered = lower(
        "class Entry {
             static int run(int limit) {
                 int i = 0;
                 int value = 0;
                 while (i < limit) {
                     value = 1 + (i < 2 ? 1 : 2);
                     i = i + 1;
                 }
                 return value;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source locals and loop");
    };
    let [_, _, Action::BoundedLoop {
        acquired_bound: Some(bound), condition: Node::Lt { left, right },
        body, setup, update, ..
    }, _] = steps.as_slice() else {
        panic!("expected the original pre-test and local writes to reach IR");
    };
    assert_eq!(bound.counter, "i");
    assert_eq!(bound.limit, AcquiredLoopLimit::LastIteration { upper: "limit".into() });
    assert!(matches!(left.as_ref(), Node::Var { name } if name == "i"));
    assert!(matches!(right.as_ref(), Node::Var { name } if name == "limit"));
    assert!(setup.is_empty() && update.is_empty());
    assert!(matches!(body.as_slice(), [
        Action::AssignLocal { name: value, value: Node::Add { .. } },
        Action::AssignLocal { name: counter, value: Node::Add { .. } },
    ] if value == "value" && counter == "i"));
}

#[test]
fn integer_sum_keeps_the_original_induction_in_ir() {
    use normalizer_ir::carrier::AcquiredLoopLimit;
    let lowered = lower(
        "class Entry {
             static long run(int hi) {
                 long total = 0;
                 for (int i = 0; i < hi; i++) total += i;
                 return total;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source entry");
    };
    let [_, Action::BoundedLoop {
        acquired_bound: Some(bound), setup, condition, update, body, ..
    }, _] = steps.as_slice() else {
        panic!("expected the original loop and acquired interval");
    };
    assert_eq!(bound.counter, "i");
    assert_eq!(bound.step, 1);
    assert_eq!(bound.limit, AcquiredLoopLimit::IntegerSum {
        upper: "hi".into(), accumulator: "total".into(),
    });
    assert!(matches!(setup.as_slice(), [Action::Let { name, value: Node::Const(_) }] if name == "i"));
    assert!(matches!(condition, Node::Lt { left, right }
        if matches!(left.as_ref(), Node::Var { name } if name == "i")
            && matches!(right.as_ref(), Node::Var { name } if name == "hi")));
    assert!(matches!(body.as_slice(), [Action::AssignLocal { name, value: Node::Add { left, right } }]
        if name == "total" && matches!(left.as_ref(), Node::Var { name } if name == "total")
            && matches!(right.as_ref(), Node::Var { name } if name == "i")));
    assert!(matches!(update.as_slice(), [Action::AssignLocal { name, value: Node::Add { .. } }] if name == "i"));
}

#[test]
fn an_inner_zero_trip_loop_keeps_its_outer_counter_write() {
    let lowered = lower(
        "class Entry {
             static int run() {
                 int trips = 0;
                 for (int i = 0; i < 3; i++) {
                     for (i = 3; i < 3; i++) trips += 10;
                     trips += 1;
                 }
                 return trips;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source entry frame");
    };
    let [_, Action::ClosedInductionLoop { body, .. }, _] = steps.as_slice() else {
        panic!("expected the outer induction to observe the inner write");
    };
    let [Action::BoundedLoop { max_iterations: 0, setup, condition, body, .. }, Action::AssignLocal { name, .. }] =
        body.as_slice() else {
        panic!("expected the inner loop before the outer accumulation");
    };
    assert_eq!(name, "trips");
    assert!(matches!(setup.as_slice(), [Action::AssignLocal { name, value: Node::Const(value) }]
        if name == "i" && value.value.as_lit().is_some_and(|n| n.as_integer().is_some_and(|n| n == 3.into()))));
    assert!(matches!(condition, Node::Lt { .. }));
    assert!(matches!(body.as_slice(), [Action::AssignLocal { name, .. }] if name == "trips"));
}

#[test]
fn entry_state_induction_keeps_the_native_read_and_each_source_write() {
    let lowered = lower_at(
        "import normalizer.intrinsics.N;
         class Entry {
             @N.EntryState int a;
             static final Entry INSTANCE = new Entry();
             int run() {
                 int total = 0;
                 for (this.a = 0; 10 != this.a; this.a = this.a + 1) total += 1;
                 return total;
             }
         }",
        "src/Entry.java#Entry.INSTANCE.run",
    ).expect("Java must deliver the entry-state loop");
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source entry frame");
    };
    let [_, Action::BoundedLoop { max_iterations: 10, setup, condition, update, body, .. }, _] =
        steps.as_slice() else {
        panic!("expected the bounded induction on entry state");
    };
    assert!(matches!(setup.as_slice(), [Action::WriteState { target, value: Node::Const(_) }]
        if target.as_slice() == ["a"]));
    assert!(matches!(condition, Node::Not { value }
        if matches!(value.as_ref(), Node::Eq { right, .. }
            if matches!(right.as_ref(), Node::ReadState { path } if path.as_slice() == ["a"]))));
    assert!(matches!(update.as_slice(), [
        Action::WriteState { target, value: Node::Add { left, .. } }
    ] if target.as_slice() == ["a"]
        && matches!(left.as_ref(), Node::ReadState { path } if path.as_slice() == ["a"])));
    assert!(matches!(body.as_slice(), [Action::AssignLocal { name, .. }] if name == "total"));
}

#[test]
fn field_induction_keeps_the_final_holder_link_at_each_access() {
    let lowered = lower(
        "class Counter { int position; }
         class Holder {
             final Counter counter;
             Holder(Counter counter) { this.counter = counter; }
         }
         class Entry {
             static int run() {
                 Holder holder = new Holder(new Counter());
                 int total = 0;
                 for (holder.counter.position = 0;
                      holder.counter.position < 3; holder.counter.position++) {
                     total += holder.counter.position;
                 }
                 return total;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source field loop");
    };
    let [.., Action::BoundedLoop { max_iterations: 3, setup, condition, update, .. }, _] =
        steps.as_slice() else {
        panic!("expected the original initialized field induction");
    };
    let holder_link = |node: &Node| matches!(node, Node::ObjectField { object, field, .. }
        if field == "counter" && matches!(object.as_ref(), Node::Var { name } if name == "holder"));
    assert!(matches!(setup.as_slice(), [Action::StoreObjectField { object, field, .. }]
        if field == "position" && holder_link(object)));
    assert!(matches!(condition, Node::Lt { left, .. } if matches!(left.as_ref(),
        Node::ObjectField { object, field, .. } if field == "position" && holder_link(object))));
    assert!(matches!(update.as_slice(), [Action::StoreObjectField { object, field, .. }]
        if field == "position" && holder_link(object)));
}

#[test]
fn field_progress_loop_keeps_the_cursor_and_progress_in_their_source_slots() {
    let lowered = lower(
        "class Cursor { int next; }
         class Progress { int done; }
         class Entry {
             static int run(boolean resumed) {
                 Cursor cursor = new Cursor();
                 Progress progress = new Progress();
                 progress.done = resumed ? 1 : 0;
                 int result = 0;
                 for (cursor.next = 1; progress.done < 3; cursor.next++) {
                     result += cursor.next;
                     progress.done += 1;
                 }
                 return result;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source field loop");
    };
    let [.., Action::ClosedInductionLoop { setup, condition, update, body, .. }, Action::Return { .. }] =
        steps.as_slice() else {
        panic!("expected separate progress and cursor actions");
    };
    assert!(matches!(setup.as_slice(), [
        Action::RequirePrivateAlias { references: cursor },
        Action::RequirePrivateAlias { references: progress },
        Action::StoreObjectField { field, .. },
    ] if field == "next"
        && cursor.iter().all(|node| matches!(node, Node::Var { name } if name == "cursor"))
        && progress.iter().all(|node| matches!(node, Node::Var { name } if name == "progress"))));
    assert!(matches!(condition, Node::Lt { left, .. }
        if matches!(left.as_ref(), Node::ObjectField { field, .. } if field == "done")));
    assert!(matches!(update.as_slice(), [Action::StoreObjectField { field, .. }] if field == "next"));
    let [Action::AssignLocal { name, .. }, Action::Scope { body: progress_store }] = body.as_slice() else {
        panic!("expected the original accumulation and progress assignment");
    };
    assert_eq!(name, "result");
    assert!(matches!(progress_store.as_slice(), [
        Action::Let { name: captured, value: Node::Var { name: receiver } },
        Action::StoreObjectField { object: Node::Var { name }, field, .. },
    ] if receiver == "progress" && name == captured && field == "done"));
}

#[test]
fn inactive_induction_tail_keeps_the_original_test_and_continues() {
    let lowered = lower(
        "class Entry {
             static int run(int limit) {
                 int sum = 0;
                 for (int i = 0; i < limit; i++) {
                     if (i < 2) continue;
                     if (i > 4) continue;
                     sum += i;
                 }
                 return sum;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source entry frame");
    };
    let [_, Action::ClosedInductionLoop {
        max_iterations: 5, inactive_tail: Some(Node::Gt { .. }), condition, body, update, ..
    }, _] = steps.as_slice() else {
        panic!("expected a separate certificate for the inactive tail");
    };
    assert!(matches!(condition, Node::Lt { right, .. }
        if matches!(right.as_ref(), Node::Var { name } if name == "limit")));
    let [Action::Branch { yes: before, .. }, Action::Branch { yes: after, .. },
        Action::AssignLocal { name, .. }] = body.as_slice() else {
        panic!("expected both original continue regions before the contribution");
    };
    assert_eq!(name, "sum");
    for branch in [before, after] {
        assert!(matches!(branch.as_slice(), [Action::LeaveRegion { target: RegionExit::LoopNext }]));
    }
    assert!(matches!(update.as_slice(), [Action::AssignLocal { name, .. }] if name == "i"));
}

#[test]
fn forward_counter_write_keeps_the_branch_and_native_update() {
    let lowered = lower(
        "class Entry {
             static int run(boolean skip) {
                 int total = 0;
                 for (int i = 0; i < 4; i++) {
                     total += i;
                     if (i == 0) { if (skip) i = 1; }
                 }
                 return total;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source entry frame");
    };
    let [_, Action::ClosedInductionLoop {
        max_iterations: 4, max_updates: 4, condition, update, body, ..
    }, _] = steps.as_slice() else {
        panic!("expected all continuing domains of the original induction");
    };
    assert!(matches!(condition, Node::Lt { left, .. }
        if matches!(left.as_ref(), Node::Var { name } if name == "i")));
    let [Action::AssignLocal { name, .. }, Action::Branch { yes, .. }] = body.as_slice() else {
        panic!("expected the original accumulation and branch");
    };
    assert_eq!(name, "total");
    assert!(matches!(yes.as_slice(), [Action::Branch {
        condition: Node::Var { name }, yes, ..
    }] if name == "skip"
        && matches!(yes.as_slice(), [Action::AssignLocal { name, .. }] if name == "i")));
    assert!(matches!(update.as_slice(), [Action::AssignLocal { name, .. }] if name == "i"));
}

#[test]
fn headerless_induction_keeps_the_call_before_the_body_break() {
    let lowered = lower(
        "class Entry {
             static int addend(int i) { return i + 2; }
             static int run() {
                 int total = 0;
                 for (int i = 0; ; i++) {
                     total = addend(i) + total;
                     if (i == 3) break;
                 }
                 return total;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the entry loop frame");
    };
    let [_, Action::ClosedInductionLoop { condition, body, update, .. }, _] = steps.as_slice() else {
        panic!("expected finite execution of the original body");
    };
    assert!(matches!(condition, Node::Const(value) if value.value.as_bool() == Some(true)));
    let [
        Action::AssignLocal { name, value: Node::Add { left, right } },
        Action::Branch { yes, .. },
    ] = body.as_slice() else {
        panic!("expected the source assignment before the conditional break");
    };
    assert_eq!(name, "total");
    assert!(matches!(left.as_ref(), Node::Invoke { function, .. } if function.ends_with(".addend")));
    assert!(matches!(right.as_ref(), Node::Var { name } if name == "total"));
    assert!(matches!(yes.as_slice(), [Action::LeaveRegion { target: RegionExit::LoopBreak }]));
    assert!(matches!(update.as_slice(), [Action::AssignLocal { name, .. }] if name == "i"));
}

#[test]
fn explicit_decimal_cast_keeps_its_acquired_operand_and_signed_target() {
    use normalizer_ir::carrier::WordWidth;

    for (target, width) in [("int", WordWidth::Int32), ("long", WordWidth::Int64)] {
        let entry = lower(&format!(
            "class Entry {{
                static double allocation() {{ return -2.75; }}
                static {target} run(boolean capped) {{
                    double amount = capped ? 3000000000.0 : allocation();
                    return ({target}) amount;
                }}
            }}"
        ));
        let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
            panic!("expected the source local and return");
        };
        let [Action::Let { value: Node::If { otherwise, .. }, .. }, Action::Return {
            value: Node::DecimalToSignedInteger { value, width: target },
        }] = steps.as_slice() else {
            panic!("expected the conditional local and explicit cast");
        };
        assert!(matches!(otherwise.as_ref(), Node::Invoke { function, .. } if function.ends_with(".allocation")));
        assert!(matches!(value.as_ref(), Node::Var { name } if name == "amount"));
        assert_eq!(*target, width);
    }
}

#[test]
fn an_exact_floating_counter_preserves_its_storage_comparison_and_update() {
    use normalizer_ir::carrier::ExactDecimalOperator;
    let lowered = lower(
        "class Entry {
             static int run() {
                 double i = 0.0;
                 int sum = 0;
                 for (i = 0; i < 3; i++) sum += 2;
                 return sum;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source locals");
    };
    let [_, _, Action::BoundedLoop { max_iterations: 3, setup, condition, update, body, .. }, _] =
        steps.as_slice() else {
            panic!("expected the bounded source loop");
        };
    assert!(matches!(setup.as_slice(),
        [Action::AssignLocal { name, value: Node::WidenInteger { .. } }] if name == "i"));
    assert!(matches!(condition,
        Node::ExactDecimalBinary { operator: ExactDecimalOperator::Lt, left, right }
            if matches!(left.as_ref(), Node::Var { name } if name == "i")
                && matches!(right.as_ref(), Node::WidenInteger { .. })));
    assert!(matches!(update.as_slice(),
        [Action::AssignLocal { name, value: Node::ExactDecimalBinary { operator: ExactDecimalOperator::Add, .. } }]
            if name == "i"));
    assert!(matches!(body.as_slice(), [Action::AssignLocal { name, .. }] if name == "sum"));
}

#[test]
fn zero_or_one_trip_comparisons_remain_executable_loop_conditions() {
    for (condition_source, trip_limit) in [("3 == i", 1), ("i < i", 0)] {
        let lowered = lower(&format!(
            "class Entry {{
                 static int run() {{
                     int total = 0;
                     for (int i = 3; {condition_source}; i++) total += i;
                     return total;
                 }}
             }}",
        ));
        let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
            panic!("expected the entry loop frame");
        };
        let [_, Action::ClosedInductionLoop {
            max_iterations, condition, body, update, ..
        }, _] = steps.as_slice() else {
            panic!("expected the loop guard, body and update to reach the engine");
        };
        assert_eq!(*max_iterations, trip_limit);
        if trip_limit == 0 {
            assert!(matches!(condition, Node::Lt { left, right }
                if matches!(left.as_ref(), Node::Var { name } if name == "i")
                    && matches!(right.as_ref(), Node::Var { name } if name == "i")));
        } else {
            assert!(matches!(condition, Node::Eq { left, right }
                if matches!(left.as_ref(), Node::Const(_))
                    && matches!(right.as_ref(), Node::Var { name } if name == "i")));
        }
        assert!(matches!(body.as_slice(), [Action::AssignLocal { name, .. }] if name == "total"));
        assert!(matches!(update.as_slice(), [Action::AssignLocal { name, .. }] if name == "i"));
    }
}

#[test]
fn opposing_local_induction_keeps_the_live_bound_in_the_condition() {
    let lowered = lower(
        "class Entry {
             static int run() {
                 int sourceStock = 6;
                 for (int destinationStock = 0; destinationStock < sourceStock; destinationStock++) {
                     sourceStock -= 1;
                 }
                 return sourceStock;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the entry loop frame");
    };
    let [_, Action::ClosedInductionLoop {
        condition: Node::Lt { left, right }, body, update, inactive_tail: None, ..
    }, _] = steps.as_slice() else {
        panic!("expected the original loop comparison and steps");
    };
    assert!(matches!(left.as_ref(), Node::Var { name } if name == "destinationStock"));
    assert!(matches!(right.as_ref(), Node::Var { name } if name == "sourceStock"));
    assert!(matches!(body.as_slice(),
        [Action::AssignLocal { name, value: Node::Sub { .. } }] if name == "sourceStock"));
    assert!(matches!(update.as_slice(), [Action::AssignLocal { name, .. }] if name == "destinationStock"));
}

#[test]
fn fixed_for_break_keeps_the_finally_inside_the_loop_frame() {
    let lowered = lower(
        "class Entry {
             static int run(boolean stop) {
                 int total = 0;
                 for (int i = 0; i < 2; i++) {
                     try {
                         if (stop) break;
                         total += 2;
                     } finally {
                         total += 1;
                     }
                 }
                 return total;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the original loop frame");
    };
    let [Action::Let { .. }, Action::ClosedInductionLoop { body, max_iterations, update, .. }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected a bounded loop that owns its break and update");
    };
    assert_eq!(*max_iterations, 2);
    assert!(matches!(update.as_slice(), [Action::AssignLocal { name, .. }] if name == "i"));
    let [Action::Unwind { protected, cleanup }] = body.as_slice() else {
        panic!("expected cleanup in the loop body");
    };
    assert!(matches!(protected.as_slice(), [Action::Branch { yes, .. }, Action::AssignLocal { .. }]
        if matches!(yes.as_slice(), [Action::LeaveRegion { target: RegionExit::LoopBreak }])));
    assert!(matches!(cleanup.as_slice(), [Action::AssignLocal { name, .. }] if name == "total"));
}

#[test]
fn a_counted_loop_preserves_its_full_header_bound_and_original_break() {
    let lowered = lower(
        "class Entry {
             static int run() {
                 int total = 0;
                 for (int i = 0; i < 300; i++) {
                     if (i == 257) break;
                     total += i;
                 }
                 return total;
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the loop to reach the engine");
    };
    let [Action::Let { .. }, Action::ClosedInductionLoop {
        max_iterations, condition, update, body, ..
    }, Action::Return { .. }] = steps.as_slice() else {
        panic!("expected counted induction between initialization and return");
    };
    assert_eq!(*max_iterations, 300);
    assert!(matches!(condition, Node::Lt { .. }));
    assert!(matches!(update.as_slice(), [Action::AssignLocal { name, .. }] if name == "i"));
    assert!(matches!(body.as_slice(),
        [Action::Branch { yes, .. }, Action::AssignLocal { name, .. }]
        if name == "total" && matches!(yes.as_slice(),
            [Action::LeaveRegion { target: RegionExit::LoopBreak }])));
}

#[test]
fn a_conditionless_for_keeps_its_first_body_and_abrupt_completion_in_ir() {
    let lowered = lower(
        "interface Reader { int get(int value); }
         class Entry {
             static int run(boolean valid, int input) {
                 Reader reader = value -> value + 1;
                 for (;;) {
                     if (valid) return reader.get(input);
                     throw new IllegalArgumentException();
                 }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the loop to reach the engine");
    };
    let [Action::BoundedLoop { max_iterations, setup, condition, update, body, .. }] = steps.as_slice()
    else {
        panic!("expected a single loop that retains its original body");
    };
    assert_eq!(*max_iterations, 1);
    assert!(setup.is_empty() && update.is_empty());
    assert!(matches!(condition, Node::Const(value) if value.value.as_bool() == Some(true)));
    assert!(matches!(body.as_slice(),
        [Action::Branch { condition: Node::Var { name }, yes, .. }, Action::Throw { .. }]
        if name == "valid" && matches!(yes.as_slice(),
            [Action::Return { value: Node::Invoke { args, .. } }]
            if matches!(args.as_slice(), [Node::Var { name }] if name == "input"))));
}

#[test]
fn a_local_sam_alias_passes_the_original_bound_receiver_snapshot() {
    let lowered = lower(
        "interface Reader { int get(int value); }
         class Rate {
             final int base;
             Rate(int base) { this.base = base; }
             int quote(int value) { return base + value; }
         }
         class Entry {
             static int run(int input) {
                 Rate rate = new Rate(2);
                 Reader original = rate::quote;
                 Reader alias = original;
                 rate = new Rate(8);
                 return alias.get(input);
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the source bindings and invocation");
    };
    let [Action::Let { name: receiver, .. },
        Action::Let { name: snapshot, value: Node::Var { name: source } },
        Action::Branch { .. },
        Action::AssignLocal { name: reassigned, .. },
        Action::Return { value: Node::Invoke { args, .. } }] = steps.as_slice()
    else {
        panic!("expected one snapshot, the later receiver write and the alias call");
    };
    assert_eq!(receiver, "rate");
    assert_eq!(source, receiver);
    assert_eq!(reassigned, receiver);
    assert!(matches!(args.as_slice(), [Node::Var { name: argument }, Node::Var { name: captured }]
        if argument == "input" && captured == snapshot));
}

#[test]
fn native_short_circuit_keeps_the_local_update_behind_its_ir_guard() {
    let lowered = lower(
        "class Entry {
            static int run(boolean flag, int start) {
                int value = start;
                boolean result = flag && (value++ > 0);
                return value;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the branch may change a local slot");
    };
    let [Action::Let { .. }, Action::Let {
        value: Node::If {
            cond,
            then,
            otherwise,
        },
        ..
    }, Action::Return { .. }] = steps.as_slice()
    else {
        panic!("expected the source guard and the later local read: {steps:?}");
    };
    assert!(matches!(cond.as_ref(), Node::Var { name } if name == "flag"));
    assert!(matches!(then.as_ref(), Node::Gt { left, .. }
        if matches!(left.as_ref(), Node::UpdateIntegerLocal { name, delta: 1, yields_new: false, storage: None } if name == "value")));
    assert!(
        matches!(otherwise.as_ref(), Node::Const(value) if value.value.as_bool() == Some(false))
    );
}

#[test]
fn pattern_matching_guards_the_short_circuit_operand_and_exports_the_binding() {
    let lowered = lower(
        "class Entry {
            static boolean keep(String matched, boolean enabled) { return enabled; }
            static String run(boolean ready, boolean enabled) {
                Object label = ready ? \"available\" : null;
                if (!(label instanceof String text && keep(text, enabled))) return \"\";
                return text;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the guarded binding before the final return");
    };
    let [Action::Let { .. }, Action::Let {
        name: captured,
        value: Node::Var { name: source },
    }, Action::PatternBranch {
        condition: Node::Not {
            value: match_condition,
        },
        export,
        ..
    }, Action::Return {
        value: Node::Var { name: result },
    }] = steps.as_slice()
    else {
        panic!("expected one acquisition, a short-circuit rejection and the exported read");
    };
    assert_eq!(source, "label");
    assert_eq!(result, "text");
    assert_eq!(export.as_ref(), Some(&("text".into(), false)));
    let Node::If {
        cond,
        then,
        otherwise,
    } = match_condition.as_ref()
    else {
        panic!("the type test must guard operand evaluation");
    };
    assert!(matches!(cond.as_ref(), Node::WideTextTest { value }
        if matches!(value.as_ref(), Node::Var { name } if name == captured)));
    assert!(
        matches!(otherwise.as_ref(), Node::Const(value) if value.value.as_bool() == Some(false))
    );
    let Node::LetValue {
        name,
        initializer,
        body,
        ..
    } = then.as_ref()
    else {
        panic!("the short-circuit operand must use a matched text slot");
    };
    assert_eq!(name, "text");
    assert!(
        matches!(initializer.as_ref(), Node::WideTextProjection { value }
        if matches!(value.as_ref(), Node::Var { name } if name == captured))
    );
    assert!(
        matches!(body.as_ref(), Node::Invoke { function, args } if function == "Entry.keep"
        && matches!(args.as_slice(), [Node::Var { name: bound }, Node::Var { name: enabled }]
            if bound == "text" && enabled == "enabled"))
    );
}

#[test]
fn local_assignment_in_an_operand_is_delivered_as_a_store_and_a_value() {
    let lowered = lower(
        "class Entry {
            static int run(int previous, int replacement) {
                int current = previous;
                return (current = replacement) + current;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the local store and its following read must reach the engine");
    };
    let [Action::Let { name, .. }, Action::Return {
        value: Node::Add { left, right },
    }] = steps.as_slice()
    else {
        panic!("expected a lexical slot and an add with two executable operands");
    };
    assert_eq!(name, "current");
    assert!(matches!(left.as_ref(), Node::AssignLocal { name, value }
        if name == "current" && matches!(value.as_ref(), Node::Var { name } if name == "replacement")));
    assert!(matches!(right.as_ref(), Node::Var { name } if name == "current"));
}

#[test]
fn value_producing_first_assignment_is_delivered_before_the_following_read() {
    let lowered = lower(
        "class Entry {
            static int run(boolean priority) {
                int assigned;
                return (assigned = priority ? 7 : 2) * 10 + assigned;
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the engine must receive the pending slot and its expression store");
    };
    let [Action::DeclareLocal { name }, Action::Return { value: Node::Add { left, right } }] =
        steps.as_slice()
    else {
        panic!("expected a declaration and an ordered return expression: {steps:?}");
    };
    let Node::Mul { left, .. } = left.as_ref() else {
        panic!("the first assignment supplies the multiplication operand");
    };
    assert!(matches!(left.as_ref(), Node::AssignLocal { name: assigned, value }
        if assigned == name && matches!(value.as_ref(), Node::If { .. })));
    assert!(matches!(right.as_ref(), Node::Var { name: read } if read == name));
}

#[test]
fn narrow_compound_local_store_and_result_share_the_conversion() {
    use normalizer_ir::carrier::NarrowIntegerStorage::{SignedByte, UnsignedChar};

    let lowered = lower(
        "class Entry {
            static int run(int increment) {
                byte current = 127;
                current += increment;
                char letter = 65535;
                return current + (letter += increment);
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("the method keeps its sequential local statements");
    };
    let [
        Action::Let { .. },
        Action::AssignLocal { name, value: Node::NarrowInteger { storage: SignedByte, value } },
        Action::Let { .. },
        Action::Return { value: Node::Add { right, .. } },
    ] = steps.as_slice()
    else {
        panic!("expected a write-back node for the byte slot: {steps:?}");
    };
    assert_eq!(name, "current");
    assert!(matches!(value.as_ref(), Node::Add { left, right }
        if matches!(left.as_ref(), Node::Var { name } if name == "current")
            && matches!(right.as_ref(), Node::Var { name } if name == "increment")));
    assert!(matches!(right.as_ref(), Node::AssignLocal { name, value }
        if name == "letter" && matches!(value.as_ref(),
            Node::NarrowInteger { storage: UnsignedChar, value }
                if matches!(value.as_ref(), Node::Add { .. }))));
}

#[test]
fn primitive_varargs_retains_fixed_arguments_and_collects_only_the_tail() {
    let lowered = lower(
        "class Entry {
             static int charge(int base, int... additional) {
                 return base + 10 * additional[0] + additional[1];
             }
             static int run(int base, int first, int second) {
                 return charge(base, first, second);
             }
         }",
    );
    let Node::Invoke { function, args } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the ordinary call with an explicit array argument");
    };
    assert_eq!(function, "Entry.charge");
    let [Node::Var { name: base }, Node::NewIntegerArray { values }] = args.as_slice() else {
        panic!("fixed arguments must precede the variadic array: {args:?}");
    };
    assert_eq!(base, "base");
    assert!(
        matches!(values.as_slice(), [Node::Var { name: first }, Node::Var { name: second }]
        if first == "first" && second == "second")
    );
}

#[test]
fn array_assignment_preserves_the_slot_write_and_the_following_read() {
    let lowered = lower(
        "class Entry {
            static int run(int value) {
                int[] values = new int[] {2};
                return (values[0] = value) + values[0];
            }
        }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected an array allocation and executable operands");
    };
    let [
        Action::Let { name, value: Node::NewIntegerArray { .. } },
        Action::Return { value: Node::Add { left, right } },
    ] = steps.as_slice() else {
        panic!("expected one array allocation followed by the original two operands: {steps:?}");
    };
    assert_eq!(name, "values");
    let Node::AssignArrayElement { array, index, value, out_of_bounds } = left.as_ref() else {
        panic!("expected the left operand to store the original value");
    };
    assert!(matches!(array.as_ref(), Node::Var { name } if name == "values"));
    assert!(matches!(value.as_ref(), Node::Var { name } if name == "value"));
    assert_eq!(out_of_bounds, "java.lang.ArrayIndexOutOfBoundsException");
    let Node::ArrayRead { array: read_array, index: read_index, .. } = right.as_ref() else {
        panic!("expected the right operand to read the same slot after the write");
    };
    assert_eq!(read_array, array);
    assert_eq!(read_index, index);
}

#[test]
fn adjacent_integer_base_guards_hand_off_a_recurrence_on_the_acquired_formal() {
    let entry = lower(
        "class Entry {
            static long run(int units) {
                if (0 >= units) return 7;
                if (2 == units) return 11;
                if (1 >= units) return 9;
                return run(units - 3) + 6;
            }
        }",
    );
    assert!(matches!(
        &entry.functions[&entry.entry].body,
        Node::AffineRecurrence { value, boundary: 0, base: 7, step: 3, increment: 6, positive_bases: None }
            if matches!(value.as_ref(), Node::Var { name } if name == "units")
    ));
}

#[test]
fn a_first_period_price_and_the_decreasing_step_reach_the_engine_together() {
    use normalizer_ir::carrier::RecurrenceBase;

    let entry = lower(
        "class Entry {
            static int run(int units) {
                if (units <= 0) return 2;
                if (units == 1) return 7;
                return run(units - 2) + 3;
            }
        }",
    );
    assert!(matches!(
        &entry.functions[&entry.entry].body,
        Node::AffineRecurrence { value, boundary: 0, base: 2, step: 2, increment: 3, positive_bases: Some(points) }
            if matches!(value.as_ref(), Node::Var { name } if name == "units")
                && points == &[(1, RecurrenceBase::Literal(7))]
    ));
}

#[test]
fn affine_recurrence_keeps_a_shifted_boundary_and_the_first_period_body() {
    use normalizer_ir::carrier::RecurrenceBase;

    let entry = lower("class Entry {
        static int run(int units) {
            if (units + 1 <= 3) return 5;
            if (units == 3) {
                int price = units + 1;
                return price;
            }
            return run(units - 2) + 4;
        }
    }");
    let Node::AffineRecurrence {
        boundary: 2, step: 2, positive_bases: Some(points), ..
    } = &entry.functions[&entry.entry].body else {
        panic!("expected a bound and first-period prices for the acquired argument");
    };
    let [(1, RecurrenceBase::Computed(body))] = points.as_slice() else {
        panic!("expected a source block at the first point above the lower boundary");
    };
    let Node::LetValue { name: units, initializer: point, body: price, .. } = body.as_ref() else {
        panic!("expected the first-period formal");
    };
    assert_eq!(units, "units");
    assert!(matches!(point.as_ref(), Node::Const(_)));
    let Node::LetValue { name, initializer, body, .. } = price.as_ref() else {
        panic!("expected the original local calculation");
    };
    assert_eq!(name, "price");
    assert!(matches!(initializer.as_ref(), Node::Add { left, .. }
        if matches!(left.as_ref(), Node::Var { name } if name == units)));
    assert!(matches!(body.as_ref(), Node::Var { name } if name == "price"));
}

#[test]
fn single_step_recursion_keeps_the_source_guard_and_evaluates_its_argument() {
    let entry = lower("class Entry {
        static int run(int units) {
            if (units <= -2) return 4;
            return run(units - units - 2) + 3;
        }
    }");
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected the source guard and finite continuation");
    };
    assert!(matches!(steps.as_slice(), [
        Action::Branch { yes, no, .. },
        Action::Discard { value: Node::Sub { left, .. } },
        Action::Return { value: Node::Add { .. } },
    ] if matches!(yes.as_slice(), [Action::Return { value: Node::Const(_) }])
        && no.is_empty() && matches!(left.as_ref(), Node::Sub { .. })));
}

#[test]
fn a_field_count_keeps_the_dividend_read_and_divisor_inside_the_loop_body() {
    let entry = lower(
        "class Counter { int position; final int weight = 4; }
         class Entry {
             static int run(int divisor) {
                 Counter cursor = new Counter();
                 int total = 0;
                 for (cursor.position = 0; cursor.position < 3; cursor.position++) {
                     total += cursor.weight / divisor;
                 }
                 return total;
             }
         }",
    );
    let Node::Action { steps, .. } = &entry.functions[&entry.entry].body else {
        panic!("expected a source loop");
    };
    let body = steps.iter().find_map(|action| match action {
        Action::BoundedLoop { body, .. } => Some(body),
        _ => None,
    }).expect("the field header supplies a finite bound");
    let [Action::AssignLocal { value: Node::Add { right, .. }, .. }] = body.as_slice() else {
        panic!("expected one accumulator update: {body:?}");
    };
    assert!(matches!(right.as_ref(),
        Node::IntegerQuotient { left, right, remainder: false, .. }
            if matches!(left.as_ref(), Node::ObjectField { field, .. } if field == "weight")
                && matches!(right.as_ref(), Node::Var { name } if name == "divisor")
    ));
}

#[test]
fn nested_receipt_reads_project_fields_from_one_acquired_record() {
    use normalizer_ir::executable::ValueType;
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
         class Amount { int value; }
         class Packet { Amount amount; }
         class Port { native Packet read(); }
         class Entry {
             @N.External final Port port;
             Entry(Port port) { this.port = port; }
             int run() { return port.read().amount.value; }
         }
         class Beans { static final Entry ENTRY = new Entry(new Port()); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    let ValueType::Record(packet) = entry.ports["Entry.port.read"].returns.resolve().unwrap()
    else { panic!("expected Packet fields") };
    let ValueType::Record(amount) = &packet["amount"] else { panic!("expected Amount fields") };
    assert_eq!(amount["value"], ValueType::Integer);
    let Node::Field { value, name } = &entry.functions[&entry.entry].body
    else { panic!("expected a leaf field") };
    assert_eq!(name, "value");
    assert!(matches!(value.as_ref(), Node::Field { value, name } if name == "amount"
        && matches!(value.as_ref(), Node::ExternalCall { contract, .. } if contract == "Entry.port.read")));
}

#[test]
fn calendar_date_is_an_immutable_port_value() {
    use normalizer_ir::executable::ValueType;
    let entry = lower_assembled(
        "import java.time.LocalDate;
         import normalizer.intrinsics.N;
         class CalendarPort { native LocalDate lookup(LocalDate day); }
         class Entry {
             @N.External final CalendarPort calendar;
             Entry(CalendarPort calendar) { this.calendar = calendar; }
             LocalDate run(LocalDate day) { return calendar.lookup(day); }
         }
         class Beans { static final Entry ENTRY = new Entry(new CalendarPort()); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    let lookup = &entry.ports["Entry.calendar.lookup"];
    assert_eq!(lookup.params[0].typ.resolve().unwrap(), ValueType::CalendarDate);
    assert_eq!(lookup.returns.resolve().unwrap(), ValueType::CalendarDate);
    assert_eq!(entry.context.external_results["Entry.calendar.lookup"], "date");
}

#[test]
fn decimal_port_arguments_and_receipts_keep_their_numeric_ir_type() {
    use normalizer_ir::executable::ValueType;
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
         class Rates { native double quote(double price); }
         class Entry {
             @N.External final Rates rates;
             Entry(Rates rates) { this.rates = rates; }
             double run(double price) { return rates.quote(price); }
         }
         class Beans { static final Entry ENTRY = new Entry(new Rates()); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    let quote = &entry.ports["Entry.rates.quote"];
    assert_eq!(quote.params[0].typ.resolve().unwrap(), ValueType::Decimal);
    assert_eq!(quote.returns.resolve().unwrap(), ValueType::Decimal);
    assert_eq!(entry.context.external_results["Entry.rates.quote"], "number");
}

#[test]
fn nullable_port_text_preserves_its_declared_public_domain() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
         class Client { @N.Nullable native String echo(@N.Nullable String value); }
         class Entry {
             @N.External final Client client;
             Entry(Client client) { this.client = client; }
             @N.Nullable String run(@N.Nullable String value) { return client.echo(value); }
         }
         class Beans { static final Entry ENTRY = new Entry(new Client()); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    assert_eq!(entry.context.external_results["Entry.client.echo"], "text?");
    assert_eq!(entry.context.returns, "text?");
    assert_eq!(entry.ports["Entry.client.echo"].params[0].name, "value");
}

#[test]
fn declared_platform_port_failures_keep_their_canonical_completion_types() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
         class Entry {
             @N.External private final Reader reader;
             Entry(Reader reader) { this.reader = reader; }
             int read(int id) { return reader.fetch(id); }
         }
         class Reader { native int fetch(int id) throws IllegalArgumentException; }
         class Beans { static final Entry ENTRY = new Entry(new Reader()); }",
        "src/Entry.java#Beans.ENTRY.read",
    );
    assert_eq!(entry.ports["Entry.reader.fetch"].throws, ["java.lang.IllegalArgumentException"]);
}

#[test]
fn a_source_helper_on_a_port_class_remains_a_local_function() {
    let entry = lower_assembled(
        "import normalizer.intrinsics.N;
         class Client {
             static int fee() { return 2; }
             native int read(int id);
         }
         class Entry {
             @N.External final Client client;
             Entry(Client client) { this.client = client; }
             int run(int id) { return client.read(id) + Client.fee(); }
         }
         class Beans { static final Entry ENTRY = new Entry(new Client()); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    assert!(entry.functions.contains_key("Client.fee"));
    assert_eq!(entry.ports.keys().collect::<Vec<_>>(), ["Entry.client.read"]);
}

#[test]
fn a_port_default_and_a_native_overload_keep_the_selected_receiver_and_arguments() {
    let source = "import normalizer.intrinsics.N;
        interface Source { default int read(int value) { return value + 7; } }
        class Client implements Source { native int read(long value); }
        class Entry {
            @N.External final Client client;
            @N.External final Client alias;
            Entry(Client client) { this.client = client; this.alias = client; }
            int run(int value) { return (this.client.read(value) + alias.read(value)) + client.read(1L); }
            static int start(int value) { return Beans.ENTRY.run(value); }
        }
        class Beans { static final Entry ENTRY = new Entry(new Client()); }";
    for locator in ["src/Entry.java#Beans.ENTRY.run", "src/Entry.java#Entry.start"] {
        let graph = lower_assembled(source, locator);
        let body = &graph.functions[&graph.entry].body;
        let body = match body {
            Node::InvokeObject { function, .. } => &graph.functions[function].body,
            body => body,
        };
        let Node::Add { left, right } = body else {
            panic!("expected two local calls followed by the native call");
        };
        let Node::Add { left: first, right: second } = left.as_ref() else {
            panic!("expected one source call through each field");
        };
        for call in [first.as_ref(), second.as_ref()] {
            let Node::InvokeObject { function, args } = call else {
                panic!("the default body must receive the assembled object");
            };
            assert!(function.ends_with(":Client:Source.read"));
            assert!(matches!(args.as_slice(),
                [Node::AssemblyReference { identity, nominal, .. }, Node::Var { name }]
                if identity == "Beans.ENTRY:argument:0" && nominal == "Client" && name == "value"));
            assert!(matches!(graph.functions[function].body, Node::Add { .. }));
        }
        let Node::ExternalCall { contract, endpoint, args, .. } = right.as_ref() else {
            panic!("the long overload must remain an external operation");
        };
        assert_eq!(endpoint, "src/Entry.java#Beans.ENTRY.client.read");
        assert!(matches!(args.as_slice(), [Node::Const(_)]));
        assert_eq!(graph.ports.keys().collect::<Vec<_>>(), [contract]);
    }
}

#[test]
fn an_instance_calls_its_lexical_static_helper_with_only_the_source_arguments() {
    let entry = lower_assembled(
        "class Entry {
            static int fee(int amount) { return amount + 1; }
            int run(int amount) { return fee(amount); }
         }
         class Beans { static final Entry ENTRY = new Entry(); }",
        "src/Entry.java#Beans.ENTRY.run",
    );
    assert!(matches!(&entry.functions[&entry.entry].body,
        Node::Invoke { function, args } if function == "Entry.fee"
            && matches!(args.as_slice(), [Node::Var { name }] if name == "amount")
    ));
}

#[test]
fn object_to_long_cast_keeps_the_operand_and_distinct_exceptions_inside_try() {
    let lowered = lower(
        "class Entry {
             static long run() {
                 Object stored = null;
                 try { return (long) stored; }
                 catch (NullPointerException missing) { return 1; }
                 catch (java.lang.ClassCastException differentType) { return 2; }
             }
         }",
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the declaration and try body");
    };
    let [Action::Let { name, .. }, Action::Handle { body, handlers }] = steps.as_slice() else {
        panic!("expected the source local before the handlers");
    };
    let [Action::Return { value: Node::Action { steps, .. } }] = body.as_slice() else {
        panic!("expected the cast on the protected return");
    };
    let [Action::Branch { condition, yes, no }] = steps.as_slice() else {
        panic!("expected both possible exception types");
    };
    assert!(matches!(condition, Node::ReferencePresent { value }
        if matches!(value.as_ref(), Node::Var { name: operand } if operand == name)));
    assert!(matches!(yes.as_slice(), [Action::Throw { class, payload: None }]
        if class == "java.lang.ClassCastException"));
    assert!(matches!(no.as_slice(), [Action::Throw { class, payload: None }]
        if class == "java.lang.NullPointerException"));
    assert_eq!(handlers[0].classes, ["java.lang.NullPointerException"]);
    assert_eq!(handlers[1].classes, ["java.lang.ClassCastException"]);
}

#[test]
fn boxed_boolean_availability_and_unboxing_remain_separate_operations() {
    let lowered = lower("class Entry {
        static boolean run(boolean supplied, boolean approved) {
            Boolean flag = supplied ? approved : null;
            return flag == null ? true : flag;
        }
    }");
    let function = &lowered.functions[&lowered.entry];
    let Node::Action { steps, .. } = &function.body else {
        panic!("the local assignment and return must remain executable steps");
    };
    let [
        Action::Let { name, value: Node::If { cond, then, otherwise } },
        Action::Return { value: Node::If { cond: test, then: fallback, otherwise: selected } },
    ] = steps.as_slice() else {
        panic!("boxing and unboxing must stay in their original arms");
    };
    assert!(matches!(cond.as_ref(), Node::Var { name } if name == "supplied"));
    assert!(matches!(then.as_ref(), Node::AsWideValue { value }
        if matches!(value.as_ref(), Node::Var { name } if name == "approved")));
    assert!(matches!(otherwise.as_ref(), Node::AsWideValue { value }
        if matches!(value.as_ref(), Node::Const(value) if value.value.is_null())));
    assert!(matches!(test.as_ref(), Node::LocalReferenceEqual { left, right, different: false }
        if matches!(left.as_ref(), Node::Var { name: flag } if flag == name)
            && matches!(right.as_ref(), Node::Const(value) if value.value.is_null())));
    assert!(matches!(fallback.as_ref(), Node::Const(_)));
    assert!(matches!(selected.as_ref(), Node::UnboxScalar {
        value, scalar: normalizer_ir::carrier::BoxedScalar::Boolean,
    } if matches!(value.as_ref(), Node::Var { name: flag } if flag == name)));
}

#[test]
fn blank_local_declaration_keeps_each_first_assignment_in_its_source_branch() {
    let lowered = lower("class Entry {
        static int step(int value) { return value + 1; }
        static int run(boolean enabled, int value) {
            final int selected;
            if (enabled) selected = step(value);
            else selected = 7;
            return selected;
        }
    }");
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected the declaration, branch and return to stay in the execution graph");
    };
    let [
        Action::DeclareLocal { name },
        Action::Branch { condition, yes, no },
        Action::Return { value: Node::Var { name: returned } },
    ] = steps.as_slice() else {
        panic!("the declaration must not manufacture an initial value");
    };
    assert_eq!(returned, name);
    assert!(matches!(condition, Node::Var { name } if name == "enabled"));
    assert!(matches!(yes.as_slice(),
        [Action::AssignLocal { name: target, value: Node::Invoke { function, args } }]
        if target == name && function == "Entry.step"
            && matches!(args.as_slice(), [Node::Var { name }] if name == "value")));
    assert!(matches!(no.as_slice(),
        [Action::AssignLocal { name: target, value: Node::Const(value) }]
        if target == name && value.value.as_lit().and_then(|lit| lit.as_integer()).is_some()));
}

#[test]
fn parameterized_superclass_keeps_constructor_and_virtual_targets() {
    let lowered = lower(
        r#"class Caption<T> {
             private final T label;
             Caption(T label) { this.label = label; }
             T display() { return label; }
         }
         final class PriorityCaption extends Caption<String> {
             PriorityCaption(String label) { super(label); }
             @Override String display() { return "Priority: " + super.display(); }
         }
         class Entry {
             static String run(boolean priority) {
                 Caption<String> caption = priority
                     ? new PriorityCaption("order") : new Caption<String>("order");
                 return caption.display();
             }
         }"#,
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected allocation and virtual call");
    };
    let [
        Action::Let { value: Node::If { then, otherwise, .. }, .. },
        Action::Return { value: Node::AssertPresentText { value } },
    ] = steps.as_slice() else {
        panic!("expected a conditional allocation and a text result");
    };
    let Node::Construct { nominal, initializer, .. } = then.as_ref() else {
        panic!("expected a constructed child receiver");
    };
    assert_eq!(nominal, "PriorityCaption");
    assert!(matches!(otherwise.as_ref(), Node::ConstructRecord { nominal, .. } if nominal == "Caption"));
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected child constructor actions");
    };
    assert!(matches!(steps.first(),
        Some(Action::Discard { value: Node::InvokeObject { function, args } })
        if function.ends_with(":Caption.Caption")
            && matches!(args.first(), Some(Node::Var { name }) if name == "this")));
    let Node::InvokeVirtual { targets, .. } = value.as_ref() else {
        panic!("expected dispatch through the declared superclass type");
    };
    assert!(targets["Caption"].ends_with(":Caption.display"));
    assert!(targets["PriorityCaption"].ends_with(":PriorityCaption.display"));
}


#[test]
fn generic_constructor_keeps_a_foreign_write_on_its_own_path() {
    let lowered = lower(
        r#"class Product<T> {
             static Product peer;
             T label;
             Product(T label) { this.label = label; peer.label = label; }
         }
         class Entry {
             static int run(boolean allocate, int input) {
                 if (allocate) new Product<String>("label");
                 return input;
             }
         }"#,
    );
    let Node::Action { steps, .. } = &lowered.functions[&lowered.entry].body else {
        panic!("expected a guarded allocation");
    };
    let [Action::Branch { yes, no, .. }, Action::Return { value: Node::Var { name } }]
        = steps.as_slice()
    else {
        panic!("expected the source branch and the original return");
    };
    assert_eq!(name, "input");
    assert!(no.is_empty());
    let [Action::Discard { value: Node::Construct { fields, initializer, .. } }] = yes.as_slice()
    else {
        panic!("expected the constructor to run only on the selected branch");
    };
    assert_eq!(fields.keys().map(String::as_str).collect::<Vec<_>>(), ["label"]);
    let Node::Action { steps, .. } = &lowered.functions[initializer].body else {
        panic!("expected source writes to remain in the constructor");
    };
    assert!(matches!(steps.as_slice(),
        [Action::StoreObjectField { field, .. },
         Action::Discard { value: Node::UnavailableCall { target, .. } }, ..]
        if field == "label" && target == "Product.peer"
    ));
}
