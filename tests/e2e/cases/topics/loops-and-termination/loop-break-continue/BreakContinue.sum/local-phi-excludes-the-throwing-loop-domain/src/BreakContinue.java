class BreakContinue {
    static int sum(boolean enter, boolean skip) {
        int result = 0;
        while (enter) {
            if (skip) {
                break;
            } else {
                result = 1;
            }
            throw new IllegalArgumentException("still active");
        }
        return result;
    }
}
