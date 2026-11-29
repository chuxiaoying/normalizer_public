class Algebra {
    static boolean holds(int x, int y, int k) {
        return (x - y) * (x - y) + 2 * y * (y - 1) == 169 * k + 617;
    }
}
