class Rec {
    static int other(int n) { return n; }

    static int count(int n) {
        if (n <= 0) { return 0; }
        return other(n - 1) + 1;
    }
}
