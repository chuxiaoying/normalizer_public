class AccountRow { int accountId; }
class AccountStatus { boolean nonempty; }

class BillReport {
    static long countAccounts(AccountStatus status) {
        AccountRow[] pending;
        /* @normalizer-ir pending = from pending_bill as p yield { accountId: p.account_id } */
        AccountRow[] posted;
        /* @normalizer-ir posted = from posted_bill as p yield { accountId: p.account_id } */
        long count;
        /* @normalizer-ir count = count distinct union pending.accountId, posted.accountId */
        status.nonempty = count == 0 ? false : true;
        return count;
    }
}
