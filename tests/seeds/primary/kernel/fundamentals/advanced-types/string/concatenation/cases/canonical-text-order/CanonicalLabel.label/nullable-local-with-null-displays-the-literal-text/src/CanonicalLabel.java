import normalizer.intrinsics.N;

class CanonicalLabel {
    static String label() {
        @N.Nullable String head = null;
        @N.Nullable String tail = "X";
        return head + tail;
    }
}
