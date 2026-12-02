import java.math.BigDecimal;

class DecimalPrice {
    static BigDecimal roundPrice() {
        int units = 3;
        BigDecimal value;
        /* @normalizer-ir value = round(units, 2, HALF_UP) */
        return value;
    }
}
