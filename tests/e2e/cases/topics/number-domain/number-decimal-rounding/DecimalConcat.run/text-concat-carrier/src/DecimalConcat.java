import java.math.BigDecimal;
import normalizer.intrinsics.N;

class DecimalConcat {
    static String run(BigDecimal value) {
        return N.round(value, 0, N.HALF_UP) + "x";
    }
}
