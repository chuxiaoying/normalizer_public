import normalizer.intrinsics.N;
class Counter {
    @N.EntryState double value;
    double read(double next) {
        Counter alias = this; alias.value = next;
        return value;
    }
}
class Beans { static final Counter ENTRY = new Counter(); }
