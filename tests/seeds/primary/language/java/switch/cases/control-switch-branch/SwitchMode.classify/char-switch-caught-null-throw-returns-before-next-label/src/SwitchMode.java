class SwitchMode {
    static int classify(int code) {
        char selector = 'B';
        switch (selector) {
            case 'B':
                try {
                    throw null;
                } catch (NullPointerException failure) {
                    return 10;
                }
            case 'C':
                return 20;
            default:
                return 0;
        }
    }
}
