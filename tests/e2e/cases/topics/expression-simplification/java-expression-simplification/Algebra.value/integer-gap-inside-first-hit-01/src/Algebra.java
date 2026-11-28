class Algebra {
    static int value(int x, int y, int z) {
        return x + y + z == 8 && x - y + z == 9
                ? (x + z) * (x - z)
                : (x * x + y * y <= 0
                    ? x + y
                    : 0);
    }
}
