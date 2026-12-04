class CanonicalLabel {
    static String label(boolean show, String given) {
        String prefix = show ? given : "fallback";
        return prefix + "!";
    }
}
