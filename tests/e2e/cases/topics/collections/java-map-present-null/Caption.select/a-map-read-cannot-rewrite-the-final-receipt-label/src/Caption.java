import java.math.BigDecimal;
import normalizer.intrinsics.N;

class CaptionMap {}
class Caption {
    @N.Nullable
    static String select(boolean cleared, String fallback, BigDecimal fee) {
        CaptionMap captions;
        /* @normalizer-ir captions = value.map_empty(text, text?) */
        if (cleared) {
            /* @normalizer-ir captions = value.map_put(captions, "main", null) */
        }
        @N.Nullable final String label = fallback;
        BigDecimal billed;
        /* @normalizer-ir label = value.map_get_or(captions, "main", fallback) */
        /* @normalizer-ir billed = round(fee, 2, HALF_UP) */
        return label == null ? null : label + billed;
    }
}
