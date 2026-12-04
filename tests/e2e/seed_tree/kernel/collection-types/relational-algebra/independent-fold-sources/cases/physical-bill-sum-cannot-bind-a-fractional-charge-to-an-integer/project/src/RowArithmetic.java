import java.math.BigDecimal;
class Bill { int amount; }
class RowArithmetic {
    static int sum(BigDecimal rate) {
        Bill[] bills;
        /* @normalizer-ir bills = from bill as b yield { amount: b.amount } */
        int adjusted;
        /* @normalizer-ir adjusted = sum from bills as b yield b.amount * rate */
        int billed;
        /* @normalizer-ir billed = sum from bills as b yield b.amount * adjusted */
        int count;
        /* @normalizer-ir count = count from bills as b where billed - rate > 0 */
        return count;
    }
}
