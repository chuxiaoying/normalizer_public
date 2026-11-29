import normalizer.intrinsics.N;
class RightFailed extends RuntimeException {}
class AliasCollection {
    static int right() { throw new RightFailed(); }
    static int total(boolean attempt, @N.Nullable int[] values) {
        if (attempt) { values[1] += right(); }
        return 1;
    }
}
