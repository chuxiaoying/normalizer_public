class Algebra {
    static int value(int w, int x, int y, int z) {
        return -3 * x + 1 * z + 2 * w + -12 * y == -88
                    && -4 * x + 1 * z + 1 * w + -16 * y == -128
                    && -1 * x + 1 * z + 2 * w + -3 * y == -16
                    && -1 * x + 1 * z + 1 * w + -3 * y == -23
                ? x * z + w * y
                : 15;
    }
}
