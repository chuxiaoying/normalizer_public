import normalizer.intrinsics.N;

class LabelService {
    String normalizeLabel(@N.Nullable String raw, @N.Nullable String other, String fallback) {
        return raw == null ? fallback : N.defaultIfBlank(other, fallback);
    }
}

class Beans {
    static final LabelService ENTRY = new LabelService();
}
