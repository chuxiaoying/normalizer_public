class NestedValues {
    static int total(int[][] groups, int base) {
        int total = base;
        /* @normalizer-ir
           total += sum from groups as group
               yield sum from group as value yield value
        */
        return total;
    }
}
