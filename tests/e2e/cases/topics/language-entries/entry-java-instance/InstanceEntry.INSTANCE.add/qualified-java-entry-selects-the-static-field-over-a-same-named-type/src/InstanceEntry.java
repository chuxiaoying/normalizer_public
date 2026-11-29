class Counter {
    int add(int value) { return value + 1; }
}
class InstanceEntry {
    static final Counter INSTANCE = new Counter();

    static class INSTANCE {
        static int add(int value) { return value + 100; }
    }
}
