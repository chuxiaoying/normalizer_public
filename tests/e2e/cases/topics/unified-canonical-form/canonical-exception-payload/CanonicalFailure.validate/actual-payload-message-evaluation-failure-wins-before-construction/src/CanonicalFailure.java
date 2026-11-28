class CanonicalFailure {
    static int validate(String message, boolean ready) {
        throw new RuntimeException(build(message, ready));
    }
    static String build(String message, boolean ready) {
        if (!ready) throw new IllegalArgumentException("cannot-build");
        return message + "!";
    }
}
