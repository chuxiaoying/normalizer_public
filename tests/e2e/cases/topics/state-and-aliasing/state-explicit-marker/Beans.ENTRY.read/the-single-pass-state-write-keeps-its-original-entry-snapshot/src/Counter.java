import normalizer.intrinsics.N;
class Counter {
    @N.EntryState
    int value;

    int read(boolean change, int next) {
        while (change) { this.value = next; break; }
        return this.value;
    }
}
class Beans {
    static final Counter ENTRY = new Counter();
}
