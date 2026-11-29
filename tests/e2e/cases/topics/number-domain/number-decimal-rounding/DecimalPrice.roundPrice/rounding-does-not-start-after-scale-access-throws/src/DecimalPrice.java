import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal value, int[] scales) {
        return N.round(value, scales[-1], N.HALF_UP);
    }
}
