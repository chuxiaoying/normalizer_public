class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry();

    private final int surcharge = 1;

    int add(int value, int fee) {
        return value + fee + surcharge;
    }
}
