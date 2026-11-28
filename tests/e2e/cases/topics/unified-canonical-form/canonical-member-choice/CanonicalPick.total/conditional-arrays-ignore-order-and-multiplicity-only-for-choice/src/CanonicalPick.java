class CanonicalPick {
    static int total(int[] values, int backup, boolean preferLeft) {
        int[] left = {7, 2, 7};
        int[] right = {2, 7};
        int[] selected = preferLeft ? left : right;
        int first;
        /* @normalizer-ir first = choose from selected else backup */
        int second;
        /* @normalizer-ir second = choose from selected else backup */
        return first + second;
    }
}
