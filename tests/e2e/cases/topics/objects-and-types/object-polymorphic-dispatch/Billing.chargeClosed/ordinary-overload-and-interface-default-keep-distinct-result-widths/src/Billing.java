interface Fee {
    default int apply(int value) { return value + 1; }
}

class ExactFee implements Fee {
    public long apply() { return 20L; }
}

class Billing {
    static long chargeClosed(int value) {
        ExactFee implementation = new ExactFee();
        Fee fee = implementation;
        return fee.apply(value) + implementation.apply();
    }
}
