class BillReport {
    static long countFlags() {
        long count;
        /* @normalizer-ir
           count = count distinct union bill.overdue: bool, bill.overdue: number
        */
        return count;
    }
}
