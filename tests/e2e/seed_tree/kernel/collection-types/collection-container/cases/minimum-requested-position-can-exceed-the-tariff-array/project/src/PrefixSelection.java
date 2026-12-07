import normalizer.intrinsics.N;
class PrefixSelection {
    static int firstAbove(int[] tariff, int minimumPosition, int cutoff, int fallback) {
        int length = tariff.length;
        int result;
        /* @normalizer-ir
           result = first from [0, length) as i where tariff[i] > cutoff
               yield tariff[N.max(minimumPosition, i)] else fallback
        */
        return result;
    }
}
