interface Fee<T> {
    int apply(int value);
}

class Receipt {
    int units;
}

class BaseFee implements Fee<String> {
    public int apply(int value) {
        return value;
    }
}

class Billing {
    static int quote(Fee<String> textFee, Fee<Boolean> boolFee, Fee<Receipt> receiptFee, int units) {
        return units;
    }
}
