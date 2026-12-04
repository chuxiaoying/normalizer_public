import normalizer.intrinsics.N;

class FirstValue {
    static final FirstValue INSTANCE = new FirstValue();
    @N.EntryState int observed;

    int firstRequired(int[] a, int[] b) {
        observed = a[0];
        return b[0];
    }
}
