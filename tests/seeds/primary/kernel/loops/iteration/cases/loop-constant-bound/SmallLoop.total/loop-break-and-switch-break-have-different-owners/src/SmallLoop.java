class SmallLoop {
    static int total(int mode, boolean enabled) {
        int value = 0;
        switch (mode) {
            case 1:
                while (enabled) { value = 3; break; }
                value = value + 1;
                break;
            default:
                value = 5;
        }
        return value;
    }
}
