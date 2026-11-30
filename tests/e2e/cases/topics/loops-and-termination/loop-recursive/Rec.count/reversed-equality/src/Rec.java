class Rec {
    static int count(int n) {
        if (n <= 0) { return 0; }
        if (1 == n) { return 1; }
        return count(n - 2) + 2;
    }
}
