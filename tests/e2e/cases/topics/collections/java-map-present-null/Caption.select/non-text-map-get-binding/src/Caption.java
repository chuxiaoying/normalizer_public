import normalizer.intrinsics.N;

class CaptionMap {}
class Caption {
    @N.Nullable
    static String select(int marker) {
        CaptionMap captions;
        /* @normalizer-ir captions = value.map_empty(text, text?) */
        int selected;
        /* @normalizer-ir selected = value.map_get_or(captions, "main", "none") */
        return "x";
    }
}
