import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(boolean twice) {
        BigDecimal amount;
        /* @normalizer-ir amount = 1.2451 */
        if (twice) {
            return N.round(N.round(amount, 3, N.HALF_EVEN), 2, N.HALF_EVEN);
        }
        return N.round(amount, 2, N.HALF_EVEN);
    }
}
