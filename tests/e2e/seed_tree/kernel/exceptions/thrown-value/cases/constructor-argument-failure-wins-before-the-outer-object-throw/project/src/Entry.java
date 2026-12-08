class Custom extends RuntimeException {
    final int code;
    Custom(int code) { this.code = code; }
}
class Entry {
    static int reject() { throw new IllegalArgumentException("builder"); }
    static int run() {
        throw new Custom(reject());
    }
}
