import normalizer.intrinsics.N;

class CanonicalLabel {
    static String label(boolean show, String given, String suffix) {
        @N.Nullable String prefix = null;
        if (show) prefix = given;
        return prefix + suffix;
    }
}
