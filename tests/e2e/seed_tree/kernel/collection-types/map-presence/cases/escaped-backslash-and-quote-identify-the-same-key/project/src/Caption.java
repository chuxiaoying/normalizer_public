import java.util.HashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(boolean cleared, String fallback) {
        HashMap<String, String> captions = new HashMap<>();
        if (cleared) {
            captions.put("team\\West\"A", null);
        }
        @N.Nullable String selected = captions.getOrDefault("team\\West\"A", fallback);
        return selected;
    }
}
