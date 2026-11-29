interface Fee {
    default int apply(int value) { return value + 1; }
}

class ExactFee implements Fee {
    static int apply() { return 99; }
    private int apply(int value, int surcharge) { return value + surcharge; }
}

class Billing {
    static int chargeClosed(int value) {
        Fee fee = new ExactFee();
        return fee.apply(value);
    }
}
