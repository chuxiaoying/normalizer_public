import java.math.BigDecimal;
class AccountJoinRow { int id; }
class BillJoinRow { int account_id; String status; }
class JoinService {
    static int openBillCount(int accountId, BigDecimal price) {
        AccountJoinRow[] accounts;
        /* @normalizer-ir accounts = from account as row yield { id: row.id } */
        AccountJoinRow[] derived;
        /* @normalizer-ir derived = from accounts as row yield { id: row.id + (price - price) } */
        BillJoinRow[] bills;
        /* @normalizer-ir bills = from bill as row yield { account_id: row.account_id, status: row.status } */
        int count;
        /* @normalizer-ir count = count from derived as a join bills as b on a.id == b.account_id where a.id == accountId and b.status == "OPEN" */
        return count;
    }
}
