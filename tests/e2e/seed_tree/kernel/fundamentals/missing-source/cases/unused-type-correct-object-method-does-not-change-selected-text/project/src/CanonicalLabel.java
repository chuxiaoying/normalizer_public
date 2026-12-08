class CanonicalLabel {
    static native int missing();
    static Object unused(boolean choose) { return choose ? true : missing(); }
    static String label() {
        return "zone-" + "42";
    }
}
