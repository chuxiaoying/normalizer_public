import normalizer.intrinsics.N;
import java.math.BigDecimal;

class DecimalRound {
    static BigDecimal run(BigDecimal value) {
        BigDecimal rounded;
        /* @normalizer-ir rounded = N.round(value, 4294967296, N.HALF_EVEN) */
        return rounded;
    }
}
