import normalizer.intrinsics.N;
class AppFormatter {
    String trim(String raw) { return "app"; }
    String defaultIfBlank(String value, String fallback) { return value; }
}
class LabelService {
    String normalizeLabel(String raw, String fallback) {
        AppFormatter N = new AppFormatter();
        return N.defaultIfBlank(N.trim(raw), fallback);
    }
}
class Beans {
    static final LabelService ENTRY = new LabelService();
}
