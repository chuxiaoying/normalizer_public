class Entry {
    static int run(boolean stop) {
        int upper = 10;
        int count = 5;
        for (int i = 0; i < upper; i = i + 3) {
            if (stop) break;
            count = count + 1;
        }
        return count;
    }
}
