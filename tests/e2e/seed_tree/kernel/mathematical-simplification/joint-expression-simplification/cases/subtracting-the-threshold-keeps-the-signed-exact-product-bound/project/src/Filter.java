import java.math.BigDecimal;
import normalizer.intrinsics.N;
class Filter {
    static int run(int[] orders, BigDecimal quantity, BigDecimal factor, BigDecimal minimum) {
        BigDecimal projected = N.multiply(factor, quantity);
        int count;
        /* @normalizer-ir count = count from orders as item where 0 > projected - minimum */
        return count;
    }
}
