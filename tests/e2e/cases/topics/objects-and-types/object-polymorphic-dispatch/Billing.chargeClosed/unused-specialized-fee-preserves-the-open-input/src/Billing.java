interface Fee<T> {
    int apply(int value);
}

class BaseFee implements Fee<String> {
    public int apply(int value) {
        return value;
    }
}

class Billing {
    static int chargeClosed(Fee<String> fee) {
        return 7;
    }
}
