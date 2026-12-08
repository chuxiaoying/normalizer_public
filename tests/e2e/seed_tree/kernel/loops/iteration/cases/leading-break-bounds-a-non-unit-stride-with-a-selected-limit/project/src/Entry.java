class Entry {
    static int run(boolean flag) {
        int upper = flag ? 20 : 1;
        int count = 0;
        for (int i = 0; i < upper; i += 2) {
            if (i >= 6) break;
            count++;
        }
        return count;
    }
}
