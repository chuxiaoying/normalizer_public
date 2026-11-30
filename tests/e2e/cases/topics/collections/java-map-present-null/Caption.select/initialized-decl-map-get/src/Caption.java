import normalizer.intrinsics.N;

class CaptionMap {}
class Caption {
    @N.Nullable
    static String select(int marker, String fallback) {
        CaptionMap captions;
        /* @normalizer-ir captions = value.map_empty(text, text?) */
        @N.Nullable String selected = fallback;
        /* @normalizer-ir selected = value.map_get_or(captions, "main", fallback) */
        return selected;
    }
}
