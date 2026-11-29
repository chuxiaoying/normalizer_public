class Algebra {
    static boolean holds(int x, int y) {
        int u = 2*x + 3*y;
        return u * (u - 2) < 0;
    }
}
