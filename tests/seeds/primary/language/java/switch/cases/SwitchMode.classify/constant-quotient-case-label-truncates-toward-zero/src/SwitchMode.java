class SwitchMode {
    static int classify(boolean refunded) {
        int mode = refunded ? -3 : -4;
        return switch (mode) {
            case -7 / 2 -> 6;
            default -> 1;
        };
    }
}
