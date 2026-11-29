import java.math.BigDecimal;
import normalizer.intrinsics.N;

class BillMemoRow {
    int accountId;
    @N.Nullable String memo;
}
class NullMemoService {
    static int missingMemoCount(int accountId) {
        BillMemoRow[] bills;
        /* @normalizer-ir
           bills = from bill as b
               where b.account_id == accountId
               yield { accountId: b.account_id, memo: b.memo }
        */
        BigDecimal unitPrice;
        /* @normalizer-ir unitPrice = 0.75 */
        BigDecimal comparisonPrice;
        /* @normalizer-ir comparisonPrice = 0.50 */
        int count;
        /* @normalizer-ir
           count = count from bills as row where row.memo IS NULL
                   and unitPrice * 4 + 1 == 4
                   and unitPrice != comparisonPrice
        */
        return count;
    }
}
