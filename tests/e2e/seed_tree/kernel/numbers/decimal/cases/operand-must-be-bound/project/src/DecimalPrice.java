import normalizer.intrinsics.N;
import java.math.BigDecimal;

class DecimalPrice {
    static BigDecimal roundPrice() {
        BigDecimal value;
        /* @normalizer-ir value = N.round(missing, 2, N.HALF_UP) */
        return value;
    }
}
