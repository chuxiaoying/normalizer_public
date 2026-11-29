class BreakContinue {
    static int sum(boolean enter, boolean skip) {
        while (enter) {
            if (skip) {
                break;
            }
            throw new IllegalArgumentException("still active");
        }
        return 0;
    }
}
