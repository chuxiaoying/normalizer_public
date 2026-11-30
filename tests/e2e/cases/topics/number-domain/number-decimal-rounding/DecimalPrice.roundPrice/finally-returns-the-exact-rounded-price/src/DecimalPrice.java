import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal value) {
        try {
            return value;
        } finally {
            BigDecimal exact; /* @normalizer-ir exact = 2.345 */ return N.round(exact, 2, N.HALF_UP);
        }
    }
}
