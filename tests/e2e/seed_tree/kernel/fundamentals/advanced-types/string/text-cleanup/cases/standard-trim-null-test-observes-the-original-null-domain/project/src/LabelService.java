import normalizer.intrinsics.N;

class LabelService {
    static boolean isMissing(@N.Nullable String raw) {
        return N.trim(raw) == null;
    }
}
