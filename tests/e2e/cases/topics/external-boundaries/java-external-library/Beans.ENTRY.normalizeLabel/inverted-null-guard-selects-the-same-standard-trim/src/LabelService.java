import normalizer.intrinsics.N;

class LabelService {
    @N.Nullable
    String normalizeLabel(@N.Nullable String raw) {
        return raw != null ? N.trim(raw) : null;
    }
}

class Beans {
    static final LabelService ENTRY = new LabelService();
}
