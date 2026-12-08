class Entry {
    static long run() {
        var prefix = ~(3L << 34);
        var suffix = -9L >> 65;
        return prefix + suffix;
    }
}
