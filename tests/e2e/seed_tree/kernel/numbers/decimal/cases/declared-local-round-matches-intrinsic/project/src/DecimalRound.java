import normalizer.intrinsics.N;
import java.math.BigDecimal;

class DecimalRound {
    static BigDecimal round(BigDecimal value) {
        BigDecimal rounded;
        /* @normalizer-ir rounded = N.round(value, 2, N.HALF_UP) */
        return rounded;
    }
}
