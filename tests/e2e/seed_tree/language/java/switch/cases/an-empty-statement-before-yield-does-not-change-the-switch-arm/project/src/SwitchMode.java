class SwitchMode {
    static int classify(int code) {
        return switch (code) {
            case 0 -> {
                ;
                yield 41;
            }
            default -> 17;
        };
    }
}
