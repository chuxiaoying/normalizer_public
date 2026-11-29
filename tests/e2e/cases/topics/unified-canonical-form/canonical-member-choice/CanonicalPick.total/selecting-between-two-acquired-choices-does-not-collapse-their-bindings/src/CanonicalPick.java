class CanonicalPick {
    static int total(int[] values, int backup, boolean preferFirst) {
        int first;
        /* @normalizer-ir first = choose from values else backup */
        int second;
        /* @normalizer-ir second = choose from values else backup */
        return preferFirst ? first : second;
    }
}
