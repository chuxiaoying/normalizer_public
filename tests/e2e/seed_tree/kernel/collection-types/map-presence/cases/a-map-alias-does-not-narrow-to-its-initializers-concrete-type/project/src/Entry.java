import java.util.HashMap;
import java.util.Map;
class Entry {
    static int run() {
        Map<String, String> source = new HashMap<String, String>();
        HashMap<String, String> concrete = source;
        return 3;
    }
}
