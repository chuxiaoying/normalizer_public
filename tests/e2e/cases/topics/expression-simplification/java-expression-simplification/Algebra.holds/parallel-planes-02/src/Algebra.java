class Algebra {
    static boolean holds(int x, int y, int z) {
        return y + z + x == 27
                && 2 * y + 2 * z + 2 * x == 2 * 27 + 1;
    }
}
