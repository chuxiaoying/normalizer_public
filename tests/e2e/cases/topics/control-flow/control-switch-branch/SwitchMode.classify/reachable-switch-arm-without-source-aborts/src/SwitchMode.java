class SwitchMode {
    static int classify(int code) {
        switch (code) {
            case 1: return unavailable();
            default: return 0;
        }
    }
    static native int unavailable();
}
