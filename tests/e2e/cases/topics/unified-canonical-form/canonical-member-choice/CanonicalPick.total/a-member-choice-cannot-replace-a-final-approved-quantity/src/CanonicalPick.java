import java.math.BigDecimal;

class CanonicalPick {
    static BigDecimal total(int[] values, int backup, BigDecimal price) {
        final int approved = backup;
        BigDecimal billed;
        /* @normalizer-ir approved = choose from values else backup */
        /* @normalizer-ir billed = round(price, 2, HALF_UP) */
        if (approved > 0) return billed;
        return price;
    }
}
