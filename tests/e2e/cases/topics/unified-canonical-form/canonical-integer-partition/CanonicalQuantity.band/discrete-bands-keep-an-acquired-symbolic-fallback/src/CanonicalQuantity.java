class CanonicalQuantity {
    static int band(int quantity, int fallback) {
        if (quantity == 2) return 20;
        if (quantity == 4) return 10;
        return fallback;
    }
}
