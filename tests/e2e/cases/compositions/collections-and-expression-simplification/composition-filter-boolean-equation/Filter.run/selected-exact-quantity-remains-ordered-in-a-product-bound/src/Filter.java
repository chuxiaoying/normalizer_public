import java.math.BigDecimal;
import normalizer.intrinsics.N;
class Filter {
    static int run(int[] orders, boolean estimated, BigDecimal quoted, BigDecimal measured, BigDecimal rate, BigDecimal minimum) {
        BigDecimal booked = estimated ? quoted : measured;
        BigDecimal projected = N.multiply(booked, rate);
        int count;
        /* @normalizer-ir count = count from orders as item where 0 > projected - minimum */
        return count;
    }
}
