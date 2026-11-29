class RightFailed extends RuntimeException {}
class AliasCollection {
    static int right() { throw new RightFailed(); }
    static int total(boolean attempt, int[] values) {
        if (attempt) { values[1] += right(); }
        return 1;
    }
}
