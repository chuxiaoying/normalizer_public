import normalizer.intrinsics.N;

class LabelService {
    @N.Nullable
    String normalizeLabel(@N.Nullable String raw) {
        return raw == null ? null : N.trim(raw);
    }
}

class Beans {
    static final LabelService ENTRY = new LabelService();
}
