class Entry {
    static int run() {
        int count = 0;
        for (byte i = 126; i < 128; i++) {
            count++;
        }
        return count;
    }
}
