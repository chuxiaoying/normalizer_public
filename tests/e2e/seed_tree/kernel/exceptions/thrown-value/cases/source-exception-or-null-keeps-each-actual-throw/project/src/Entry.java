class Custom extends RuntimeException {
    final int code;
    Custom(int code) { this.code = code; }
}
class Entry {
    static int run(boolean known) {
        throw known ? new Custom(7) : null;
    }
}
