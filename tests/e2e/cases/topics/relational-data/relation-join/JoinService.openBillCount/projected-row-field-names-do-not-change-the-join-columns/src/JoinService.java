class AccountJoinRow { int customerId; }
class BillJoinRow { int billedCustomerId; String billingStatus; }

class JoinService {
    static int openBillCount(int accountId) {
        AccountJoinRow[] accounts;
        /* @normalizer-ir
           accounts = from account as row yield { customerId: row.id }
        */
        BillJoinRow[] bills;
        /* @normalizer-ir
           bills = from bill as row
               yield { billedCustomerId: row.account_id, billingStatus: row.status }
        */
        int count;
        /* @normalizer-ir
           count = count from accounts as a
               join bills as b on a.customerId == b.billedCustomerId
               where a.customerId == accountId and b.billingStatus == "OPEN"
        */
        return count;
    }
}
