class Custom extends RuntimeException {
    final int code;
    private final int internal;
    Custom(int code) {
        this.code = code;
        this.internal = 99;
    }
}
class Entry {
    static int run(boolean known) {
        throw known ? new Custom(8) : null;
    }
}
