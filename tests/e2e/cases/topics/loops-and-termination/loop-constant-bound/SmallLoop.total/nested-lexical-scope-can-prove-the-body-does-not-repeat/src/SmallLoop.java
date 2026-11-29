class SmallLoop {
    static int total(boolean enabled, int before) {
        int value = before;
        while (enabled) {
            {
                value = before + 1;
                return value;
            }
        }
        return value;
    }
}
