import normalizer.intrinsics.N;
class Counter {
    @N.EntryState int value;
    void setValue(int initial) { this.value = initial; }
    int read(int offset) { return value + offset; }
}
class Beans {
    static final Counter ENTRY = new Counter();
    static {
        ((Counter) null).setValue(7);
    }
}
