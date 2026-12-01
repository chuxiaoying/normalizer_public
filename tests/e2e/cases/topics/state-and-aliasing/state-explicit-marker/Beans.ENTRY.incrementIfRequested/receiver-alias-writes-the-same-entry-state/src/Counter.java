import normalizer.intrinsics.N;
class Beans { static final Counter ENTRY = new Counter(); }
class Counter {
    @N.EntryState int value;
    boolean incrementIfRequested(int increment) {
        Counter alias = this;
        alias.value = increment;
        return alias.value == increment;
    }
}
