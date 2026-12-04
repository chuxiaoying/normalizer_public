class NestedValues {
    static int total(int[] firstShift, int[] secondShift) {
        int[][] groups = new int[][] { firstShift, secondShift };
        int total;
        /* @normalizer-ir total = sum from groups as group where true yield sum from group as value yield value */
        return total;
    }
}
