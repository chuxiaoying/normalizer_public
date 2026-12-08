import normalizer.intrinsics.N;
import java.math.BigDecimal;

class DecimalPrice {
    static BigDecimal roundPrice() {
        int units = 3;
        BigDecimal value;
        /* @normalizer-ir value = N.round(units, 2, N.HALF_UP) */
        return value;
    }
}
