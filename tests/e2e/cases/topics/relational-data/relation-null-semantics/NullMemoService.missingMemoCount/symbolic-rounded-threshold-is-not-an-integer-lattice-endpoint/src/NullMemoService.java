import java.math.BigDecimal;
import normalizer.intrinsics.N;
class BillMemoRow { @N.Nullable String memo; }
class NullMemoService {
    static int missingMemoCount(BigDecimal net, int itemCount) {
        BigDecimal rounded = N.round(net, 2, N.HALF_EVEN);
        BillMemoRow[] rows;
        /* @normalizer-ir rows = from bill as b where b.memo IS NULL and itemCount < rounded yield { memo: b.memo } */
        int count;
        /* @normalizer-ir count = count from rows as row */
        return count;
    }
}
