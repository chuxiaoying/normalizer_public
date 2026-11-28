class Algebra {
    static int value(int w, int x, int y, int z) {
        return 7 * z + 3 * x + -1 * w == 50
                    && -11 * z + -3 * x == -76
                    && 1 * y == -9
                    && -11 * z + -4 * x + 1 * w == -77
                    && (z + x) * (z - x) * ((z + x) * (z - x)) * ((z + x) * (z - x)) - (z * z - x * x) * (z * z - x * x) * (z * z - x * x) == 0
                ? (x + z) * (x - z)
                : 24;
    }
}
