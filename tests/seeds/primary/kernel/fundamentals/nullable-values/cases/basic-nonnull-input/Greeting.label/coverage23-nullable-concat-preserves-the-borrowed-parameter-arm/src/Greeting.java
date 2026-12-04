import normalizer.intrinsics.N;
class Greeting {
    static String label(boolean trace, String tag, @N.Nullable String supplied) {
        @N.Nullable String selected = trace ? tag : supplied;
        return "[" + selected;
    }
}
