import java.util.HashMap;
import normalizer.intrinsics.N;

class CaptionUnavailable extends RuntimeException {}
class CaptionService {
    native String get() throws CaptionUnavailable;
}
class FallbackCaption {
    static final FallbackCaption INSTANCE = new FallbackCaption(new CaptionService());

    @N.External private final CaptionService defaults;
    FallbackCaption(CaptionService defaults) { this.defaults = defaults; }

    @N.Nullable String select(boolean cleared) {
        HashMap<String, String> captions = new HashMap<>();
        if (cleared) {
            captions.put("main", null);
        }
        String fallback = defaults.get();
        @N.Nullable String selected = captions.getOrDefault("main", fallback);
        return selected;
    }
}
