import normalizer.intrinsics.N;
class CaptionMap {}
class Caption {
    @N.Nullable static String select(boolean cleared, String fallback) {
        CaptionMap captions;
        /* @normalizer-ir captions = value.map_empty(text, text?) */
        /* @normalizer-ir captions = value.map_put(captions, "main", "pending") */
        switch (1) {
            case 1:
                if (cleared) break;
                /* @normalizer-ir captions = value.map_put(captions, "main", null) */
                break;
            default:
                /* @normalizer-ir captions = value.map_put(captions, "main", "unreachable") */
        }
        @N.Nullable String selected;
        /* @normalizer-ir selected = value.map_get_or(captions, "main", fallback) */
        return selected;
    }
}
