import normalizer.intrinsics.N;
final class Entry {
    static boolean run() {
        @N.Nullable("ignored") String label = null;
        return label == null;
    }
}
