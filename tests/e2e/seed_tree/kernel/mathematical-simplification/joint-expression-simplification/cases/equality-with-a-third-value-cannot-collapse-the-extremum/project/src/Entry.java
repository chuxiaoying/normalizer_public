final class Entry {
    static int run(int a, int b, int c) {
        if (a == c) return b < a ? b : a;
        return 0;
    }
}
