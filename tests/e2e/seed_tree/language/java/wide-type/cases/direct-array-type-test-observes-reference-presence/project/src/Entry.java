class Entry {
    static boolean run() {
        byte[] values = { 3 };
        return values instanceof byte[] && !(null instanceof byte[]);
    }
}
