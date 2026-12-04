class Adjustment {
    static int adjust(int base, int x, int y, boolean preferred) {
        return 2 * (x + y) + (-1) * (y + x) + base;
    }
}
