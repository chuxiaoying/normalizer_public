interface Fee {
    int apply(int value);
}

final class FixedFee implements Fee {
    public int apply(int value) { return value - 1; }
}

class Billing {
    static int charge(Fee fee, int value) {
        return fee.apply(value);
    }
}
