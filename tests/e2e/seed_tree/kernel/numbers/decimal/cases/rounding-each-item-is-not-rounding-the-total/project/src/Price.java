import java.math.BigDecimal;
import normalizer.intrinsics.N;

class Price {
    static BigDecimal total(boolean individual) {
        BigDecimal amount;
        /* @normalizer-ir amount = 0.005 */
        BigDecimal count;
        /* @normalizer-ir count = 2 */
        if (individual) return N.multiply(N.round(amount, 2, N.HALF_UP), count);
        return N.round(N.multiply(amount, count), 2, N.HALF_UP);
    }
}
