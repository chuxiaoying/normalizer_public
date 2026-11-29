import normalizer.intrinsics.N;
class Counter {
    @N.EntryState int value;
    int read(int offset) { return value + offset; }
}
class Beans {
    static final Counter ENTRY = new Counter();
    static { ((Counter) ENTRY).value = 7; }
}
