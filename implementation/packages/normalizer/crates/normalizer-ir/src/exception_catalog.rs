use std::collections::BTreeMap;
pub const RUNTIME_EXCEPTION: &str = "java.lang.RuntimeException";
// Internal completion spelling carries cast provenance without registering another Java class.
pub const JAVA_CAST_TYPE_MISMATCH: &str = "source.java.checked_cast_type_mismatch";

pub fn java_completion_class(class: &str) -> &str {
    if class == JAVA_CAST_TYPE_MISMATCH {
        "java.lang.ClassCastException"
    } else {
        class
    }
}
// The direct source profile models only this closed subset of the Java
// exception hierarchy. Qualified names are also the published identities.
const SOURCE_BUILTIN_EXCEPTIONS: &[(&str, Option<&str>)] = &[
    ("java.lang.Throwable", None),
    ("java.lang.Error", Some("java.lang.Throwable")),
    ("java.lang.LinkageError", Some("java.lang.Error")),
    (
        "java.lang.ExceptionInInitializerError",
        Some("java.lang.LinkageError"),
    ),
    (
        "java.lang.NoClassDefFoundError",
        Some("java.lang.LinkageError"),
    ),
    ("java.lang.Exception", Some("java.lang.Throwable")),
    (RUNTIME_EXCEPTION, Some("java.lang.Exception")),
    ("java.lang.NullPointerException", Some(RUNTIME_EXCEPTION)),
    ("java.lang.ClassCastException", Some(RUNTIME_EXCEPTION)),
    ("java.lang.ArithmeticException", Some(RUNTIME_EXCEPTION)),
    ("java.lang.ArrayStoreException", Some(RUNTIME_EXCEPTION)),
    ("java.lang.IllegalStateException", Some(RUNTIME_EXCEPTION)),
    (
        "java.lang.IllegalArgumentException",
        Some(RUNTIME_EXCEPTION),
    ),
    (
        "java.lang.IndexOutOfBoundsException",
        Some(RUNTIME_EXCEPTION),
    ),
    (
        "java.lang.ArrayIndexOutOfBoundsException",
        Some("java.lang.IndexOutOfBoundsException"),
    ),
    (
        "java.lang.NegativeArraySizeException",
        Some(RUNTIME_EXCEPTION),
    ),
];

pub fn builtin_exception(name: &str) -> Option<(&'static str, Option<&'static str>)> {
    SOURCE_BUILTIN_EXCEPTIONS
        .iter()
        .copied()
        .find(|(qualified, _)| {
            *qualified == name || qualified.strip_prefix("java.lang.") == Some(name)
        })
}

pub fn builtin_unchecked_exception(name: &str) -> bool {
    builtin_exception_name(name)
        .is_some_and(|qualified| subtype(qualified, RUNTIME_EXCEPTION, &BTreeMap::new()))
}

pub fn builtin_exception_names() -> impl Iterator<Item = &'static str> {
    SOURCE_BUILTIN_EXCEPTIONS.iter().map(|(name, _)| *name)
}

pub fn builtin_exception_name(name: &str) -> Option<&'static str> {
    builtin_exception(name).map(|(qualified, _)| qualified)
}

pub fn native_text_exception_type(class: &str) -> bool {
    matches!(
        class,
        RUNTIME_EXCEPTION
            | "java.lang.IllegalArgumentException"
            | "java.lang.IllegalStateException"
    )
}

pub fn subtype(child: &str, parent: &str, parents: &BTreeMap<String, String>) -> bool {
    let mut current = child;
    loop {
        if current == parent {
            return true;
        }
        let Some(next) = parents
            .get(current)
            .map(String::as_str)
            .or_else(|| builtin_exception(current).and_then(|(_, parent)| parent))
        else {
            return false;
        };
        current = next;
    }
}
