import java.util.HashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(int marker) {
        HashMap<String, String> captions = null;
        captions = new HashMap<>();
        return captions.getOrDefault("main", "empty");
    }
}
