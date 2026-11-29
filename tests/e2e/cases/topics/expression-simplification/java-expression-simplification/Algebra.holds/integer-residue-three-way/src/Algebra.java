class Algebra {
    static boolean holds(int x, int a, int b, int c) {
        return x * x == 3 * a + 1 && (x - 1) * (x - 1) == 3 * b + 1 && (x - 2) * (x - 2) == 3 * c + 1;
    }
}
