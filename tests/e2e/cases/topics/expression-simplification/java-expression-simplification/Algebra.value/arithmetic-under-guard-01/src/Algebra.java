class Algebra {
    static int value(boolean p, int y) {
        return p
                ? (y + 14) * (y - 14) + 14 * 14
                : y * y;
    }
}
