class FirstValue {
    static int firstOrZero(int[] values, int cutoff) {
        int result;
        /* @normalizer-ir
           result = first from values[cutoff:] else 0
        */
        return result;
    }
}
