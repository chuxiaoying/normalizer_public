class AccountJoinRow { int id; }
class PolicyRow { int minimum; }
class BillJoinRow { int account_id; String status; int amount; }

class JoinService {
    static int openBillCount(int accountId) {
        PolicyRow[] policies;
        /* @normalizer-ir
           policies = from reserve_policy as rule yield { minimum: rule.minimum }
        */
        int reserveThreshold;
        /* @normalizer-ir
           reserveThreshold = sum from policies as rule yield rule.minimum
        */
        AccountJoinRow[] accounts;
        /* @normalizer-ir accounts = from account as owner yield { id: owner.id } */
        BillJoinRow[] bills;
        /* @normalizer-ir
           bills = from bill as charge
               where charge.amount >= reserveThreshold
               yield { account_id: charge.account_id, status: charge.status, amount: charge.amount }
        */
        int count;
        /* @normalizer-ir
           count = count from accounts as a
               join bills as b on a.id == b.account_id
               where a.id == accountId and b.status == "OPEN"
        */
        return count;
    }
}
