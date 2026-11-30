class AliasCollection {
    static int total(int[] values, int oldValue, int replacement, boolean adjust) {
        int base;
        /* @normalizer-ir base = sum from values as value yield value */
        if (adjust) return (base - oldValue) + replacement;
        return base;
    }
}
