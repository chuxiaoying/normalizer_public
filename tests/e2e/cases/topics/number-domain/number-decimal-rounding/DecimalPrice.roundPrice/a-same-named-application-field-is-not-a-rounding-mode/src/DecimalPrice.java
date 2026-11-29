import java.math.BigDecimal;
import normalizer.intrinsics.N;

class RatePolicy {
    int HALF_UP = 1;
}
class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal value) {
        RatePolicy policy = new RatePolicy();
        return N.round(value, 2, policy.HALF_UP);
    }
}
