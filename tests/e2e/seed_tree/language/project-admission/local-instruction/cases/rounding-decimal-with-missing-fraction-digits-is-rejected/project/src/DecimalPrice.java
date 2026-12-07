import java.math.BigDecimal;
import normalizer.intrinsics.N;
class DecimalPrice {
    static BigDecimal roundPrice() {
        BigDecimal rounded;
        /* @normalizer-ir rounded = N.round(1..2, 2, N.HALF_EVEN) */
        return rounded;
    }
}
