class CanonicalQuantity {
    static boolean band(int base, int extra) {
        int total = 2 * base + 2 * extra;
        return total > 0 && total < 2;
    }
}
