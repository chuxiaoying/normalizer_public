class Algebra {
    static boolean holds(int x) {
        return x % 3 != 0 && (x - 1) % 3 != 0 && (x - 2) % 3 != 0;
    }
}
