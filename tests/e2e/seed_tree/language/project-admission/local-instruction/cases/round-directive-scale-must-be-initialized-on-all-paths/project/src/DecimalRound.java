import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalRound {
    static BigDecimal run(BigDecimal value, boolean precise) {
        int places;
        if (precise) places = 2;
        BigDecimal rounded;
        /* @normalizer-ir rounded = N.round(value, places, N.HALF_EVEN) */
        return rounded;
    }
}
