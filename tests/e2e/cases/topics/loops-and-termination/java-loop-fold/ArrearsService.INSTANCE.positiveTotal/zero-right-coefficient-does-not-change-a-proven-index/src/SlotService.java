class SlotService {
    static int total(int[] values) {
        if (values.length < 2) return 0;
        int result;
        /* @normalizer-ir result = sum from [0, 2) as i yield values[i + i * 0] */
        return result;
    }
}
