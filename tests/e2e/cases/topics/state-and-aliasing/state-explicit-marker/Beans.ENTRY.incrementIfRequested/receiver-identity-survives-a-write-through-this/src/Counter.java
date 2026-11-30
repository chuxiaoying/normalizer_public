import normalizer.intrinsics.N;
class Beans {
    static final Counter ENTRY = new Counter();
}
class Counter {
    @N.EntryState int value;
    boolean incrementIfRequested(int increment) {
        Counter first = this;
        this.value = this.value + increment;
        Counter second = this;
        return first == second;
    }
}
