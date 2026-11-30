class CanonicalQuantity {
    static boolean band(int quantity, boolean overrideAllowed) {
        return (quantity < 2) & ((quantity != 2) | overrideAllowed);
    }
}
