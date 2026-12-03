class SwitchMode {
    static int classify(int code) {
        code = 1;
        switch (code++) {
            case 1: return code;
            default: return -1;
        }
    }
}
