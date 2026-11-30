class AccountRow { int accountId; }
class AccountStatus { boolean empty; }

class BillReport {
    static long countAccounts(AccountStatus status) {
        AccountRow[] pending;
        /* @normalizer-ir pending = from pending_bill as p yield { accountId: p.account_id } */
        AccountRow[] posted;
        /* @normalizer-ir posted = from posted_bill as p yield { accountId: p.account_id } */
        long count;
        /* @normalizer-ir count = count distinct union pending.accountId, posted.accountId */
        status.empty = count == 0 ? true : false;
        return count;
    }
}
