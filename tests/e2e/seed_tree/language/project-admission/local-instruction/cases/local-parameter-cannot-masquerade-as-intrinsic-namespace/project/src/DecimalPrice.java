import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal run(BigDecimal value, int N) {
        BigDecimal rounded = value;
        /* @normalizer-ir rounded = N.round(value, 2, N.HALF_EVEN) */
        return rounded;
    }
}
