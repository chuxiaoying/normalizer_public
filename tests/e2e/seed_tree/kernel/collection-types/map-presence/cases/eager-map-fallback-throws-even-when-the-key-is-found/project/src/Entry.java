import java.util.LinkedHashMap;
import java.util.Map;
import normalizer.intrinsics.N;
class MissingCaption extends RuntimeException {}
class Entry {
    static String unavailable() { throw new MissingCaption(); }
    @N.Nullable static String run() {
        Map<String, String> captions = new LinkedHashMap<>();
        captions.put("k", "found");
        return captions.getOrDefault("k", unavailable());
    }
}
