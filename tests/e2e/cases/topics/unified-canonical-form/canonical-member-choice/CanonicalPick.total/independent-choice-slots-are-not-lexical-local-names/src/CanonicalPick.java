class CanonicalPick {
    static int total(int[] values, int backup) {
        int before;
        /* @normalizer-ir before = choose from values else backup */
        int after;
        /* @normalizer-ir after = choose from values else backup */
        return after + before + 3;
    }
}
