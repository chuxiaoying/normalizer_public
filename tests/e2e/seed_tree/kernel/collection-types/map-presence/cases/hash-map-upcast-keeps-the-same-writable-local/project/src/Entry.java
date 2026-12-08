import java.util.HashMap;
import java.util.LinkedHashMap;
class Entry {
  static String run() {
    LinkedHashMap<String,String> original = new LinkedHashMap<>();
    HashMap<String,String> alias = original;
    alias.put("key","new");
    return original.getOrDefault("key","missing");
  }
}
