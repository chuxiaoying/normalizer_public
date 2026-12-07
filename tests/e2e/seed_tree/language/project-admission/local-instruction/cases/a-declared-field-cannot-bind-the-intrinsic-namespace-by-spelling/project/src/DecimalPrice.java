import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static final int N = 7;
    static BigDecimal run(BigDecimal value) {
        BigDecimal rounded = value;
        /* @normalizer-ir rounded = N.round(value, 2, N.HALF_EVEN) */
        return rounded;
    }
}
