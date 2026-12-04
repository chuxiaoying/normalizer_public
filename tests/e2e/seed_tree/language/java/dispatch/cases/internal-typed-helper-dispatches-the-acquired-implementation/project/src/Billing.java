interface Fee {
    default int apply(int value) { return value + 1; }
}

class ExactFee implements Fee {
    public int apply(int value) { return value + 3; }
}

class Billing {
    static int chargeClosed(int value) {
        return Billing.charge(new ExactFee(), value);
    }

    static int charge(Fee fee, int value) {
        return fee.apply(value);
    }
}
