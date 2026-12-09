class Unmatched extends RuntimeException {}
class CanonicalQuantity {
    static int band(boolean gate, int x, boolean approved, boolean owner) {
        if (gate && x == 0) return 5;
        if (gate && approved && owner) return 9;
        if (!gate) return 11;
        throw new Unmatched();
    }
}
