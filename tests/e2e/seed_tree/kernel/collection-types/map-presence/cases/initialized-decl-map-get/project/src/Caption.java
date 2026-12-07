import java.util.HashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(int marker, String fallback) {
        HashMap<String, String> captions = new HashMap<>();
        @N.Nullable String selected = "old";
        selected = captions.getOrDefault("main", fallback);
        return selected;
    }
}
