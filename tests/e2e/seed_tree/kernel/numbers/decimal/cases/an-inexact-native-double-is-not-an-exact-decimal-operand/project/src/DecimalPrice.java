import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal value, double rate) {
        return N.multiply(value, rate);
    }
}
