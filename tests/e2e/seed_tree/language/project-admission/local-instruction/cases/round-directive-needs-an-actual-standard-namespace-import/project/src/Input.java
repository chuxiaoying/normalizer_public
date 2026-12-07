import java.math.BigDecimal;
class Input {
    static BigDecimal run(BigDecimal value) {
        BigDecimal target = value;
        /* @normalizer-ir target = N.round(value, 2, N.HALF_EVEN) */
        return target;
    }
}
