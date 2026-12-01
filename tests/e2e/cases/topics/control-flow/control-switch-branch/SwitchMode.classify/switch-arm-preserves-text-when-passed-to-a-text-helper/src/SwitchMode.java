class SwitchMode {
    static int accept(String value) {
        return 7;
    }

    static int classify(int code, String value) {
        switch (code) {
            case 1: return accept(value);
            default: return 0;
        }
    }
}
