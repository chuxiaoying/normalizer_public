import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal value, boolean roundHalfUp) {
        return N.round(value, 2, roundHalfUp ? N.HALF_UP : N.HALF_EVEN);
    }
}
