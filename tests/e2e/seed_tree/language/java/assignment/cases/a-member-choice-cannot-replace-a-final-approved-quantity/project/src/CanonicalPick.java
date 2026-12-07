import java.math.BigDecimal;
import normalizer.intrinsics.N;

class CanonicalPick {
    static BigDecimal total(int[] values, int backup, BigDecimal price) {
        final int approved = backup;
        BigDecimal billed;
        /* @normalizer-ir approved = choose from values else backup */
        /* @normalizer-ir billed = N.round(price, 2, N.HALF_UP) */
        if (approved > 0) return billed;
        return price;
    }
}
