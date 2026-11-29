class SwitchMode {
    static int classify() {
        return 100 * select(1, 0) + 10 * select(1, 2) + select(2, 2);
    }

    static int select(int mode, int index) {
        switch (mode) {
            case 1:
                try {
                    return (new int[] { 8, 9 })[index];
                } catch (ArrayIndexOutOfBoundsException ignored) {
                    return 4;
                }
            default:
                return 7;
        }
    }
}
