class MixedTemporal {
    static int settle(int[] options, int hi, int threshold, boolean useSchedule, int flatFallback) {
        if (useSchedule) {
            int scheduleFallback;
            /* @normalizer-ir scheduleFallback = sum from [1, hi) as i where i > threshold yield i * i */
            int selected;
            /* @normalizer-ir selected = choose from options else scheduleFallback */
            return selected;
        }
        int selected;
        /* @normalizer-ir selected = choose from options else flatFallback */
        return selected;
    }
}
