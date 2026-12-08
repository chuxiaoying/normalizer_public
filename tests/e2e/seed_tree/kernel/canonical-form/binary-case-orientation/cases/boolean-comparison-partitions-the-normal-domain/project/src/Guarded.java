class Guarded {
    static int read(boolean allow, boolean left, boolean right) {
        if (!allow) throw new IllegalArgumentException();
        if (left != right) return 1;
        return 0;
    }
}
