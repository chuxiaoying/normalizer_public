class CanonicalQuantity {
    static boolean band(int quantity, boolean override) {
        return (quantity != 2) & ((quantity != 3) | override);
    }
}
