class SwitchMode {
    static int classify(int code) {
        return switch (code) {
            case 0 -> 7;
            default -> 13;
            default -> 19;
        };
    }
}
