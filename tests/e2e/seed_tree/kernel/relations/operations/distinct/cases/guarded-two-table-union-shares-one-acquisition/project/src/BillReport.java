class BillReport {
    static long countAccounts(boolean enabled) {
        if (!enabled) return 0;
        long count;
        /* @normalizer-ir count = count distinct union pending_bill.account_id: number, posted_bill.account_id: number */
        return count;
    }
}
