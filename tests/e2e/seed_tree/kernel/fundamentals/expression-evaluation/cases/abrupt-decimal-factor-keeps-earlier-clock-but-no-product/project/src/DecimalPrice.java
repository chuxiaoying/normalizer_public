import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal amount) {
        return N.multiply(observe(amount), stop());
    }

    private static BigDecimal observe(BigDecimal amount) {
        N.currentTimeMillis();
        return amount;
    }

    private static BigDecimal stop() {
        throw new IllegalArgumentException("invalid factor");
    }
}
