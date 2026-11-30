class SwitchMode {
    static int classify(int code, boolean fast) {
        int result = 0;
        switch (code) {
            case 1, 3:
                if (fast) {
                    result = 11;
                    break;
                }
                return 23;
            default:
                result = 41;
        }
        return result;
    }
}
