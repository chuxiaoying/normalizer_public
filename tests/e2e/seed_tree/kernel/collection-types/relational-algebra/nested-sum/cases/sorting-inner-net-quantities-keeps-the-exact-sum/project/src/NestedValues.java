class NestedValues {
    static int total(int[][] groups, int withheld) {
        int total;
        /* @normalizer-ir total = sum from groups as group
               yield sum from group as value let net = value - withheld order by net where net > 0 yield net */
        return total;
    }
}
