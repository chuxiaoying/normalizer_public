import normalizer.intrinsics.N;
import java.util.HashMap;
class Caption {
    @N.Nullable
    static String select(boolean cleared, String fallback) {
        HashMap<String,String> captions = new HashMap<>();
        if (cleared) captions.put("main", null);
        return captions.getOrDefault("main", fallback);
    }
}
