class GroupRow { int id; }
class NestedValues {
    static int total(int[][] groups) {
        GroupRow[] catalog;
        /* @normalizer-ir catalog = from grp as stored yield { id: stored.id } */
        int storedCount;
        /* @normalizer-ir storedCount = count from catalog as row */
        int total;
        /* @normalizer-ir
           total = sum from groups as group
               yield sum from group as value yield value
        */
        return total - storedCount;
    }
}
