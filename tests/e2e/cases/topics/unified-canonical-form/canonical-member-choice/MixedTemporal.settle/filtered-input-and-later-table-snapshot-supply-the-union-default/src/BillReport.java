class AccountRow { int account; }
class BillReport {
    static long countAccounts(int[] options, AccountRow[] submitted, int account) {
        AccountRow[] first;
        /* @normalizer-ir first = from posted_bill as p yield {account: p.account} */
        AccountRow[] posted;
        /* @normalizer-ir posted = from posted_bill as p yield {account: p.account} */
        AccountRow[] pending;
        /* @normalizer-ir pending = from submitted as item where item.account == account yield {account: item.account} */
        long count;
        /* @normalizer-ir count = count distinct union pending.account, posted.account */
        long selected;
        /* @normalizer-ir selected = choose from options else count */
        return selected;
    }
}
