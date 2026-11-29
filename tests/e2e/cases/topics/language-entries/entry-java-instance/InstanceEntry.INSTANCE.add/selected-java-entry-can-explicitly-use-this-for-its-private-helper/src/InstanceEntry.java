class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry();

    int add(int value) {
        return this.applyOne(value);
    }

    private int applyOne(int value) {
        return value + 1;
    }
}
