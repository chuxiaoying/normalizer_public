import normalizer.intrinsics.N;
class Helper {}
class Counter {
    @N.EntryState int value;
    int read(int offset) { return value + offset; }
}
class Beans {
    @N.Nullable static final Helper OTHER = new Helper();
    static final Counter ENTRY = new Counter();
    static { ENTRY.value = 7; }
}
