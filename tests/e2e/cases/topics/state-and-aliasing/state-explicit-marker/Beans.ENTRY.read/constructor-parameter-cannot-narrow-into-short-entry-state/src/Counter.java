import normalizer.intrinsics.N;
class Counter {
    @N.EntryState short value;

    Counter(int initial) { this.value = initial; }
    long read(int offset) { return value + offset; }
}
class Beans {
    static final Counter ENTRY = new Counter(7);
}
