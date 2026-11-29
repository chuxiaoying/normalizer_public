import normalizer.intrinsics.N;

class LabelService {
    String normalizeLabel(int[] values) {
        return N.defaultIfBlank("label", values[-1] > 0 ? "positive" : "other");
    }
}

class Beans {
    static final LabelService ENTRY = new LabelService();
}
