class Entry {
    static int run(boolean flag) {
        int upper = flag ? -124 : -126;
        int count = 0;
        for (byte i = -128; i < upper; i++) {
            count++;
        }
        return count;
    }
}
