import java.util.HashMap;

class Caption {
    static String select() {
        HashMap<String, String> slots = new HashMap<>();
        HashMap<String, String> pending = slots;
        pending.put("key", "old");
        slots = new HashMap<>();
        return slots.getOrDefault("key", "missing");
    }
}
