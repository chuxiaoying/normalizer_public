import java.math.BigDecimal;

class Demo {
    static BigDecimal run(BigDecimal value) {
        BigDecimal total = value;
        /* @normalizer-ir total = round(1.5 * 2, 0, HALF_UP) */
        return total;
    }
}
