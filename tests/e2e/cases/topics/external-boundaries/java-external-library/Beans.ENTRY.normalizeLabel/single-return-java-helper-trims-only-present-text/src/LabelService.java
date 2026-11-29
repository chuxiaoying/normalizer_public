import normalizer.intrinsics.N;

class LabelService {
    String normalizeLabel(@N.Nullable String raw, String fallback) {
        return presentTrim(null) + presentTrim("  item  ");
    }

    String presentTrim(@N.Nullable String value) {
        return value == null ? "missing:" : N.trim(value);
    }
}
class Beans {
    static final LabelService ENTRY = new LabelService();
}
