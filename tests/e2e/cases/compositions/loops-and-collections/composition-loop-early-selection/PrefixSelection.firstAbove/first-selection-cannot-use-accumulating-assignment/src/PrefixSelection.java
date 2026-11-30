class PrefixSelection {
    static int firstAbove(int hi) {
        int selected = 10;
        /* @normalizer-ir selected += first from [0, hi) as i yield i else 0 */
        return selected;
    }
}
