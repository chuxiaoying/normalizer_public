class Stage {
    static int read(String mode) {
        switch (mode) {
            case "\uD800\uDC00\uD800":
                return 4;
            case "\uE000\uD800":
                return 3;
            default:
                return 0;
        }
    }
}
