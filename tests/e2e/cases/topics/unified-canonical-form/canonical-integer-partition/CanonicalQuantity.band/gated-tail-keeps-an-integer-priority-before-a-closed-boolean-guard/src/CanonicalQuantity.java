class CanonicalQuantity {
    static int band(boolean gate, int x, boolean approved, boolean owner) {
        if (gate && x == 0) return 5;
        if (gate && approved && owner) return 9;
        if (gate) return 7;
        return 11;
    }
}
