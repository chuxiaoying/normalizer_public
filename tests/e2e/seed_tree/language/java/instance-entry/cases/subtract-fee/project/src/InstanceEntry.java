class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry();

    private final int feeAdjustment = 2;

    int add(int value, int fee) {
        return value - fee - feeAdjustment;
    }
}
