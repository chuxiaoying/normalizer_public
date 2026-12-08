class Entry {
    static long run(boolean small, long dynamic, long base) {
        long bound = small ? 2L : dynamic;
        long total = base;
        for (long i = 0L; i < bound; i++) {
            total = total * 2L + i;
        }
        return total;
    }
}
