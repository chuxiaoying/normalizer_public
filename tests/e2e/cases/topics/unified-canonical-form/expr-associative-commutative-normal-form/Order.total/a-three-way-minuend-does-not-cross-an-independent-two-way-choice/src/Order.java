class Order {
    static int total(boolean a, boolean b, boolean discount) {
        int gross = a ? 11 : b ? 7 : 3;
        int deduction = discount ? 1 : 2;
        return gross - deduction;
    }
}
