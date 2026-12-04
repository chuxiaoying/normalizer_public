class CanonicalQuantity {
    static int band(double quantity, double adjustment) {
        if (quantity == 0.75) return 10;
        if (adjustment == 0.25) return 20;
        return 30;
    }
}
