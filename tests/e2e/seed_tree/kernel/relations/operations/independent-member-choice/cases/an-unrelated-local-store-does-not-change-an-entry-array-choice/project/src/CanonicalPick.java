class CanonicalPick {
    static int total(int[] values, int backup) {
        int[] local = {5};
        local[0] = 3;
        int selected;
        /* @normalizer-ir selected = choose from values else backup */
        return selected + local[0];
    }
}
