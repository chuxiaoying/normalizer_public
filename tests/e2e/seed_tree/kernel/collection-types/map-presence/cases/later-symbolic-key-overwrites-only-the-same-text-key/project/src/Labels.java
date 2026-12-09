import java.util.LinkedHashMap;
import normalizer.intrinsics.N;

class Labels {
    @N.Nullable
    static String read(String first, String next) {
        var slots = new LinkedHashMap<String, String>();
        slots.put(first, "old");
        slots.put(next, null);
        return slots.getOrDefault(first, "absent");
    }
}
