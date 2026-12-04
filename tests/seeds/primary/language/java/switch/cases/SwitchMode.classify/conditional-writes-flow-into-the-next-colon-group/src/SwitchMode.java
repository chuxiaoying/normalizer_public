class SwitchMode {
    static int classify() {
        return 100 * select(1, true) + 10 * select(1, false) + select(2, true);
    }

    static int select(int mode, boolean preferred) {
        int result = 0;
        switch (mode) {
            case 1:
                if (preferred) {
                    result = 3;
                } else {
                    result = 4;
                }
            case 2:
                result += 5;
                break;
            default:
                result = 7;
        }
        return result;
    }
}
