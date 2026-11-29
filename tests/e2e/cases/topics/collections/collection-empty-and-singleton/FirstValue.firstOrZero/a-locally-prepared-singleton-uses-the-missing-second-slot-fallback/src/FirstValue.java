class FirstValue {
    static int firstOrZero(boolean hasSecond, int first, int second, int fallback) {
        int[] values = hasSecond ? new int[] { first, second } : new int[] { first };
        int selected;
        /* @normalizer-ir selected = first from values[1:] else fallback */
        return selected;
    }
}
