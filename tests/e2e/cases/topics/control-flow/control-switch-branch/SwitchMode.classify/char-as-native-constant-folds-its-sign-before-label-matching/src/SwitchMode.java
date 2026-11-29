class SwitchMode {
    static int classify(int code) {
        switch (code) {
            case 'A': return 20;
            case -'A': return 10;
            default: return 0;
        }
    }
}
