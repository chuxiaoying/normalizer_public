class AccountJoinRow { int id; }
class BillJoinRow { int account_id; String status; }
class JoinService {
    static int openBillCount(int accountId, boolean useArchive) {
        AccountJoinRow[] accounts;
        /* @normalizer-ir
           accounts = from account as row yield { id: row.id }
        */
        AccountJoinRow[] formerAccounts;
        /* @normalizer-ir
           formerAccounts = from former_account as row yield { id: row.id }
        */
        AccountJoinRow[] selectedAccounts = accounts;
        if (useArchive) selectedAccounts = formerAccounts;
        BillJoinRow[] bills;
        /* @normalizer-ir
           bills = from bill as row yield { account_id: row.account_id, status: row.status }
        */
        BillJoinRow[] archived;
        /* @normalizer-ir
           archived = from archive as row yield { account_id: row.account_id, status: row.status }
        */
        BillJoinRow[] selected = bills;
        if (useArchive) selected = archived;
        int count;
        /* @normalizer-ir
           count = count from selectedAccounts as a
               join selected as b on a.id == b.account_id
               where a.id == accountId and b.status == "OPEN"
        */
        return count;
    }
}
