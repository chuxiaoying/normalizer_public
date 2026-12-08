import java.util.HashMap;
import normalizer.intrinsics.N;

class Counter {
    @N.EntryState
    int value;

    int read() {
        HashMap<String, String> captions = new HashMap<>();
        this.value = captions == null ? 0 : 1;
        return this.value;
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
