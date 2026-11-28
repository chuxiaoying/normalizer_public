class Adjustment {
    static int adjust(int base, int x, int y, boolean preferred) {
        if (2 * x - 2 * y < -1) return 7;
        if (2 * y - 2 * x <= 1) return 9;
        throw new IllegalArgumentException("unreachable");
    }
}
