class CanonicalQuantity {
    static int band(int quantity) {
        if (quantity == 2) return 20;
        if (quantity >= 4 && quantity <= 5) return 10;
        return 0;
    }
}
