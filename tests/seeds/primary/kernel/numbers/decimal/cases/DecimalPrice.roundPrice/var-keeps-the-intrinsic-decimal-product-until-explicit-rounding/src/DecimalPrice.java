import java.math.BigDecimal;
import normalizer.intrinsics.N;
class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal unitPrice, BigDecimal quantity) {
        var extendedPrice = N.multiply(unitPrice, quantity);
        return N.round(extendedPrice, 2, N.HALF_UP);
    }
}
