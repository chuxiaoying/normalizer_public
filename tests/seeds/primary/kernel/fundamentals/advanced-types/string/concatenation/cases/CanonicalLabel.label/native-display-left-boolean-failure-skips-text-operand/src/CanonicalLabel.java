class CanonicalLabel {
    static boolean first() { throw new IllegalArgumentException("left"); }
    static native String unavailable();
    static String label() {
        return first() + unavailable();
    }
}
