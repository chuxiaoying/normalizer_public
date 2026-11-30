class Rec {
    static int count(int n) {
        if (n <= 0) { return 0; }
        if (n == 2) { return 2; }
        return count(n - 2) + 2;
    }
}
