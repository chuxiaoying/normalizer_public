class SwitchMode {
    static int classify(int code) {
        int selector = 1;
        switch (selector) {
            case 1:
                try {
                    return 99;
                } finally {
                    return 10;
                }
            default:
                return 0;
        }
    }
}
