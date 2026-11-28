class CanonicalFailure {
    static int validate(int code, String message) {
        if (code == 0) throw new IllegalArgumentException("bad: " + message);
        return code;
    }
}
