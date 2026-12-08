import java.util.HashMap;
import normalizer.intrinsics.N;

class Caption {
    @N.Nullable
    static String select(int marker) {
        HashMap<String, String> captions = new HashMap<>();
        String selected = "";
        selected = captions.getOrDefault("main", "none");
        return selected;
    }
}
