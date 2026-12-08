class Entry {
    static long run() {
        byte[] values = { -128 };
        values[0]--;
        return values[0];
    }
}
