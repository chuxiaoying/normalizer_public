class Adjustment {
    static int adjust(int base, int x, int y, boolean preferred) {
        if (x < y) return 7;
        if (x > y) return 9;
        throw new IllegalArgumentException("equal");
    }
}
