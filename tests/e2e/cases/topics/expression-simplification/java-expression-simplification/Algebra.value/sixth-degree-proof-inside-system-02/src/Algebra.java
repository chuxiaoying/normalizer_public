class Algebra {
    static int value(int w, int x, int y, int z) {
        return 5 * w + 2 * x + -8 * y + -4 * z == -42
                    && 1 * x == 2
                    && 5 * w + 2 * x + -7 * y + -4 * z == -36
                    && -1 * w + 2 * y + 1 * z == 10
                    && (w + x) * (w - x) * ((w + x) * (w - x)) * ((w + x) * (w - x)) - (w * w - x * x) * (w * w - x * x) * (w * w - x * x) == 0
                ? (x + z) * (x - z)
                : -60;
    }
}
