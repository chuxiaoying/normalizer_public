class SmallLoop {
    static int total(boolean enabled, boolean repeat) {
        while (enabled) {
            if (repeat) continue;
            break;
        }
        return 2;
    }
}
