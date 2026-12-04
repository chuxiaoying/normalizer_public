import java.math.BigDecimal;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal amount, boolean refund) {
        return refund ? -amount : amount;
    }
}
