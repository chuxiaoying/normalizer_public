import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal amount) {
        N.currentTimeMillis();
        return N.multiply(amount, stop());
    }

    private static BigDecimal stop() {
        throw new IllegalArgumentException("invalid factor");
    }
}
