class SwitchMode {
    static int classify(long code) {
        // Java 21 without preview: constant-label switches do not accept long.
        switch (code) {
            case 2: return 41;
            default: return 17;
        }
    }
}
