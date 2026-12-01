class Rec {
    static int count(int divisor) {
        return tally(6 / (divisor - divisor));
    }

    static int tally(int n) {
        if (n <= 0) return 0;
        return tally(n - 1) + 1;
    }
}
