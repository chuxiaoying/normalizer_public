import java.math.BigDecimal;

class SmallLoop {
    static BigDecimal total(BigDecimal charge) {
        int shipped = 7;
        BigDecimal billed;
        /* @normalizer-ir shipped += sum from [1, 4) */
        /* @normalizer-ir billed = round(charge, 1, HALF_UP) */
        if (shipped >= 10) return billed;
        return charge;
    }
}
