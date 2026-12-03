import normalizer.intrinsics.N;
class Counter {
    @N.EntryState int value;
    void setValue(int initial) { this.value = initial; }
    int read(int offset) { return value + offset; }
}
class Special extends Counter {}
class Beans {
    static final Counter ENTRY = new Counter();
    static {
        ((Special) ENTRY).setValue(7);
    }
}
