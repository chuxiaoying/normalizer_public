class Algebra {
    static boolean holds(int x) {
        return x * x * x * x - 5 * x * x + 4 > 0 && x >= -2 && x <= 2;
    }
}
