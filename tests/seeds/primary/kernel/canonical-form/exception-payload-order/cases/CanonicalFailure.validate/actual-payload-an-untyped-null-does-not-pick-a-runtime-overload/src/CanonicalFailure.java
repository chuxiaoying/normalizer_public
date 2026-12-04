class CanonicalFailure {
    static int validate(int code) {
        if (code == 0) throw new RuntimeException(null);
        return code;
    }
}
