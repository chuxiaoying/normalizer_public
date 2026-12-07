import java.util.LinkedHashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(boolean cleared, String fallback) {
        LinkedHashMap<String, String> captions = new LinkedHashMap<>();
        if (cleared) captions.put("main", null);
        @N.Nullable final String label = fallback;
        label = captions.getOrDefault("main", fallback);
        return label;
    }
}
