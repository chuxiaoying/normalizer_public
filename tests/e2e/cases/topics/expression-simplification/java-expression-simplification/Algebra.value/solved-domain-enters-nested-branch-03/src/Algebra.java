class Algebra {
    static int value(boolean p, boolean q, int w, int x, int y, int z) {
        return 3 * z + -5 * y == -17
                    && 4 * z + -15 * x + -1 * y + 40 * w == 338
                    && 2 * z + -6 * x + -1 * y + 16 * w == 133
                    && -1 * z + -2 * x + 2 * y + 5 * w == 51
                ? (p && q || p && !(q)
                    ? (x + z) * (x - z)
                    : z * w + x * y)
                : (p
                    ? 9
                    : -33);
    }
}
