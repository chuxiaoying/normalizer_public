record Counter(int configured) {
    int add(int value) {
        return value + configured;
    }
}

class InstanceEntry {
    static final Counter INSTANCE = new Counter(7);
}
