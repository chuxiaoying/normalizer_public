class AliasCollection {
    static int total(int[] values, boolean adjust) {
        int base;
        /* @normalizer-ir base = sum from values as value yield value */
        if (adjust && values.length >= 2) return (base - values[0]) + (base - values[1]); return base;
    }
}
