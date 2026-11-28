class Algebra {
    static int value(boolean p, boolean q, int w, int x, int y, int z) {
        return 7 * z + 3 * x + -1 * w == 50
                    && -11 * z + -3 * x == -76
                    && 1 * y == -9
                    && -11 * z + -4 * x + 1 * w == -77
                ? (p && q || p && !(q)
                    ? (x + z) * (x - z)
                    : z * w + x * y)
                : (p
                    ? 24
                    : -33);
    }
}
