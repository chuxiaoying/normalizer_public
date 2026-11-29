import normalizer.intrinsics.N;

class LabelService {
    String normalizeLabel(boolean useShippingLabel) {
        @N.Nullable String backup = useShippingLabel ? "  Shipping  " : null;
        if (backup == null) return "General";
        return N.defaultIfBlank("", N.trim(backup));
    }
}

class Beans {
    static final LabelService ENTRY = new LabelService();
}
