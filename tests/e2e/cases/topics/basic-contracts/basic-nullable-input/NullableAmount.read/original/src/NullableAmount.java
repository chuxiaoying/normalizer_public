import normalizer.intrinsics.N;
import java.math.BigDecimal;

class NullableAmount {
    static int read(@N.Nullable BigDecimal amount) {
        return amount == null ? 0 : 1;
    }
}
