class Algebra {
    static boolean holds(int x) {
        return x % 4 != 1 || (x - 4) % 4 != -3;
    }
}
