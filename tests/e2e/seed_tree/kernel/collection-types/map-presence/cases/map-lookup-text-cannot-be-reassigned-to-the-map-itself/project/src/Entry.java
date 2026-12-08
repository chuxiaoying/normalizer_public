import java.util.HashMap;
class Entry {
    static int run() {
        HashMap<String, String> labels = new HashMap<>();
        labels = labels.getOrDefault("primary", "fallback");
        return 7;
    }
}
