class Algebra {
    static boolean holds(int x, int y) {
        return x != y && x != -y && x*x - y*y == 0;
    }
}
