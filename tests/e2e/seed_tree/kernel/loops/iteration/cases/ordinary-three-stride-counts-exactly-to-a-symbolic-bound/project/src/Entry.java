class Entry {
    static long run(long upper, boolean stop) {
        long count = 0;
        for (long i = 0; i < upper; i += 3L) {
            if (stop) break;
            count += 1;
        }
        return count;
    }
}
