import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(boolean tiesEven) {
        BigDecimal exact; /* @normalizer-ir exact = 125.0 */
        return tiesEven ? N.round(exact, -1, N.HALF_EVEN) : N.round(exact, -1, N.HALF_UP);
    }
}
