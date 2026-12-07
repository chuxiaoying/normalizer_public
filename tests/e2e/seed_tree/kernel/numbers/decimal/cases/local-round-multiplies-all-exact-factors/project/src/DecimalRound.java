import normalizer.intrinsics.N;
import java.math.BigDecimal;

class DecimalRound {
    static BigDecimal run() {
        BigDecimal rounded;
        /* @normalizer-ir rounded = N.round(1.005 * -3, 2, N.HALF_EVEN) */
        return rounded;
    }
}
