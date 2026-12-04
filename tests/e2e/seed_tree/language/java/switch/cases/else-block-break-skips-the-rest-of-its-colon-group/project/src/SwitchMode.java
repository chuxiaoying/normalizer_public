class SwitchMode {
    static int classify() {
        return 10 * assess(true) + assess(false);
    }
    static int assess(boolean complete) {
        int result = 0;
        switch (1) {
            case 1:
                if (complete) {
                    result = 4;
                } else {
                    result = 7;
                    break;
                }
                result += 2;
                break;
            default:
                result = 9;
        }
        return result;
    }
}
