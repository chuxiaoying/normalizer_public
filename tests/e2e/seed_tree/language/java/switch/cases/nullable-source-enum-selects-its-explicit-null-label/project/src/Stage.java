enum Mode { READY }

class Stage {
    static int read(boolean absent) {
        Mode mode = absent ? null : Mode.READY;
        return switch (mode) {
            case READY -> 1;
            case null -> 0;
        };
    }
}
