class BreakContinue {
    static int sum(int divisor) {
        int total = 6 / (divisor - divisor);
        for (int i = 0; i < 3; i++) {
            if (i >= 1) break;
            total += 1;
        }
        return total;
    }
}
