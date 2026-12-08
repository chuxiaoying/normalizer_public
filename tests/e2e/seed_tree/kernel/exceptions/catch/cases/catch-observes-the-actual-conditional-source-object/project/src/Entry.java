class Custom extends RuntimeException {
    final int code;
    Custom(int code) { this.code = code; }
}
class Entry {
    static int run(boolean known) {
        try {
            throw known ? new Custom(7) : null;
        } catch (Custom failure) {
            return failure.code;
        } catch (NullPointerException empty) {
            return 0;
        }
    }
}
