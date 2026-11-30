import normalizer.intrinsics.N;

record String(int code) {}

class LabelService {
    java.lang.String normalizeLabel(java.lang.String raw, java.lang.String fallback) {
        String label = new String(7);
        return N.trim(label);
    }
}

class Beans {
    static final LabelService ENTRY = new LabelService();
}
