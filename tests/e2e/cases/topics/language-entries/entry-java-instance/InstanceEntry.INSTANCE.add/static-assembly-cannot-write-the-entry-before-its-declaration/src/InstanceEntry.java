import normalizer.intrinsics.N;
class Counter {
    @N.EntryState int value;
    int add(int offset) { return value + offset; }
}
class InstanceEntry {
    static { INSTANCE.value = 7; }
    static final Counter INSTANCE = new Counter();
}
