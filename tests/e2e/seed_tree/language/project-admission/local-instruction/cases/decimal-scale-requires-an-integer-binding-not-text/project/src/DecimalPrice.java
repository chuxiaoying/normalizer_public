import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal run(BigDecimal value, String scale) {
        BigDecimal rounded = value;
        /* @normalizer-ir rounded = N.round(value, scale, N.HALF_EVEN) */
        return rounded;
    }
}
