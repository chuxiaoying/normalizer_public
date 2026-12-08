import java.util.HashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(boolean cleared, String fallback) {
        HashMap<String, String> captions = new HashMap<>();
        if (cleared) {
            HashMap<String, String> another = captions.put("main", null);
        }
        @N.Nullable String selected = captions.getOrDefault("main", fallback);
        return selected;
    }
}
