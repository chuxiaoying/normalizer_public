import java.math.BigDecimal;
import normalizer.intrinsics.N;

record Offer(Object payload) {
    BigDecimal read() { return payload; }
}
class Quote {
    static BigDecimal select(Offer[] offers, Offer fallback) {
        Offer chosen;
        /* @normalizer-ir chosen = choose from offers else fallback */
        return N.round(chosen.read(), 2, N.HALF_UP);
    }
}
