import java.util.HashMap;
import normalizer.intrinsics.N;
class Caption {
    @N.Nullable static String select(boolean cleared, String fallback) {
        HashMap<String, String> captions = new HashMap<>();
        captions.put("main", "pending");
        switch (1) {
            case 1:
                if (cleared) break;
                captions.put("main", null);
                break;
            default:
                captions.put("main", "unreachable");
        }
        @N.Nullable String selected = captions.getOrDefault("main", fallback);
        return selected;
    }
}
