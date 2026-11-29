class CanonicalQuantity {
    static int band(int quantity, int overrideCode) {
        return quantity == 6 ? 10 : overrideCode == 6 ? 20 : 30;
    }
}
