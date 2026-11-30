interface Fee {
    int apply(int value);
}

class Billing {
    static int chargeClosed(boolean fixed, int value) {
        Fee fee = new Fee();
        return value;
    }
}
