class Rec {
    static long count(int n) {
        if (n <= 0) { return 0; }
        if (n == 0) { return 0; }
        return count(n - 2) + 2;
    }
}
