import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(int marker, String fallback) {
        int captions = marker;
        @N.Nullable String selected = captions.getOrDefault("main", fallback);
        return selected;
    }
}
