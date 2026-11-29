class Guarded {
    static int read(int value) {
        if (value < 0) throw null;
        return value;
    }
}
