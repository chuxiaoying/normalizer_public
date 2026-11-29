class Algebra {
    static boolean holds(int x, int y, int w, int k) {
        return (x + y) * (x + y) + w * w != 4 * k + 3;
    }
}
