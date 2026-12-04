class SmallLoop {
    static int total(boolean active, int value) {
        while (active) { value = value + 7; }
        return value;
    }
}
