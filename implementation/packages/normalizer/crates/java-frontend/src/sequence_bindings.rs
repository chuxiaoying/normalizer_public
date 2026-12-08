//! Bind registered sequence operations without mistaking project methods for intrinsics.

pub(crate) fn length_intrinsic(
    program: &simulator_parser::JavaProgram,
    class: &simulator_parser::JavaClass,
    target: &str,
) -> bool {
    target == "N.length" && crate::text_bindings::bound_receiver(program, class, "N")
}
