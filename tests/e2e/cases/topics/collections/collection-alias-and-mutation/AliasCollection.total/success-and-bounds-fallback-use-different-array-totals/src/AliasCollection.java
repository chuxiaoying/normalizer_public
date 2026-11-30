class AliasCollection {
    static int total(int[] values, int[] adjustments, int replacement) {
        int base;
        /* @normalizer-ir base = sum from values as value yield value */
        int other;
        /* @normalizer-ir other = sum from adjustments as value yield value */
        try {
            return (other - adjustments[0]) + replacement;
        } catch (ArrayIndexOutOfBoundsException unavailable) {
            return base;
        }
    }
}
