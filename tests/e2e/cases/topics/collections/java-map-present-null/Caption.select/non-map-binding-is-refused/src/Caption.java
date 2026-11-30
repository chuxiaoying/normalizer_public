import normalizer.intrinsics.N;

class CaptionMap {}
class Caption {
    @N.Nullable
    static String select(int marker, String fallback) {
        int captions = marker;
        @N.Nullable String selected;
        /* @normalizer-ir selected = value.map_get_or(captions, "main", fallback) */
        return selected;
    }
}
