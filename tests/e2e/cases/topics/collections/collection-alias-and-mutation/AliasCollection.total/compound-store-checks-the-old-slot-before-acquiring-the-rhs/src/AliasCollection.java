class RightFailed extends RuntimeException {}
class AliasCollection {
    static int right() { throw new RightFailed(); }
    static int total() {
        int[] values = {0};
        values[1] += right();
        return 1;
    }
}
