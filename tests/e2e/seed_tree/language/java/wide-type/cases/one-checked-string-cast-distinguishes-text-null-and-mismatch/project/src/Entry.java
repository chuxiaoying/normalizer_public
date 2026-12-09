import normalizer.intrinsics.N;

class Entry {
    @N.Nullable
    static String read(@N.Nullable Object input) {
        try {
            return (String) input;
        } catch (ClassCastException mismatch) {
            return "mismatch";
        }
    }
}
