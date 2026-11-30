import java.math.BigDecimal;
class RowArithmetic {
    static int sum(int[] loads, BigDecimal weight) {
        int priority;
        /* @normalizer-ir
           priority = sum from loads as units yield units * weight
        */
        switch (priority) {
            case 1: return 20;
            default: return 40;
        }
    }
}
