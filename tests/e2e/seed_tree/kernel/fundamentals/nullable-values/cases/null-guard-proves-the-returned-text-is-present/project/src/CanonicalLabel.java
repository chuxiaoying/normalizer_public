import normalizer.intrinsics.N;

class CanonicalLabel {
    static String label(@N.Nullable String text) {
        if (text == null) return "missing";
        return text;
    }
}
