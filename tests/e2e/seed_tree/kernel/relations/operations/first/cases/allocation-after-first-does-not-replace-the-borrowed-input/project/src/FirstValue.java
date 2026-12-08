class FirstValue {
    static int firstOrZero(int[] values) {
        int selected;
        /* @normalizer-ir selected = first from values else 0 */
        int[] local = {selected, 1};
        return local[0];
    }
}
