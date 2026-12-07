import java.util.LinkedHashMap;
import java.util.Map;
import normalizer.intrinsics.N;
class Entry {
    @N.Nullable static String run(boolean chooseFirst) {
        Map<String, String> first = new LinkedHashMap<>();
        Map<String, String> other = new LinkedHashMap<>();
        first.put("k", "first");
        other.put("k", "other");
        Map<String, String> captions = first;
        if (!chooseFirst) captions = other;
        if (chooseFirst) return captions.getOrDefault("k", "fallback");
        return "not-selected";
    }
}
