import java.util.LinkedHashMap;
import java.util.Map;
import normalizer.intrinsics.N;
class Entry {
    @N.Nullable static String run() {
        Map<String, String> captions = null;
        return captions.getOrDefault("k", "fallback");
    }
}
