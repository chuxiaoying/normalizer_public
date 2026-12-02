class CaseReuse {
    static int square(int[] values, boolean enabled, int extra) {
        int offset = enabled ? extra : 0;
        int total;
        int second;
        /* @normalizer-ir
           total = sum from values as value yield value + offset
        */
        /* @normalizer-ir
           second = sum from values as value yield value - offset
        */
        return total * total - second * second;
    }
}
