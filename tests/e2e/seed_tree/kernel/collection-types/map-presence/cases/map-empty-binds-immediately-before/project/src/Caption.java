import java.util.HashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(int marker) {
        HashMap<String, String> captions = new HashMap<>();
        @N.Nullable String selected = captions.getOrDefault("main", "none");
        captions = new HashMap<>();
        captions.put("main", "new");
        return selected;
    }
}
