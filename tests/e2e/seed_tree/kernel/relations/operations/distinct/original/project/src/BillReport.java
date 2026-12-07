class BillReport {
    static long countAccounts() {
        long count;
        /* @normalizer-ir
           count = count distinct union pending_bill.account_id, posted_bill.account_id
        */
        return count;
    }
}
