class Counter {
    private int value;

    void update(int next) {
        value = next;
    }

    int read(int offset) {
        return value + offset;
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
