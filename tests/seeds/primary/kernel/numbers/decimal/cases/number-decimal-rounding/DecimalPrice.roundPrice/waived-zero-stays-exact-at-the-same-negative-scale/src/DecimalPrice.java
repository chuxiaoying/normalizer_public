import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal amount, boolean waived) {
        BigDecimal zero;
        /* @normalizer-ir zero = 0.0 */
        if (waived) return N.round(zero, -2, N.HALF_EVEN);
        return N.round(amount, -2, N.HALF_EVEN);
    }
}
