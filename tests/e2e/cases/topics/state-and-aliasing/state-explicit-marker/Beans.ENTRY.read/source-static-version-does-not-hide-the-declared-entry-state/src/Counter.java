import normalizer.intrinsics.N;
class Helper {}
class Counter {
    private static final int FORMAT_VERSION = 1;
    @N.EntryState int value;
    int read(int offset) { return value + offset; }
}
class Beans {
    static final Counter ENTRY = new Counter();
    static { ENTRY.value = 7; }
}
