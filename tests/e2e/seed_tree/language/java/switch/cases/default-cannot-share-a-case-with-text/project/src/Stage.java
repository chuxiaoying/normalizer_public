class Stage {
    static int read(String mode) {
        return switch (mode) {
            case "ready", default -> 1;
        };
    }
}
