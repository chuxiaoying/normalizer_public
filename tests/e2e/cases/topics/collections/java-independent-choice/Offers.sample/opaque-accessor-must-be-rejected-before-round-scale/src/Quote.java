import java.math.BigDecimal;
import normalizer.intrinsics.N;

record Offer(Object payload) {
    int read() { return payload; }
}
class Quote {
    static BigDecimal select(BigDecimal amount, Offer[] offers, Offer fallback) {
        Offer chosen;
        /* @normalizer-ir chosen = choose from offers else fallback */
        return N.round(amount, chosen.read(), N.HALF_UP);
    }
}
