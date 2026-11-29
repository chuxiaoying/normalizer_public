import normalizer.intrinsics.N;

class CanonicalArray {
    static int digits(@N.Nullable int[] values) {
        if (values == null) {
            try {
                return values[0];
            } catch (NullPointerException unavailable) {
                return -7;
            }
        }
        return values.length;
    }
}
