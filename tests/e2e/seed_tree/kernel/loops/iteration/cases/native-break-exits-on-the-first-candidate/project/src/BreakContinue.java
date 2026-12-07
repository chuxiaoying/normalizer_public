class BreakContinue {
    static int sum(int limit) {
        int total = 0;
        for (int i = 0; i < limit; i++) {
            total += i + 1;
            if (i < 2) break;
            if (i > 4) break;
            total = total + i;
        }
        return total;
    }
}
