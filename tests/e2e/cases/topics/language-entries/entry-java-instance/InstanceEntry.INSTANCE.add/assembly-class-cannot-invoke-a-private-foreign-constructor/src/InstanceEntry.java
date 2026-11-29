class Counter {
    private Counter() {}
    int add(int offset) { return offset + 1; }
}
class InstanceEntry {
    static final Counter INSTANCE = new Counter();
}
