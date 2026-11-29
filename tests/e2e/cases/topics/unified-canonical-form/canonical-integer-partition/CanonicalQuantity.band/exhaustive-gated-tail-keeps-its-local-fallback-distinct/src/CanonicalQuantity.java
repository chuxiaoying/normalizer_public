class CanonicalQuantity {
    static int band(boolean gate, int x, int y) {
        if (gate && x == 0) return 5;
        if (gate && y == 0) return 9;
        if (gate) return 7;
        return 11;
    }
}
