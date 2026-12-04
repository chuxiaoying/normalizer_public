class SmallLoop {
    static int total(boolean enabled, int before) {
        int value = before;
        try {
            while (enabled) { value = before + 1; return 7; }
            return 2;
        } finally {
            return value;
        }
    }
}
