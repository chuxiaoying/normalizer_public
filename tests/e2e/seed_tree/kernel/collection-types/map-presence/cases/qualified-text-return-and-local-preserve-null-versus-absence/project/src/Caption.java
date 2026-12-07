import java.util.HashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static java.lang.String select(boolean cleared, String fallback) {
        HashMap<String, String> captions = new HashMap<>();
        if (cleared) {
            captions.put("main", null);
        }
        @N.Nullable java.lang.String selected = captions.getOrDefault("main", fallback);
        return selected;
    }
}
