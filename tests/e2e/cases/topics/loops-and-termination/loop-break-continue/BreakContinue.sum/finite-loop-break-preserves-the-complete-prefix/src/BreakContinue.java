class BreakContinue {
    static int sum() {
        int total = 0;
        for (int i = 0; i < 300; i++) {
            if (i == 257) break;
            total += i;
        }
        return total;
    }
}
