import java.util.HashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(boolean cleared, String fallback) {
        HashMap<String, String> captions = new HashMap<>();
        if (cleared) {
            captions.put("main", fallback);
        }
        @N.Nullable String selected = captions.getOrDefault("main", "missing");
        return selected;
    }
}
