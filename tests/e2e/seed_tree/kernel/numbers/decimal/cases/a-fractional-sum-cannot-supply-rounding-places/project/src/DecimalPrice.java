import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(int[] shares, BigDecimal weight, BigDecimal amount) {
        BigDecimal places;
        /* @normalizer-ir
           places = sum from shares as share yield share * weight
        */
        return N.round(amount, places, N.HALF_EVEN);
    }
}
