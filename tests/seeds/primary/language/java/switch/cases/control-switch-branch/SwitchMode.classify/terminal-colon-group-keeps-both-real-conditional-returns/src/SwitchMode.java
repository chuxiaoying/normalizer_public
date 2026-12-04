class SwitchMode {
    static int classify() {
        return 100 * select(1, true) + 10 * select(1, false) + select(2, false);
    }

    static int select(int mode, boolean preferred) {
        switch (mode) {
            case 1:
                if (preferred) {
                    return 3;
                } else {
                    return 4;
                }
            default:
                return 5;
        }
    }
}
