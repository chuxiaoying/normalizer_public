class SwitchMode {
    static int classify(int code) {
        return switch (code) {
            case 0 -> {
                String message = "blocked" + " zero";
                throw new IllegalArgumentException(message);
            }
            default -> 5;
        };
    }
}
