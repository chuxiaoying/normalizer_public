class Entry {
    static int run(int upper, boolean stop) {
        int count = 0;
        for (int i = 0; i < upper; i += 2) {
            if (stop) break;
            count = count + 1;
        }
        return count;
    }
}
