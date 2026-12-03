class LoopOnce {
    static int run() {
        int value = 91;
        for (value = 2; value < 0; value++) {
            value = value + 21L;
        }
        return value;
    }
}
