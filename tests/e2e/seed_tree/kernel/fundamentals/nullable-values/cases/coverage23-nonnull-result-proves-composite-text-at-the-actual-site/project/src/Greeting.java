import normalizer.intrinsics.N;
class Greeting {
    @N.Nullable
    private static String make(boolean present, String head, String tail) {
        return present ? head + tail : null;
    }

    static String label(boolean present, String head, String tail) {
        if (present) return make(present, head, tail);
        return "-";
    }
}
