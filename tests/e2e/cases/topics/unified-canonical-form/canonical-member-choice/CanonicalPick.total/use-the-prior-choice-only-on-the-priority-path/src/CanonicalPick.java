class CanonicalPick {
    static int total(int[] values, int[] options, boolean priority) {
        int backup = 7;
        if (priority) {
            int prior;
            /* @normalizer-ir prior = choose from options else 1 */
            backup = prior;
        }
        int selected;
        /* @normalizer-ir selected = choose from values else backup */
        return selected;
    }
}
