import normalizer.intrinsics.N;
class RangePayload {
    static int total(@N.Nullable int[] values) {
        int net;
        /* @normalizer-ir net = sum from [1, 3) as i yield values[i] */
        return net;
    }
}
