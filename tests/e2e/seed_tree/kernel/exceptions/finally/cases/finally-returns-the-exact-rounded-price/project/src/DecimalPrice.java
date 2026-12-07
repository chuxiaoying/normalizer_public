import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal value) {
        try {
            return value;
        } finally {
            BigDecimal exact;
            /* @normalizer-ir exact = N.round(2.345, 2, N.HALF_UP) */
            return exact;
        }
    }
}
