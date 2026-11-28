class Algebra {
    static int value(int w, int x, int y, int z) {
        return -1 * w + -2 * x + -1 * z == 1
                    && 1 * w + -7 * x + -4 * z + -8 * y == -25
                    && 16 * x + 9 * z + 16 * y == 42
                    && 1 * w + -30 * x + -17 * z + -31 * y == -85
                ? w * x + z * y
                : -42;
    }
}
