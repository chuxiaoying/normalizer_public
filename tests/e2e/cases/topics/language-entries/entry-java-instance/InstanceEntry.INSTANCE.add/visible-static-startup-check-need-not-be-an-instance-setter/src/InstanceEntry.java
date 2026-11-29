final class Step {}
class Counter {
    static void check(Step configured) {
        if (configured == null) throw new IllegalStateException();
    }
    int add(int value) { return value + 2; }
}
class InstanceEntry {
    static final Step HELPER = new Step();
    static final Counter INSTANCE = new Counter();
    static { INSTANCE.check(HELPER); }
}
