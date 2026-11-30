class Offers {
    static int sample(int[] values, int backup, int cap) {
        int preferred;
        /* @normalizer-ir preferred = choose from values else backup */
        int limit;
        /* @normalizer-ir limit = choose from values else cap */
        return limit >= preferred ? limit : preferred;
    }
}
