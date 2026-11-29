class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry();
    private final int serviceUnits;

    InstanceEntry() {
        int base = 2;
        serviceUnits = base + 1;
    }

    int add(boolean bulk) {
        return (bulk ? 7 : 4) + serviceUnits;
    }
}
