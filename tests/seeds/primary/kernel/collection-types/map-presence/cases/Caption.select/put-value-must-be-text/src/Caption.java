import normalizer.intrinsics.N;

class CaptionMap {}
class Caption {
    @N.Nullable
    static String select(int marker) {
        CaptionMap captions;
        /* @normalizer-ir captions = value.map_empty(text, text?) */
        /* @normalizer-ir captions = value.map_put(captions, "main", marker) */
        @N.Nullable String selected;
        /* @normalizer-ir selected = value.map_get_or(captions, "main", "none") */
        return selected;
    }
}
