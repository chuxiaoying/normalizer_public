class CanonicalQuantity {
    static int band(int quantity) {
        return switch (quantity) {
            case -2 -> 20;
            case -17 -> 10;
            default -> 30;
        };
    }
}
