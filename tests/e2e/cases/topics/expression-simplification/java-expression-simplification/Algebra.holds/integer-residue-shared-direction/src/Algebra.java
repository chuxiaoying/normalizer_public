class Algebra {
    static boolean holds(int x, int y, int k) {
        int u = 4 + x + 2 * y;
        return u * u * u * u + 3 * u * u == 29 * k + 1;
    }
}
