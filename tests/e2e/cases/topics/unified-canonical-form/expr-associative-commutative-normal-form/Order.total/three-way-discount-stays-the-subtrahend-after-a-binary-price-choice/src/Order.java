class Order {
    static int total(boolean premium, boolean a, boolean b) {
        int gross = premium ? 13 : 8;
        int discount = a ? 3 : b ? 2 : 1;
        return gross - discount;
    }
}
