import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal value, String places) {
        return N.round(value, places, N.HALF_UP);
    }
}
