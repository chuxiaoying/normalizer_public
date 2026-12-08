import java.util.HashMap;
import java.util.Map;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(boolean detached) {
        Map<String, String> original = new HashMap<>();
        Map<String, String> alias = original;
        if (detached) {
            alias = new HashMap<>();
        }
        alias.put("k", "new");
        return original.getOrDefault("k", "missing");
    }
}
