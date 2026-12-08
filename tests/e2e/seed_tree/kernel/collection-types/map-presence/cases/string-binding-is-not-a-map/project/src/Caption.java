import java.util.HashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(String marker) {
        String captions = marker;
        captions = new HashMap<>();
        @N.Nullable String selected = captions.getOrDefault("main", "none");
        return selected;
    }
}
