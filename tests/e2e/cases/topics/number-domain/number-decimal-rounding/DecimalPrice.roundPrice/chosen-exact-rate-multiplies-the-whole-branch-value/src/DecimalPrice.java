import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(boolean discount, BigDecimal reduced, BigDecimal standard, BigDecimal units) {
        BigDecimal rate = discount ? reduced : standard;
        return N.multiply(rate, units);
    }
}
