import normalizer.intrinsics.N;
import java.math.BigDecimal;

class DecimalRound {
    static BigDecimal run(BigDecimal value, int places) {
        BigDecimal rounded;
        /* @normalizer-ir rounded = N.round(value, places, N.HALF_EVEN) */
        return rounded;
    }
}
