class Stage {
    static int read(boolean expedited) {
        int stage = expedited ? 0 : 2;
        return switch (stage) {
            case 0:
            case 1:
                yield 10;
            default:
                yield 20;
        };
    }
}
