class SmallLoop {
    static int total(boolean active, int value) {
        if (active) return 2;
        while (active) { value = value + 7; }
        return value;
    }
}
