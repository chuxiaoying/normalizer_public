interface Fee { int apply(int value); }

class UnavailableFee implements Fee {
    public int apply(int value) {
        throw new ArithmeticException();
    }
}

class Billing {
    static int chargeClosed(int value) {
        Fee fee = new UnavailableFee();
        return fee.apply(value);
    }
}
