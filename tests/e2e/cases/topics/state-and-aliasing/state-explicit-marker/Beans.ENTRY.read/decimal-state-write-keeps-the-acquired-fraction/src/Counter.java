import normalizer.intrinsics.N;
class Counter {
    @N.EntryState double value;
    Counter(double initial) { this.value = initial; }
    double read(double next) {
        value = next;
        return value;
    }
}
class Beans { static final Counter ENTRY = new Counter(7); }
