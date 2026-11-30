import normalizer.intrinsics.N;

class CaptionMap {}
class Caption {
    @N.Nullable
    static String select(int marker) {
        CaptionMap captions;
        /* @normalizer-ir captions = value.map_empty(text, text?) */
        @N.Nullable String selected;
        /* @normalizer-ir selected = value.map_get_or(captions, "main", "none") */
        /* @normalizer-ir captions = value.map_empty(text, text?) */
        return selected;
    }
}
