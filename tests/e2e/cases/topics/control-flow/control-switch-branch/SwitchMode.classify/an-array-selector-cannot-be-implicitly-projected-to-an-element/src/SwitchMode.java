class SwitchMode {
    static int classify(int code) {
        int[] modes = {code};
        switch (modes) {
            case 2: return 41;
            default: return 17;
        }
    }
}
