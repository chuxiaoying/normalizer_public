import normalizer.intrinsics.N;
class PrefixSelection {
    static int firstAbove(int[] values, int i) {
        int result;
        /* @normalizer-ir result = first from [0, N.length(values)) as position
                          where values[position] > i yield position else i */
        return result;
    }
}
