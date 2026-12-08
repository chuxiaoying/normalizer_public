class Custom extends RuntimeException {
    final int code;
    Custom(int code) { this.code = code; }
}
class Entry {
    static int run(boolean known) {
        try {
            Custom selected = known ? new Custom(7) : null;
            throw selected;
        } catch (Custom failure) {
            return failure.code;
        } catch (NullPointerException empty) {
            return 0;
        }
    }
}
