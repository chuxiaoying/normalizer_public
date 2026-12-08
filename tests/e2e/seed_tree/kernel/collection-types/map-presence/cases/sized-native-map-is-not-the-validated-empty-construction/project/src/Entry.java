import java.util.LinkedHashMap;
import java.util.Map;
class Entry { static String run() { Map<String,String> m = new LinkedHashMap<String,String>(4); return m.getOrDefault("a", "b"); } }
