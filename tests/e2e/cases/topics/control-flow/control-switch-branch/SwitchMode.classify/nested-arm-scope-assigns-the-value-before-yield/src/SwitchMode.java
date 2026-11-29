class SwitchMode {
    static int classify(boolean express, boolean folded) {
        return switch (express ? 1 : 2) {
            case 1 -> {
                int units;
                {
                    int packaging = folded ? 2 : 5;
                    units = 8 - packaging;
                }
                int packaging = 3;
                yield units * packaging;
            }
            default -> 4;
        };
    }
}
