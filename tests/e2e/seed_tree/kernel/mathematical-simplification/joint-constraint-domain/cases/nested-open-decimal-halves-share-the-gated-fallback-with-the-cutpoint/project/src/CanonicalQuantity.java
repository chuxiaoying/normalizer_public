class CanonicalQuantity {
    static int band(boolean gate, double amount) {
        return gate ? (amount < 0.5 ? 1 : (amount > 0.5 ? 2 : 3)) : 3;
    }
}
