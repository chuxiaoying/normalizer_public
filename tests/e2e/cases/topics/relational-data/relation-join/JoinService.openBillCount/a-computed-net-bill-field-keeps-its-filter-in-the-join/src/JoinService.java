class AccountJoinRow { int id; }
class BillJoinRow { int account_id; int amount; int waiver; int net; }

class JoinService {
    static int openBillCount(int accountId) {
        AccountJoinRow[] accounts;
        /* @normalizer-ir accounts = from account as owner yield { id: owner.id } */
        BillJoinRow[] bills;
        /* @normalizer-ir
           bills = from bill as charge
               yield { account_id: charge.account_id, amount: charge.amount,
                       waiver: charge.waiver, net: charge.amount - charge.waiver }
        */
        int count;
        /* @normalizer-ir
           count = count from accounts as a
               join bills as b on a.id == b.account_id
               where a.id == accountId and b.net > 0
        */
        return count;
    }
}
