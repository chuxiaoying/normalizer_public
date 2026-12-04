import normalizer.intrinsics.N;
class Counter {
    @N.EntryState int value;
    int read(int offset) { return value + offset; }
}
class AssemblyDefaults {}
class Beans extends AssemblyDefaults {
    static final Counter ENTRY = new Counter();
    static { ENTRY.value = 7; }
}
