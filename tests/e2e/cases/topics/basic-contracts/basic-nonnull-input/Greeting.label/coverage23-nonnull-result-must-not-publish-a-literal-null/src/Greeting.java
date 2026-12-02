import normalizer.intrinsics.N;
class Greeting {
    @N.Nullable
    private static String lookup() { return null; }

    static String label() {
        return lookup();
    }
}
