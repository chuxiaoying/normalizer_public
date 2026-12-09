import normalizer.intrinsics.N;
class LabelService {
    static String normalized() {
        return N.defaultIfBlank("known", null);
    }
}
