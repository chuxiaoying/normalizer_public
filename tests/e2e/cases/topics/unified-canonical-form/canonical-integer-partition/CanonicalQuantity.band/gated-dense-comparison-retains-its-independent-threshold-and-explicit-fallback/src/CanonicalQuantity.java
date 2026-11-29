class CanonicalQuantity {
    static int band(boolean gate, double amount, double cap) {
        if (gate && amount > cap) return 1;
        if (gate && amount <= cap) return 2;
        return 3;
    }
}
