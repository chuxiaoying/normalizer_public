class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry();

    static {
        int minimum = 0;
        int maximum = 100;
        if (minimum > maximum) {
            throw new IllegalStateException("invalid configured limits");
        }
    }

    int add(int value) {
        return value + 1;
    }
}
