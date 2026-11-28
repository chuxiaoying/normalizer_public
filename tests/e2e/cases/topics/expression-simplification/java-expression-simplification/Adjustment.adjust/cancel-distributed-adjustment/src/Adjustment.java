class Adjustment {
    static int adjust(int base, int x, int y, boolean preferred) {
        return (base + x) * (base - x) + x * x;
    }
}
