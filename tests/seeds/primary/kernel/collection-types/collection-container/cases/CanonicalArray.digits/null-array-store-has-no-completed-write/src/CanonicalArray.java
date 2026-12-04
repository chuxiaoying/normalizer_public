import normalizer.intrinsics.N;

class CanonicalArray {
    static int digits(@N.Nullable int[] values) {
        if (values == null) {
            values[0] = 9;
        }
        return values.length;
    }
}
