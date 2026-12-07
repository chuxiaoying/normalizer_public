import java.util.LinkedHashMap;
import java.util.Map;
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
        Map<String, String> captions = new LinkedHashMap<>();
        if (true) {
            captions.put("main", null);
        }
        @N.Nullable String selected = captions.getOrDefault("main", defaults.get());
        return selected;
    }
}
