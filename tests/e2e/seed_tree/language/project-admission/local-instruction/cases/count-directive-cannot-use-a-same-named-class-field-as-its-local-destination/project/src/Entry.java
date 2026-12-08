class Entry {
    static int total;
    static int run(int limit) {
        /* @normalizer-ir total = count from [0, limit) */
        return 0;
    }
}
