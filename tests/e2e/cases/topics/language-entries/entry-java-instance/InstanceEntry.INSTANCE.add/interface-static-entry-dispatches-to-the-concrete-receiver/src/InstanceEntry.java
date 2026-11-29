interface Reader {
    int add(int value);
}

final class Counter implements Reader {
    public int add(int value) {
        return value + 1;
    }
}

class InstanceEntry {
    static final Reader INSTANCE = new Counter();
}
