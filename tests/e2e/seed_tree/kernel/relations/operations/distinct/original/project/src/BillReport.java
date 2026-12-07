class BillReport {
    static long countAccounts() {
        long count;
        /* @normalizer-ir
           count = count distinct union pending_bill.account_id: number, posted_bill.account_id: number
        */
        return count;
    }
}
