import java.math.BigDecimal;

class DatabaseWriteError extends RuntimeException {}
class PayableService {
    static BigDecimal close(int accountId, int amount, BigDecimal charge) throws DatabaseWriteError {
        final int approvedAmount = amount;
        BigDecimal postedCharge;
        /* @normalizer-ir
           approvedAmount = update payable as p
               set { closed_amount: approvedAmount, status: "CLOSED" }
               where p.account_id == accountId
               returning affected_rows atomic throws DatabaseWriteError
        */
        /* @normalizer-ir postedCharge = round(charge, 2, HALF_UP) */
        return postedCharge;
    }
}
