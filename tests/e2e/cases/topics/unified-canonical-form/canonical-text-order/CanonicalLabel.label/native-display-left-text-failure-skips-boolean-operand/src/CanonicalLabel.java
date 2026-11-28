class CanonicalLabel {
    static String first() { throw new IllegalArgumentException("left"); }
    static native boolean unavailable();
    static String label() {
        return first() + unavailable();
    }
}
