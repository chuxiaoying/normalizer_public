class SwitchMode {
    static int classify(boolean expedited, boolean approved) {
        int mode = expedited ? 0 : 2;
        return switch (mode) {
            case 0 -> {
                if (!approved) {
                    throw new IllegalArgumentException("approval required");
                }
                yield 10;
            }
            default -> 20;
        };
    }
}
