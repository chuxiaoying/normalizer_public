//! Deliberate Normalizer termination. This leaf defines no input or analysis semantics.
use serde::{Deserialize, Serialize};
use std::{fmt, panic::Location};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PanicKind {
    Unreachable,
    NotSupport,
    Capacity,
    Unexpected,
}

impl PanicKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unreachable => "UNREACHABLE",
            Self::NotSupport => "NOT_SUPPORT",
            Self::Capacity => "CAPACITY",
            Self::Unexpected => "UNEXPECTED",
        }
    }
}

#[derive(Debug)]
pub struct PanicFeedback {
    pub kind: PanicKind,
    pub reason: String,
    pub location: Option<String>,
    pub target: Option<String>,
    pub implementation_location: &'static Location<'static>,
}

#[cold]
#[track_caller]
pub fn raise(
    kind: PanicKind,
    reason: impl fmt::Display,
    location: Option<&str>,
    target: Option<&str>,
) -> ! {
    std::panic::panic_any(PanicFeedback {
        kind,
        reason: reason.to_string(),
        location: location.map(str::to_owned),
        target: target.map(str::to_owned),
        implementation_location: Location::caller(),
    })
}

#[cold]
#[track_caller]
pub fn capacity(reason: impl fmt::Display) -> ! {
    raise(PanicKind::Capacity, reason, None, None)
}

#[cold]
#[track_caller]
pub fn unexpected(reason: impl fmt::Display) -> ! {
    raise(PanicKind::Unexpected, reason, None, None)
}

/// Stop at the caller when a measured single-outcome condition changes direction.
#[track_caller]
pub fn expect_condition(value: bool, expected: bool, reason: &'static str) {
    if value != expected {
        unexpected(reason);
    }
}

#[macro_export]
macro_rules! unreachable {
    () => { $crate::unreachable!("entered an unreachable path") };
    ($($arg:tt)+) => {
        $crate::raise($crate::PanicKind::Unreachable, format_args!($($arg)+), None, None)
    };
}

pub trait Invariant<T> {
    #[track_caller]
    fn expect_invariant(self, reason: &str) -> T;

    #[track_caller]
    fn unwrap_invariant(self) -> T
    where
        Self: Sized,
    {
        self.expect_invariant("a required internal value was missing")
    }
}

impl<T> Invariant<T> for Option<T> {
    #[track_caller]
    fn expect_invariant(self, reason: &str) -> T {
        match self {
            Some(value) => value,
            None => crate::unreachable!("{reason}"),
        }
    }
}

impl<T, E: fmt::Debug> Invariant<T> for Result<T, E> {
    #[track_caller]
    fn expect_invariant(self, reason: &str) -> T {
        match self {
            Ok(value) => value,
            Err(cause) => crate::unreachable!("{reason}: {cause:?}"),
        }
    }
}

#[macro_export]
macro_rules! assert_invariant {
    ($condition:expr $(,)?) => {
        $crate::assert_invariant!($condition, "failed internal assertion: {}", stringify!($condition))
    };
    ($condition:expr, $($arg:tt)+) => {{
        if !$condition {
            $crate::unreachable!($($arg)+);
        }
    }};
}

#[macro_export]
macro_rules! assert_eq_invariant {
    ($left:expr, $right:expr $(,)?) => {
        $crate::assert_eq_invariant!($left, $right, "failed internal equality")
    };
    ($left:expr, $right:expr, $($arg:tt)+) => {{
        match (&$left, &$right) {
            (left, right) if !(*left == *right) => {
                $crate::unreachable!("{}: left={left:?}, right={right:?}", format_args!($($arg)+));
            }
            _ => {}
        }
    }};
}

#[macro_export]
macro_rules! debug_assert_eq_invariant {
    ($($arg:tt)*) => {{
        if cfg!(debug_assertions) {
            $crate::assert_eq_invariant!($($arg)*);
        }
    }};
}
