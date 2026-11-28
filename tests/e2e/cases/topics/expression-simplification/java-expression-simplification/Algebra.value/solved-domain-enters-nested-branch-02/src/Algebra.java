class Algebra {
    static int value(boolean p, boolean q, int w, int x, int y, int z) {
        return 5 * w + 2 * x + -8 * y + -4 * z == -42
                    && 1 * x == 2
                    && 5 * w + 2 * x + -7 * y + -4 * z == -36
                    && -1 * w + 2 * y + 1 * z == 10
                ? (p && q || p && !(q)
                    ? (x + z) * (x - z)
                    : z * w + x * y)
                : (p
                    ? -60
                    : 60);
    }
}
