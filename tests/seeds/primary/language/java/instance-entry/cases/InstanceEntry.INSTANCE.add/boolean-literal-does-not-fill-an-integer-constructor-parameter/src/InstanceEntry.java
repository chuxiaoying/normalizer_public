class Counter {
    Counter(int initial) {}
    int add(int value) { return value + 1; }
}
class InstanceEntry {
    static final Counter INSTANCE = new Counter(true);
}
