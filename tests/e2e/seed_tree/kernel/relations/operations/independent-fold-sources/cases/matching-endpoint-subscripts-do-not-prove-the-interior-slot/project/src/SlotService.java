class SlotService {
    static int total(int[] values) {
        if (values.length < 1) return 0;
        int result;
        /* @normalizer-ir result = sum from [0, 3) as i yield values[i * (2 - i)] */
        return result;
    }
}
