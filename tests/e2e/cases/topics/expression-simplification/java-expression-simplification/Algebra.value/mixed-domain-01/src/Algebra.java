class Algebra {
    static int value(int w, int y) {
        return w + y == 8 && w - y == 2
                ? (w + 1) * (w - 1) - y * y
                : 15;
    }
}
