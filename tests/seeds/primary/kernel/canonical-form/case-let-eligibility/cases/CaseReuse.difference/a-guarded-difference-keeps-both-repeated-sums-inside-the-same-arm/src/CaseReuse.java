class CaseReuse {
    static int difference(int[] aaa, int[] zzz, boolean enabled, int extra, boolean compare) {
        int offset = enabled ? extra : 0;
        int first;
        /* @normalizer-ir
           first = sum from aaa as value yield value + offset
        */
        int second;
        /* @normalizer-ir
           second = sum from zzz as value yield value + offset
        */
        if (compare) return second * second - first * first;
        return 0;
    }
}
