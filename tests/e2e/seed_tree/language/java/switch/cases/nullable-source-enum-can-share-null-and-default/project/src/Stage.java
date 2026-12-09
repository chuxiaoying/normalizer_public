enum Mode { READY, WAITING }

class Stage {
    static int read(int code) {
        Mode mode = code < 0 ? null : (code == 0 ? Mode.READY : Mode.WAITING);
        return switch (mode) {
            case READY -> 1;
            case null, default -> 0;
        };
    }
}
