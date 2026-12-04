import normalizer.intrinsics.N;

class CanonicalLabel {
    static String label(String raw) {
        String fallback = raw;
        return N.defaultIfBlank(raw, fallback);
    }
}
