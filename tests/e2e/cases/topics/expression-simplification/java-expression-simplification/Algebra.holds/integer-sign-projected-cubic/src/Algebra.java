class Algebra {
    static boolean holds(int x, int y) {
        return x*x*x - 3*x*x*y + 3*x*y*y - y*y*y > 0;
    }
}
