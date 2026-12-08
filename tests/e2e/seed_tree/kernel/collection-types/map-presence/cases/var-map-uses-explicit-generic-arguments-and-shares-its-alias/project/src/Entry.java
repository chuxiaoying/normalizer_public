import java.util.LinkedHashMap;

class Entry {
    static String run(String key, String value) {
        var values = new LinkedHashMap<String, String>();
        var alias = values;
        alias.put(key, value);
        return values.getOrDefault(key, "missing");
    }
}
