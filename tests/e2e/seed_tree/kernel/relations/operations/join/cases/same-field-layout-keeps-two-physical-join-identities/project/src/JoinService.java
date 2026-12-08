class JoinRow { int id; String status; }
class JoinService {
    static int openBillCount(int accountId) {
        JoinRow[] accounts;
        /* @normalizer-ir
           accounts = from account as row yield { id: row.id, status: row.status }
        */
        JoinRow[] bills;
        /* @normalizer-ir
           bills = from old_account as row yield { id: row.id, status: row.status }
        */
        int count;
        /* @normalizer-ir
           count = count from accounts as a
               join bills as b on a.id < b.id
               where a.id == accountId and a.status == "ACTIVE" and b.status == "OPEN"
        */
        return count;
    }
}
