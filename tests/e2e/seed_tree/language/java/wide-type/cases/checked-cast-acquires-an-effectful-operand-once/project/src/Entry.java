import normalizer.intrinsics.N;
class Entry {
    static Object observe(Object input) {
        N.currentTimeMillis();
        return input;
    }
    @N.Nullable
    static String read(Object input) {
        try {
            return (String) observe(input);
        } catch (ClassCastException mismatch) {
            return "mismatch";
        }
    }
}
