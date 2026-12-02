class GuardedResult {
    static int pure(boolean rush, int low, int high) {
        return rush ? high + 1 : low;
    }
}
