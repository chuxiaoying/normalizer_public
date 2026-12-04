import normalizer.intrinsics.N;

class CanonicalLabel {
    static String label(boolean show) {
        @N.Nullable String prefix = null;
        if (show) prefix = "X";
        return prefix + "!";
    }
}
