class RightFailed extends RuntimeException {}
class AliasCollection {
    static int right() { throw new RightFailed(); }
    static int total(int[] values) {
        values[1] += right();
        return 1;
    }
}
