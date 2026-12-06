class MixedTemporal {
    static int settle(int[] options, int hi) {
        int acquired;
        /* @normalizer-ir acquired = first from [2, hi) as i where i > 3 yield i else 6 */
        int selected;
        /* @normalizer-ir selected = choose from options else acquired */
        return selected;
    }
}
