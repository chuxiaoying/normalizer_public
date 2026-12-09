import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalRound {
    static BigDecimal run(BigDecimal value, int places) {
        return N.round(value, places, N.HALF_EVEN);
    }
}
