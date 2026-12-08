class Entry {
    static boolean run(int a, int b, int c, int d) {
        return a + b + c + d == 10 && a - b + c - d == 2 && a + 2 * b - c + d == 7;
    }
}
