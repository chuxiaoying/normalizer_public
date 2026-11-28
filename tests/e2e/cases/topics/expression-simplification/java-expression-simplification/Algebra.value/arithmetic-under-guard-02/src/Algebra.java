class Algebra {
    static int value(boolean p, int x) {
        return p
                ? (x + 14) * (x - 14) + 14 * 14
                : x * x;
    }
}
