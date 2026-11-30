import normalizer.intrinsics.N;

class CaptionMap {}
class Caption {
    static String select(int marker) {
        int captions = marker;
        /* @normalizer-ir captions = value.map_put(captions, "main", null) */
        return "x";
    }
}
