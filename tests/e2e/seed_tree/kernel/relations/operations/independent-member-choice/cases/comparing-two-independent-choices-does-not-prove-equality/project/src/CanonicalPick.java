class CanonicalPick {
    static boolean total(int[] values, int backup) {
        int first;
        /* @normalizer-ir first = choose from values else backup */
        int second;
        /* @normalizer-ir second = choose from values else backup */
        return first == second;
    }
}
