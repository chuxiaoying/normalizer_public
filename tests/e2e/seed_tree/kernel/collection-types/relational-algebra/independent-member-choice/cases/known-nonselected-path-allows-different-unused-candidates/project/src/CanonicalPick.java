class CanonicalPick {
    static int total(int[] values, int backup, boolean preferLeft) {
        int[] left = {7, 2};
        int[] right = {9};
        int[] selected = preferLeft ? left : right;
        if (preferLeft) return backup;
        int answer;
        /* @normalizer-ir answer = choose from selected else backup */
        return answer;
    }
}
