class RangePayload {
    static int total(int[] values, int page) {
        int start = page * 3; if (start < 0) return 0; if (start + 2 > values.length) return 0;
        int net;
        /* @normalizer-ir net = sum from [0, 2) as i yield values[i + page * 3] */
        return net;
    }
}
