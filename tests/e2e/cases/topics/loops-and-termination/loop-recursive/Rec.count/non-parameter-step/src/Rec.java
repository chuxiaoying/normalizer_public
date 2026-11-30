class Rec {
    static int count(int n) {
        if (n <= 0) { return 0; }
        return count(n - n - 1) + 1;
    }
}
