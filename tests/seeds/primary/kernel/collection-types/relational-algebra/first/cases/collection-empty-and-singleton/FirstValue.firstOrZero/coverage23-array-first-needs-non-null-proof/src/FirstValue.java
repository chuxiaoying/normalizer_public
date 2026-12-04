import normalizer.intrinsics.N;
class FirstValue {
    static int firstOrZero(@N.Nullable int[] values) {
        int[] hints = {3, 8};
        int defaultValue = hints[1];
        int selected;
        /* @normalizer-ir selected = first from values else defaultValue */
        return selected;
    }
}
