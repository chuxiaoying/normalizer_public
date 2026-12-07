import normalizer.intrinsics.N;
import java.math.BigDecimal;

class Demo {
    static BigDecimal run(BigDecimal value) {
        BigDecimal total = value;
        /* @normalizer-ir total = N.round(1.5 * 2, 0, N.HALF_UP) */
        return total;
    }
}
