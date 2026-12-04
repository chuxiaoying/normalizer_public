class SmallLoop {
    static int total(boolean enabled, boolean chosen) {
        while (enabled) {
            if (chosen) { return 7; }
            return 9;
        }
        return 2;
    }
}
