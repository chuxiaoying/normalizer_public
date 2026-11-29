class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry();

    InstanceEntry() throws IllegalStateException {}

    int add(boolean expedited) {
        return expedited ? 19 : 12;
    }
}
