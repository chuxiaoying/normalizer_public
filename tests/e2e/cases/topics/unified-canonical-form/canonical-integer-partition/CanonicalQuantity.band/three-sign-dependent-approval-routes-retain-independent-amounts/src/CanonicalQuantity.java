class CanonicalQuantity {
    static boolean band(int quantity, int a0, int a1, int a2, int a3, int a4, int a5, int b0, int b1, int b2, int b3, int b4, int b5, int c0, int c1, int c2, int c3, int c4, int c5) {
        return (quantity < 0 && a0 > 0 && a1 > 0 && a2 > 0 && a3 > 0 && a4 > 0 && a5 > 0) ||
               (quantity == 0 && b0 > 0 && b1 > 0 && b2 > 0 && b3 > 0 && b4 > 0 && b5 > 0) ||
               (quantity > 0 && c0 > 0 && c1 > 0 && c2 > 0 && c3 > 0 && c4 > 0 && c5 > 0);
    }
}
