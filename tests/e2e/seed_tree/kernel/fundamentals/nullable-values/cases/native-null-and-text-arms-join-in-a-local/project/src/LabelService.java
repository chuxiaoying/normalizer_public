import normalizer.intrinsics.N;

class LabelService {
    @N.Nullable
    String normalizeLabel(@N.Nullable String raw) {
        @N.Nullable String selected = raw == null ? null : raw;
        return selected;
    }
}

class Beans {
    static final LabelService ENTRY = new LabelService();
}
