class SmallLoop {
    static int total(boolean enabled) {
        while (enabled && !enabled) { continue; }
        return 2;
    }
}
