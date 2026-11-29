class CaseReuse {
    static int square(int[] values, boolean enabled, int extra) {
        int offset = enabled ? extra : 0;
        int total;
        /* @normalizer-ir
           total = sum from values as value yield value + offset
        */
        if (extra > 0) return 0;
        return total * total;
    }
}
