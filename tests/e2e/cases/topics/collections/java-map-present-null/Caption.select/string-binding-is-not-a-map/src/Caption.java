import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(String marker) {
        String captions = marker;
        /* @normalizer-ir captions = value.map_empty(text, text?) */
        @N.Nullable String selected;
        /* @normalizer-ir selected = value.map_get_or(captions, "main", "none") */
        return selected;
    }
}
