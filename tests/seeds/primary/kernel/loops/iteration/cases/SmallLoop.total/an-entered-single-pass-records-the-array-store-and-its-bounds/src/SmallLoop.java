class SmallLoop {
    static int total(boolean change, int[] values, int next) {
        while (change) { values[0] = next; break; }
        return next;
    }
}
