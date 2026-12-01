class BreakContinue {
    static int sum(boolean reject, int limit) {
        if (reject) throw new IllegalArgumentException("rejected");
        int total = 0;
        for (int i = 0; i < limit; i++) {
            if (i >= 1) break;
            total += 1;
        }
        return total;
    }
}
