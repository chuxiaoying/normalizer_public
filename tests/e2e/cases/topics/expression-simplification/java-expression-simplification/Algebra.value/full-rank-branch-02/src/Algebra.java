class Algebra {
    static int value(int w, int x, int y, int z) {
        return 1 * w + -17 * x + -2 * z + 10 * y == 34
                    && -3 * x + -1 * z + 2 * y == 6
                    && -6 * x + -1 * z + 4 * y == 15
                    && -8 * x + 1 * z + 5 * y == 25
                ? w * x + z * y
                : 15;
    }
}
