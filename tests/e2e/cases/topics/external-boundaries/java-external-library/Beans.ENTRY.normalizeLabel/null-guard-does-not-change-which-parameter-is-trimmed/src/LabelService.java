import normalizer.intrinsics.N;

class LabelService {
    @N.Nullable
    String normalizeLabel(@N.Nullable String raw, @N.Nullable String other) {
        return raw == null ? null : N.trim(other);
    }
}

class Beans {
    static final LabelService ENTRY = new LabelService();
}
